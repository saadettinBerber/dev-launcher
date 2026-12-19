use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use launcher_catalog::RemoteCommitLookup;
use launcher_installer::{CommandRunner, PrerequisiteChecker};
use launcher_platform::LauncherPaths;
use semver::Version;
use tempfile::TempDir;

use crate::archive::{ExtractSpec, extract_binary};
use crate::config::{
    BuildInfo, CHECKSUMS_ASSET_NAME, SelfUpdateConfig, UpdateCheckStrategy, UpdateComponent,
    commit_shas_match,
};
use crate::error::SelfUpdateError;
use crate::http::{DownloadRequest, HttpClient};
use crate::release::{
    ReleaseAssetInfo, ReleaseCheckRequest, ReleaseCheckResult, ReleaseFallbackReason,
    check_github_release,
};
use crate::replace::{BinaryInstaller, BinaryReplacer, ProcessRestarter};
use crate::source_build::{SourceBuildRequest, build_from_source, clean_source_target};
use crate::verify::{parse_sha256_sums, verify_file_sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateChannel {
    Release(ReleaseAssetInfo),
    SourceBuild {
        remote_sha: String,
        fallback_reason: ReleaseFallbackReason,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpToDateChannel {
    Release,
    SourceBuild,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfUpdateStatus {
    NotInstalled {
        channel: UpdateChannel,
    },
    UpToDate {
        current_version: Version,
        commit_sha: Option<String>,
        channel: UpToDateChannel,
    },
    UpdateAvailable {
        current_version: Version,
        channel: UpdateChannel,
    },
    CheckFailed {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfUpdateOutcome {
    pub applied_channel: UpdateChannel,
    pub restarted: bool,
    pub cleanup_warning: Option<String>,
}

pub struct SelfUpdaterDeps<'a> {
    pub paths: &'a LauncherPaths,
    pub http: &'a dyn HttpClient,
    pub remote_lookup: &'a dyn RemoteCommitLookup,
    pub runner: &'a dyn CommandRunner,
    pub prereqs: &'a dyn PrerequisiteChecker,
    pub replacer: &'a dyn BinaryReplacer,
    pub restarter: &'a dyn ProcessRestarter,
}

pub struct ApplyRequest<'a> {
    pub channel: &'a UpdateChannel,
    pub cancel: &'a AtomicBool,
}

pub struct PathInstallRequest<'a> {
    pub apply: &'a ApplyRequest<'a>,
    pub dest: &'a Path,
    pub installer: &'a dyn BinaryInstaller,
}

type InstallBinaryFn<'a> =
    dyn FnMut(&Path, &mut dyn FnMut(&str)) -> Result<(), SelfUpdateError> + 'a;

pub struct SelfUpdater<'a> {
    build: Option<BuildInfo>,
    config: SelfUpdateConfig,
    deps: SelfUpdaterDeps<'a>,
}

impl<'a> SelfUpdater<'a> {
    pub fn new(build: BuildInfo, config: SelfUpdateConfig, deps: SelfUpdaterDeps<'a>) -> Self {
        Self::for_optional_build(Some(build), config, deps)
    }

    pub fn for_optional_build(
        build: Option<BuildInfo>,
        config: SelfUpdateConfig,
        deps: SelfUpdaterDeps<'a>,
    ) -> Self {
        Self {
            build,
            config,
            deps,
        }
    }

    pub fn user_agent(&self) -> String {
        if let Some(info) = &self.build {
            format!("dev-launcher/{}", info.version)
        } else {
            format!("dev-launcher/{}", env!("CARGO_PKG_VERSION"))
        }
    }

    pub fn check_for_update(&self) -> SelfUpdateStatus {
        if self.config.strategy == UpdateCheckStrategy::SourceBranchOnly {
            return self.check_source_fallback(ReleaseFallbackReason::ExplicitSourceBranch);
        }
        let ua = self.user_agent();
        let req = ReleaseCheckRequest {
            config: &self.config,
            current_version: self.build.as_ref().map(|info| &info.version),
            user_agent: &ua,
        };
        match check_github_release(&req, self.deps.http) {
            ReleaseCheckResult::UpdateAvailable(asset) => {
                self.available_status(UpdateChannel::Release(asset))
            }
            ReleaseCheckResult::UpToDate { .. } => self.up_to_date_status(UpToDateChannel::Release),
            ReleaseCheckResult::Fallback(reason) => self.check_source_fallback(reason),
        }
    }

    fn up_to_date_status(&self, channel: UpToDateChannel) -> SelfUpdateStatus {
        let Some(build) = &self.build else {
            return SelfUpdateStatus::CheckFailed {
                reason: "Kurulu sürüm bilgisi bulunamadı.".to_owned(),
            };
        };
        SelfUpdateStatus::UpToDate {
            current_version: build.version.clone(),
            commit_sha: build.commit_sha.clone(),
            channel,
        }
    }

    fn available_status(&self, channel: UpdateChannel) -> SelfUpdateStatus {
        let Some(build) = &self.build else {
            return SelfUpdateStatus::NotInstalled { channel };
        };
        SelfUpdateStatus::UpdateAvailable {
            current_version: build.version.clone(),
            channel,
        }
    }

    fn check_source_fallback(&self, reason: ReleaseFallbackReason) -> SelfUpdateStatus {
        let remote = self
            .deps
            .remote_lookup
            .latest_commit_sha(&self.config.git_url, &self.config.branch);
        let Ok(raw_sha) = remote else {
            return SelfUpdateStatus::CheckFailed {
                reason: remote.err().map(|e| e.to_string()).unwrap_or_default(),
            };
        };
        let remote_sha = raw_sha.to_ascii_lowercase();
        if let Some(build) = &self.build
            && commit_shas_match(build.commit_sha.as_deref(), &remote_sha)
        {
            return self.up_to_date_status(UpToDateChannel::SourceBuild);
        }
        self.available_status(UpdateChannel::SourceBuild {
            remote_sha,
            fallback_reason: reason,
        })
    }

    pub fn apply_update(
        &self,
        request: &ApplyRequest<'_>,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<SelfUpdateOutcome, SelfUpdateError> {
        ensure_not_cancelled(request.cancel)?;
        let current_exe = self.deps.replacer.current_exe()?;
        let cleanup_warning = self.apply_with_install(
            request,
            (
                &mut |binary, log| {
                    log("Uygulama ikilisi güncelleniyor…");
                    self.deps.replacer.replace_current_exe(binary)
                },
                on_log,
            ),
        )?;
        on_log("Yeni sürüm başlatılıyor…");
        self.deps.restarter.spawn_restarted(&current_exe, &[])?;
        Ok(SelfUpdateOutcome {
            applied_channel: request.channel.clone(),
            restarted: true,
            cleanup_warning,
        })
    }

    pub fn apply_to_path(
        &self,
        request: &PathInstallRequest<'_>,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<SelfUpdateOutcome, SelfUpdateError> {
        ensure_not_cancelled(request.apply.cancel)?;
        let name = self.config.component.display_name();
        let cleanup_warning = self.apply_with_install(
            request.apply,
            (
                &mut |binary, log| {
                    log(&format!(
                        "{name} ikilisi {} konumuna kuruluyor…",
                        request.dest.display()
                    ));
                    request.installer.install_binary(binary, request.dest)
                },
                on_log,
            ),
        )?;
        Ok(SelfUpdateOutcome {
            applied_channel: request.apply.channel.clone(),
            restarted: false,
            cleanup_warning,
        })
    }

    fn apply_with_install(
        &self,
        request: &ApplyRequest<'_>,
        callbacks: (&mut InstallBinaryFn<'_>, &mut dyn FnMut(&str)),
    ) -> Result<Option<String>, SelfUpdateError> {
        match request.channel {
            UpdateChannel::Release(asset) => self.apply_release_install(asset, request, callbacks),
            UpdateChannel::SourceBuild { .. } => {
                self.apply_source_install(request.cancel, callbacks)
            }
        }
    }

    fn apply_release_install(
        &self,
        asset: &ReleaseAssetInfo,
        request: &ApplyRequest<'_>,
        callbacks: (&mut InstallBinaryFn<'_>, &mut dyn FnMut(&str)),
    ) -> Result<Option<String>, SelfUpdateError> {
        let (install_fn, on_log) = callbacks;
        let staging = TempDir::new().map_err(|source| SelfUpdateError::Io {
            path: std::env::temp_dir(),
            source,
        })?;
        let binary = self.fetch_release_binary((asset, staging.path(), request), on_log)?;
        ensure_not_cancelled(request.cancel)?;
        install_fn(&binary, on_log)?;
        Ok(None)
    }

    fn apply_source_install(
        &self,
        cancel: &AtomicBool,
        callbacks: (&mut InstallBinaryFn<'_>, &mut dyn FnMut(&str)),
    ) -> Result<Option<String>, SelfUpdateError> {
        let (install_fn, on_log) = callbacks;
        let req = SourceBuildRequest {
            paths: self.deps.paths,
            config: &self.config,
            runner: self.deps.runner,
            prereqs: self.deps.prereqs,
            cancel,
        };
        let built = build_from_source(&req, on_log)?;
        ensure_not_cancelled(cancel)?;
        install_fn(&built, on_log)?;
        let warning = clean_source_target(&req, on_log);
        if let Some(ref msg) = warning {
            on_log(msg);
        }
        Ok(warning)
    }

    fn fetch_release_binary(
        &self,
        job: (&ReleaseAssetInfo, &Path, &ApplyRequest<'_>),
        on_log: &mut dyn FnMut(&str),
    ) -> Result<PathBuf, SelfUpdateError> {
        let (asset, staging_dir, req) = job;
        let checksums_path = staging_dir.join(CHECKSUMS_ASSET_NAME);
        let archive_path = staging_dir.join(&asset.asset_name);
        self.download_asset((&asset.checksums_url, &checksums_path), on_log)?;
        ensure_not_cancelled(req.cancel)?;
        self.download_asset((&asset.asset_url, &archive_path), on_log)?;
        verify_and_extract(
            (&checksums_path, &archive_path),
            (asset, staging_dir, self.config.component),
            on_log,
        )
    }

    fn download_asset(
        &self,
        target: (&str, &Path),
        on_log: &mut dyn FnMut(&str),
    ) -> Result<(), SelfUpdateError> {
        let (url, dest) = target;
        let name = dest
            .file_name()
            .and_then(|part| part.to_str())
            .unwrap_or("dosya");
        on_log(&format!("{name} indiriliyor…"));
        let ua = self.user_agent();
        let req = DownloadRequest {
            url,
            user_agent: &ua,
            dest,
        };
        self.deps
            .http
            .download_to_file(&req)
            .map(|_| ())
            .map_err(|err| SelfUpdateError::Http(err.to_string()))
    }
}

fn verify_and_extract(
    files: (&Path, &Path),
    target: (&ReleaseAssetInfo, &Path, UpdateComponent),
    on_log: &mut dyn FnMut(&str),
) -> Result<PathBuf, SelfUpdateError> {
    let (checksums_path, archive_path) = files;
    let (asset, staging_dir, component) = target;
    on_log("SHA-256 özeti doğrulanıyor…");
    let expected = read_expected_checksum(checksums_path, &asset.asset_name)?;
    verify_file_sha256(archive_path, &asset.asset_name, &expected)?;
    let is_zip = asset.asset_name.ends_with(".zip");
    let binary_name = component.binary_filename_for_zip(is_zip);
    on_log("Arşiv açılıyor…");
    extract_binary(&ExtractSpec {
        archive_path,
        is_zip,
        binary_name,
        dest_dir: staging_dir,
    })
}

fn read_expected_checksum(
    checksums_path: &Path,
    asset_name: &str,
) -> Result<String, SelfUpdateError> {
    let sums_text =
        std::fs::read_to_string(checksums_path).map_err(|source| SelfUpdateError::Io {
            path: checksums_path.to_path_buf(),
            source,
        })?;
    parse_sha256_sums(&sums_text, asset_name).ok_or_else(|| SelfUpdateError::ChecksumMissing {
        asset: asset_name.to_owned(),
    })
}

fn ensure_not_cancelled(cancel: &AtomicBool) -> Result<(), SelfUpdateError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(SelfUpdateError::Cancelled);
    }
    Ok(())
}

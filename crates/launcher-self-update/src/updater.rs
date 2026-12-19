use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use launcher_catalog::RemoteCommitLookup;
use launcher_installer::{CommandRunner, PrerequisiteChecker};
use launcher_platform::LauncherPaths;
use semver::Version;
use tempfile::TempDir;

use crate::archive::{ExtractSpec, extract_binary};
use crate::config::{BuildInfo, CHECKSUMS_ASSET_NAME, SelfUpdateConfig, UpdateCheckStrategy};
use crate::error::SelfUpdateError;
use crate::http::{DownloadRequest, HttpClient};
use crate::release::{
    ReleaseAssetInfo, ReleaseCheckRequest, ReleaseCheckResult, ReleaseFallbackReason,
    check_github_release,
};
use crate::replace::{BinaryReplacer, ProcessRestarter};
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

pub struct SelfUpdater<'a> {
    build: BuildInfo,
    config: SelfUpdateConfig,
    deps: SelfUpdaterDeps<'a>,
}

impl<'a> SelfUpdater<'a> {
    pub fn new(build: BuildInfo, config: SelfUpdateConfig, deps: SelfUpdaterDeps<'a>) -> Self {
        Self {
            build,
            config,
            deps,
        }
    }

    pub fn user_agent(&self) -> String {
        format!("dev-launcher/{}", self.build.version)
    }

    pub fn check_for_update(&self) -> SelfUpdateStatus {
        if self.config.strategy == UpdateCheckStrategy::SourceBranchOnly {
            return self.check_source_fallback(ReleaseFallbackReason::ExplicitSourceBranch);
        }
        let ua = self.user_agent();
        let req = ReleaseCheckRequest {
            config: &self.config,
            current_version: &self.build.version,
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
        SelfUpdateStatus::UpToDate {
            current_version: self.build.version.clone(),
            commit_sha: self.build.commit_sha.clone(),
            channel,
        }
    }

    fn available_status(&self, channel: UpdateChannel) -> SelfUpdateStatus {
        SelfUpdateStatus::UpdateAvailable {
            current_version: self.build.version.clone(),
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
        if self.build.commit_sha.as_deref() == Some(remote_sha.as_str()) {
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
        let cleanup_warning = match request.channel {
            UpdateChannel::Release(asset) => {
                self.apply_release_update((asset, request), on_log)?;
                None
            }
            UpdateChannel::SourceBuild { .. } => {
                self.apply_source_update(request.cancel, on_log)?
            }
        };
        on_log("Yeni sürüm başlatılıyor…");
        self.deps.restarter.spawn_restarted(&current_exe, &[])?;
        Ok(SelfUpdateOutcome {
            applied_channel: request.channel.clone(),
            restarted: true,
            cleanup_warning,
        })
    }

    fn apply_release_update(
        &self,
        job: (&ReleaseAssetInfo, &ApplyRequest<'_>),
        on_log: &mut dyn FnMut(&str),
    ) -> Result<(), SelfUpdateError> {
        let (asset, req) = job;
        let staging = TempDir::new().map_err(|source| SelfUpdateError::Io {
            path: std::env::temp_dir(),
            source,
        })?;
        let binary = self.fetch_release_binary((asset, staging.path(), req), on_log)?;
        ensure_not_cancelled(req.cancel)?;
        on_log("Uygulama ikilisi güncelleniyor…");
        self.deps.replacer.replace_current_exe(&binary)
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
            (asset, staging_dir),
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

    fn apply_source_update(
        &self,
        cancel: &AtomicBool,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<Option<String>, SelfUpdateError> {
        let req = SourceBuildRequest {
            paths: self.deps.paths,
            config: &self.config,
            runner: self.deps.runner,
            prereqs: self.deps.prereqs,
            cancel,
        };
        let built = build_from_source(&req, on_log)?;
        ensure_not_cancelled(cancel)?;
        on_log("Uygulama ikilisi güncelleniyor…");
        self.deps.replacer.replace_current_exe(&built)?;
        let warning = clean_source_target(&req, on_log);
        if let Some(ref msg) = warning {
            on_log(msg);
        }
        Ok(warning)
    }
}

fn verify_and_extract(
    files: (&Path, &Path),
    target: (&ReleaseAssetInfo, &Path),
    on_log: &mut dyn FnMut(&str),
) -> Result<PathBuf, SelfUpdateError> {
    let (checksums_path, archive_path) = files;
    let (asset, staging_dir) = target;
    on_log("SHA-256 özeti doğrulanıyor…");
    let expected = read_expected_checksum(checksums_path, &asset.asset_name)?;
    verify_file_sha256(archive_path, &asset.asset_name, &expected)?;
    let is_zip = asset.asset_name.ends_with(".zip");
    let binary_name = if is_zip {
        "launcher-app.exe"
    } else {
        "launcher-app"
    };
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

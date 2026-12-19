use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use flate2::Compression;
use flate2::write::GzEncoder;
use launcher_catalog::{CatalogError, RemoteCommitLookup};
use launcher_installer::{
    CommandOutput, CommandRunner, CommandSpec, InstallError, PrerequisiteChecker,
};
use launcher_platform::LauncherPaths;
use launcher_self_update::{
    ApplyRequest, BINARY_BASENAME, BinaryReplacer, BuildInfo, CHECKSUMS_ASSET_NAME,
    CLI_BINARY_BASENAME, DownloadRequest, ExtractSpec, HttpClient, HttpError, HttpResponse,
    PathInstallRequest, PlatformTarget, ProcessRestarter, ReleaseFallbackReason, SelfUpdateConfig,
    SelfUpdateError, SelfUpdateStatus, SelfUpdater, SelfUpdaterDeps, SystemBinaryInstaller,
    UpToDateChannel, UpdateChannel, UpdateCheckStrategy, UpdateComponent, commit_shas_match,
    compute_file_sha256, extract_binary, parse_cli_version_output, parse_sha256_sums,
    verify_file_sha256,
};
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SHA_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

struct FakeHttp {
    responses: BTreeMap<String, Result<HttpResponse, HttpError>>,
    files: BTreeMap<String, Vec<u8>>,
}

impl FakeHttp {
    fn new() -> Self {
        Self {
            responses: BTreeMap::new(),
            files: BTreeMap::new(),
        }
    }

    fn with_text(mut self, url: &str, response: Result<HttpResponse, HttpError>) -> Self {
        self.responses.insert(url.to_owned(), response);
        self
    }

    fn with_file(mut self, url: &str, bytes: Vec<u8>) -> Self {
        self.files.insert(url.to_owned(), bytes);
        self
    }
}

impl HttpClient for FakeHttp {
    fn get_text(&self, url: &str, _user_agent: &str) -> Result<HttpResponse, HttpError> {
        self.responses
            .get(url)
            .cloned()
            .unwrap_or_else(|| Err(HttpError::Transport(format!("unexpected url: {url}"))))
    }

    fn download_to_file(&self, request: &DownloadRequest<'_>) -> Result<u64, HttpError> {
        let bytes = self
            .files
            .get(request.url)
            .ok_or_else(|| HttpError::Transport(format!("missing file: {}", request.url)))?;
        fs::write(request.dest, bytes).map_err(|err| HttpError::Io(err.to_string()))?;
        Ok(bytes.len() as u64)
    }
}

struct FakeRemote {
    result: Result<String, String>,
    called: Mutex<bool>,
}

impl FakeRemote {
    fn ok(sha: &str) -> Self {
        Self {
            result: Ok(sha.to_owned()),
            called: Mutex::new(false),
        }
    }

    fn err(msg: &str) -> Self {
        Self {
            result: Err(msg.to_owned()),
            called: Mutex::new(false),
        }
    }

    fn was_called(&self) -> bool {
        *self.called.lock().unwrap()
    }
}

impl RemoteCommitLookup for FakeRemote {
    fn latest_commit_sha(&self, _repo_url: &str, _branch: &str) -> Result<String, CatalogError> {
        *self.called.lock().unwrap() = true;
        self.result
            .clone()
            .map_err(|message| CatalogError::RemoteLookupFailed {
                repo: "test".to_owned(),
                message,
            })
    }
}

struct FakePrereqs;

impl PrerequisiteChecker for FakePrereqs {
    fn is_available(&self, name: &str) -> bool {
        matches!(name, "git" | "cargo")
    }
}

struct FakeRunner {
    commands: Mutex<Vec<String>>,
    fail_clean: bool,
    binary_to_create: Option<PathBuf>,
}

impl FakeRunner {
    fn new(fail_clean: bool, binary_to_create: Option<PathBuf>) -> Self {
        Self {
            commands: Mutex::new(Vec::new()),
            fail_clean,
            binary_to_create,
        }
    }

    fn recorded(&self) -> Vec<String> {
        self.commands.lock().unwrap().clone()
    }

    fn handle_command(&self, spec: &CommandSpec) -> CommandOutput {
        if spec.program() == "git" && spec.get_args().contains(&"rev-parse".to_owned()) {
            return ok_output(&format!("{SHA_B}\n"));
        }
        let sub = spec.get_args().first().map(String::as_str);
        if spec.program() == "cargo" && sub == Some("build") {
            self.write_fake_binary();
        }
        if spec.program() == "cargo" && sub == Some("clean") && self.fail_clean {
            return fail_output("disk busy");
        }
        ok_output("")
    }

    fn write_fake_binary(&self) {
        if let Some(ref bin) = self.binary_to_create {
            fs::create_dir_all(bin.parent().unwrap()).unwrap();
            fs::write(bin, b"new-source-binary").unwrap();
        }
    }
}

impl CommandRunner for FakeRunner {
    fn run(
        &self,
        spec: &CommandSpec,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<CommandOutput, InstallError> {
        let joined = format!("{} {}", spec.program(), spec.get_args().join(" "));
        self.commands.lock().unwrap().push(joined.clone());
        on_log(&joined);
        Ok(self.handle_command(spec))
    }
}

struct FakeReplacer {
    exe_path: PathBuf,
    events: Mutex<Vec<String>>,
    replaced_bytes: Mutex<Option<Vec<u8>>>,
}

impl FakeReplacer {
    fn new(exe_path: PathBuf) -> Self {
        Self {
            exe_path,
            events: Mutex::new(Vec::new()),
            replaced_bytes: Mutex::new(None),
        }
    }
}

impl BinaryReplacer for FakeReplacer {
    fn current_exe(&self) -> Result<PathBuf, SelfUpdateError> {
        self.events.lock().unwrap().push("current_exe".to_owned());
        Ok(self.exe_path.clone())
    }

    fn replace_current_exe(&self, new_binary: &Path) -> Result<(), SelfUpdateError> {
        self.events.lock().unwrap().push("replace".to_owned());
        *self.replaced_bytes.lock().unwrap() = Some(fs::read(new_binary).unwrap());
        Ok(())
    }
}

struct FakeRestarter {
    spawned: Mutex<Vec<PathBuf>>,
}

impl FakeRestarter {
    fn new() -> Self {
        Self {
            spawned: Mutex::new(Vec::new()),
        }
    }
}

impl ProcessRestarter for FakeRestarter {
    fn spawn_restarted(&self, exe: &Path, _args: &[OsString]) -> Result<(), SelfUpdateError> {
        self.spawned.lock().unwrap().push(exe.to_path_buf());
        Ok(())
    }
}

struct Harness {
    _tmp: TempDir,
    paths: LauncherPaths,
    config: SelfUpdateConfig,
    http: FakeHttp,
    remote: FakeRemote,
    runner: FakeRunner,
    prereqs: FakePrereqs,
    replacer: FakeReplacer,
    restarter: FakeRestarter,
}

impl Harness {
    fn new(target: PlatformTarget, http: FakeHttp, remote: FakeRemote) -> Self {
        let tmp = TempDir::new().unwrap();
        let paths = LauncherPaths::detect_with_overrides(
            Some(tmp.path().join("sources")),
            Some(tmp.path().join("config")),
        )
        .unwrap();
        let exe_path = tmp.path().join("bin").join(BINARY_BASENAME);
        Self {
            _tmp: tmp,
            paths,
            config: SelfUpdateConfig {
                target: Some(target),
                ..SelfUpdateConfig::default()
            },
            http,
            remote,
            runner: FakeRunner::new(false, None),
            prereqs: FakePrereqs,
            replacer: FakeReplacer::new(exe_path),
            restarter: FakeRestarter::new(),
        }
    }

    fn with_source_runner(mut self, fail_clean: bool) -> Self {
        let bin = self
            .paths
            .tool_source_dir("dev-launcher")
            .join("target")
            .join("release")
            .join(BINARY_BASENAME);
        self.runner = FakeRunner::new(fail_clean, Some(bin));
        self
    }

    fn with_component(mut self, component: UpdateComponent) -> Self {
        self.config = self.config.with_component(component);
        self
    }

    fn with_cli_source_runner(mut self, fail_clean: bool) -> Self {
        let bin = self
            .paths
            .tool_source_dir("dev-launcher")
            .join("target")
            .join("release")
            .join(CLI_BINARY_BASENAME);
        self.runner = FakeRunner::new(fail_clean, Some(bin));
        self
    }

    fn updater_optional(&self, build: Option<BuildInfo>) -> SelfUpdater<'_> {
        SelfUpdater::for_optional_build(
            build,
            self.config.clone(),
            SelfUpdaterDeps {
                paths: &self.paths,
                http: &self.http,
                remote_lookup: &self.remote,
                runner: &self.runner,
                prereqs: &self.prereqs,
                replacer: &self.replacer,
                restarter: &self.restarter,
            },
        )
    }

    fn updater(&self, version: &str, sha: Option<&str>) -> SelfUpdater<'_> {
        let build = BuildInfo::from_compile_env(version, sha, false).unwrap();
        self.updater_optional(Some(build))
    }

    fn exe_path(&self) -> PathBuf {
        self.replacer.exe_path.clone()
    }
}

fn ok_output(stdout: &str) -> CommandOutput {
    CommandOutput {
        stdout: stdout.to_owned(),
        stderr: String::new(),
        exit_code: Some(0),
        success: true,
    }
}

fn fail_output(stderr: &str) -> CommandOutput {
    CommandOutput {
        stdout: String::new(),
        stderr: stderr.to_owned(),
        exit_code: Some(1),
        success: false,
    }
}

fn ok_release_json(tag: &str, asset_name: &str, include_checksums: bool) -> String {
    let mut assets = vec![format!(
        r#"{{"name":"{asset_name}","browser_download_url":"https://example.test/{asset_name}"}}"#
    )];
    if include_checksums {
        assets.push(format!(
            r#"{{"name":"{CHECKSUMS_ASSET_NAME}","browser_download_url":"https://example.test/{CHECKSUMS_ASSET_NAME}"}}"#
        ));
    }
    format!(
        r#"{{"tag_name":"{tag}","html_url":"https://example.test/release","assets":[{}]}}"#,
        assets.join(",")
    )
}

fn api_url() -> String {
    SelfUpdateConfig::default().latest_release_api_url()
}

fn json_response(body: String) -> HttpResponse {
    HttpResponse {
        status: 200,
        body,
        rate_limit_remaining: Some(50),
    }
}

fn status_response(status: u16, remaining: Option<u32>) -> HttpResponse {
    HttpResponse {
        status,
        body: String::new(),
        rate_limit_remaining: remaining,
    }
}

fn create_tar_gz(path: &Path, entry_name: &str, contents: &[u8]) {
    let gz = GzEncoder::new(File::create(path).unwrap(), Compression::default());
    let mut builder = tar::Builder::new(gz);
    let mut header = tar::Header::new_gnu();
    header.set_size(contents.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    builder
        .append_data(&mut header, entry_name, contents)
        .unwrap();
    builder.into_inner().unwrap().finish().unwrap();
}

fn create_zip(path: &Path, entry_name: &str, contents: &[u8]) {
    let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
    writer
        .start_file(entry_name, SimpleFileOptions::default())
        .unwrap();
    writer.write_all(contents).unwrap();
    writer.finish().unwrap();
}

fn assert_source_fallback(resp: HttpResponse, expected: ReleaseFallbackReason) {
    let http = FakeHttp::new().with_text(&api_url(), Ok(resp));
    let h = Harness::new(PlatformTarget::LinuxX86_64, http, FakeRemote::ok(SHA_B));
    let status = h.updater("0.1.0", Some(SHA_A)).check_for_update();
    let SelfUpdateStatus::UpdateAvailable {
        channel:
            UpdateChannel::SourceBuild {
                remote_sha,
                fallback_reason,
            },
        ..
    } = status
    else {
        panic!("expected SourceBuild update, got {status:?}");
    };
    assert_eq!(remote_sha, SHA_B);
    assert_eq!(fallback_reason, expected);
}

#[test]
fn check_prefers_release_when_newer() {
    let asset = PlatformTarget::MacOsAarch64.asset_name();
    let http = FakeHttp::new().with_text(
        &api_url(),
        Ok(json_response(ok_release_json("v0.2.0", &asset, true))),
    );
    let h = Harness::new(PlatformTarget::MacOsAarch64, http, FakeRemote::ok(SHA_A));
    assert!(matches!(
        h.updater("0.1.0", Some(SHA_A)).check_for_update(),
        SelfUpdateStatus::UpdateAvailable {
            channel: UpdateChannel::Release(_),
            ..
        }
    ));
    assert!(!h.remote.was_called());
}

#[test]
fn source_branch_strategy_detects_new_commit_even_when_release_matches() {
    let asset = PlatformTarget::MacOsAarch64.asset_name();
    let http = FakeHttp::new().with_text(
        &api_url(),
        Ok(json_response(ok_release_json("v0.1.0", &asset, true))),
    );
    let mut h = Harness::new(PlatformTarget::MacOsAarch64, http, FakeRemote::ok(SHA_B));
    h.config = h
        .config
        .with_strategy(UpdateCheckStrategy::SourceBranchOnly);
    let status = h.updater("0.1.0", Some(SHA_A)).check_for_update();
    assert!(matches!(
        status,
        SelfUpdateStatus::UpdateAvailable {
            channel: UpdateChannel::SourceBuild {
                ref remote_sha,
                fallback_reason: ReleaseFallbackReason::ExplicitSourceBranch,
            },
            ..
        } if remote_sha == SHA_B
    ));
    assert!(h.remote.was_called());
}

#[test]
fn source_branch_strategy_reports_up_to_date_when_commit_matches() {
    let mut h = Harness::new(
        PlatformTarget::MacOsAarch64,
        FakeHttp::new(),
        FakeRemote::ok(SHA_A),
    );
    h.config = h
        .config
        .with_strategy(UpdateCheckStrategy::SourceBranchOnly);
    let status = h.updater("0.1.0", Some(SHA_A)).check_for_update();
    assert!(matches!(
        status,
        SelfUpdateStatus::UpToDate {
            channel: UpToDateChannel::SourceBuild,
            ..
        }
    ));
    assert!(h.remote.was_called());
}

#[test]
fn check_does_not_fallback_when_release_is_up_to_date() {
    let asset = PlatformTarget::MacOsAarch64.asset_name();
    let http = FakeHttp::new().with_text(
        &api_url(),
        Ok(json_response(ok_release_json("v0.1.0", &asset, true))),
    );
    let h = Harness::new(PlatformTarget::MacOsAarch64, http, FakeRemote::ok(SHA_B));
    assert!(matches!(
        h.updater("0.1.0", None).check_for_update(),
        SelfUpdateStatus::UpToDate {
            channel: UpToDateChannel::Release,
            ..
        }
    ));
    assert!(!h.remote.was_called());
}

#[test]
fn check_falls_back_to_source_on_404_rate_limit_and_missing_assets() {
    let linux_asset = PlatformTarget::LinuxX86_64.asset_name();
    assert_source_fallback(
        status_response(404, None),
        ReleaseFallbackReason::NotFoundOrPrivate,
    );
    assert_source_fallback(
        status_response(403, Some(0)),
        ReleaseFallbackReason::HttpUnavailable("GitHub API hız sınırı doldu".to_owned()),
    );
    assert_source_fallback(
        json_response(ok_release_json("v0.2.0", "wrong-asset.tar.gz", true)),
        ReleaseFallbackReason::NoMatchingAsset(linux_asset.clone()),
    );
    assert_source_fallback(
        json_response(ok_release_json("v0.2.0", &linux_asset, false)),
        ReleaseFallbackReason::NoMatchingAsset(CHECKSUMS_ASSET_NAME.to_owned()),
    );
}

#[test]
fn source_fallback_handles_matching_sha_missing_sha_and_errors() {
    let http_404 = || FakeHttp::new().with_text(&api_url(), Ok(status_response(404, None)));
    let h_match = Harness::new(
        PlatformTarget::MacOsAarch64,
        http_404(),
        FakeRemote::ok(&SHA_A.to_ascii_uppercase()),
    );
    assert!(matches!(
        h_match.updater("0.1.0", Some(SHA_A)).check_for_update(),
        SelfUpdateStatus::UpToDate {
            channel: UpToDateChannel::SourceBuild,
            ..
        }
    ));
    let h_none = Harness::new(
        PlatformTarget::MacOsAarch64,
        http_404(),
        FakeRemote::ok(SHA_B),
    );
    assert!(matches!(
        h_none.updater("0.1.0", None).check_for_update(),
        SelfUpdateStatus::UpdateAvailable {
            channel: UpdateChannel::SourceBuild { .. },
            ..
        }
    ));
    let h_err = Harness::new(
        PlatformTarget::MacOsAarch64,
        http_404(),
        FakeRemote::err("offline"),
    );
    assert!(matches!(
        h_err.updater("0.1.0", None).check_for_update(),
        SelfUpdateStatus::CheckFailed { .. }
    ));
}

#[test]
fn parses_sha256_sums_and_rejects_mismatch() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("asset.tar.gz");
    fs::write(&file, b"hello launcher").unwrap();
    let digest = compute_file_sha256(&file).unwrap();
    let sums = format!(
        "# comment\n{digest}  ./launcher-app-aarch64-apple-darwin.tar.gz\n{digest} *launcher-app-x86_64-pc-windows-msvc.zip\n"
    );
    assert_eq!(
        parse_sha256_sums(&sums, "launcher-app-aarch64-apple-darwin.tar.gz"),
        Some(digest.clone())
    );
    assert_eq!(
        parse_sha256_sums(&sums, "launcher-app-x86_64-pc-windows-msvc.zip"),
        Some(digest.clone())
    );
    assert!(verify_file_sha256(&file, "asset.tar.gz", &digest).is_ok());
    assert!(matches!(
        verify_file_sha256(&file, "asset.tar.gz", &"0".repeat(64)),
        Err(SelfUpdateError::ChecksumMismatch { .. })
    ));
}

#[test]
fn extracts_valid_tar_gz_and_zip_binaries() {
    let tmp = TempDir::new().unwrap();
    let out = tmp.path().join("out");
    fs::create_dir_all(&out).unwrap();
    let tgz = tmp.path().join("good.tar.gz");
    create_tar_gz(&tgz, BINARY_BASENAME, b"tar-binary");
    let extracted_tar = extract_binary(&ExtractSpec {
        archive_path: &tgz,
        is_zip: false,
        binary_name: BINARY_BASENAME,
        dest_dir: &out,
    })
    .unwrap();
    assert_eq!(fs::read(&extracted_tar).unwrap(), b"tar-binary");
    let zip_path = tmp.path().join("good.zip");
    create_zip(&zip_path, "launcher-app.exe", b"zip-binary");
    let extracted_zip = extract_binary(&ExtractSpec {
        archive_path: &zip_path,
        is_zip: true,
        binary_name: "launcher-app.exe",
        dest_dir: &out,
    })
    .unwrap();
    assert_eq!(fs::read(&extracted_zip).unwrap(), b"zip-binary");
}

#[test]
fn rejects_path_traversal_and_missing_binary_in_archives() {
    let tmp = TempDir::new().unwrap();
    let out = tmp.path().join("out");
    fs::create_dir_all(&out).unwrap();
    let bad_zip = tmp.path().join("bad.zip");
    create_zip(&bad_zip, "../evil.exe", b"boom");
    assert!(matches!(
        extract_binary(&ExtractSpec {
            archive_path: &bad_zip,
            is_zip: true,
            binary_name: "launcher-app.exe",
            dest_dir: &out
        }),
        Err(SelfUpdateError::ArchiveInvalid(_))
    ));
    let missing_tgz = tmp.path().join("missing.tar.gz");
    create_tar_gz(&missing_tgz, "other-file", b"nope");
    assert!(matches!(
        extract_binary(&ExtractSpec {
            archive_path: &missing_tgz,
            is_zip: false,
            binary_name: BINARY_BASENAME,
            dest_dir: &out
        }),
        Err(SelfUpdateError::BinaryNotFound(_))
    ));
}

#[test]
fn apply_release_update_verifies_replaces_in_order_and_restarts() {
    let tmp = TempDir::new().unwrap();
    let asset = PlatformTarget::MacOsAarch64.asset_name();
    let tgz = tmp.path().join(&asset);
    create_tar_gz(&tgz, BINARY_BASENAME, b"released-v0.2.0");
    let sums = format!("{}  {asset}\n", compute_file_sha256(&tgz).unwrap());
    let http = FakeHttp::new()
        .with_text(
            &api_url(),
            Ok(json_response(ok_release_json("v0.2.0", &asset, true))),
        )
        .with_file(
            &format!("https://example.test/{CHECKSUMS_ASSET_NAME}"),
            sums.into_bytes(),
        )
        .with_file(
            &format!("https://example.test/{asset}"),
            fs::read(&tgz).unwrap(),
        );
    let h = Harness::new(PlatformTarget::MacOsAarch64, http, FakeRemote::ok(SHA_B));
    let updater = h.updater("0.1.0", None);
    let SelfUpdateStatus::UpdateAvailable { channel, .. } = updater.check_for_update() else {
        panic!("expected release")
    };
    let outcome = updater
        .apply_update(
            &ApplyRequest {
                channel: &channel,
                cancel: &AtomicBool::new(false),
            },
            &mut |_| {},
        )
        .unwrap();
    assert!(outcome.restarted && outcome.cleanup_warning.is_none());
    assert_eq!(
        *h.replacer.events.lock().unwrap(),
        vec!["current_exe", "replace"]
    );
    assert_eq!(
        h.replacer.replaced_bytes.lock().unwrap().as_deref(),
        Some(b"released-v0.2.0".as_slice())
    );
    assert_eq!(*h.restarter.spawned.lock().unwrap(), vec![h.exe_path()]);
}

#[test]
fn apply_source_update_tolerates_clean_failure_and_honors_cancel() {
    let h = Harness::new(
        PlatformTarget::MacOsAarch64,
        FakeHttp::new(),
        FakeRemote::ok(SHA_B),
    )
    .with_source_runner(true);
    let updater = h.updater("0.1.0", None);
    let channel = UpdateChannel::SourceBuild {
        remote_sha: SHA_B.to_owned(),
        fallback_reason: ReleaseFallbackReason::NotFoundOrPrivate,
    };
    assert!(matches!(
        updater.apply_update(
            &ApplyRequest {
                channel: &channel,
                cancel: &AtomicBool::new(true)
            },
            &mut |_| {}
        ),
        Err(SelfUpdateError::Cancelled)
    ));
    let outcome = updater
        .apply_update(
            &ApplyRequest {
                channel: &channel,
                cancel: &AtomicBool::new(false),
            },
            &mut |_| {},
        )
        .unwrap();
    assert!(outcome.restarted && outcome.cleanup_warning.is_some());
    assert_eq!(
        h.replacer.replaced_bytes.lock().unwrap().as_deref(),
        Some(b"new-source-binary".as_slice())
    );
    assert_eq!(*h.restarter.spawned.lock().unwrap(), vec![h.exe_path()]);
    assert!(
        h.runner
            .recorded()
            .iter()
            .any(|c| c.contains("cargo build --release --locked"))
    );
}

#[test]
fn parses_cli_version_outputs_and_matches_commit_shas() {
    let full = parse_cli_version_output(&format!("dev-launcher-cli 0.2.1 ({SHA_A})\n")).unwrap();
    assert_eq!(full.version.to_string(), "0.2.1");
    assert_eq!(full.commit_sha.as_deref(), Some(SHA_A));

    let short = parse_cli_version_output("dev-launcher-cli 0.2.1 (aaaaaaa)").unwrap();
    assert_eq!(short.commit_sha.as_deref(), Some("aaaaaaa"));
    assert!(commit_shas_match(short.commit_sha.as_deref(), SHA_A));
    assert!(!commit_shas_match(short.commit_sha.as_deref(), SHA_B));
    assert!(!commit_shas_match(None, SHA_A));

    let version_only = parse_cli_version_output("dev-launcher-cli 0.1.0").unwrap();
    assert_eq!(version_only.version.to_string(), "0.1.0");
    assert_eq!(version_only.commit_sha, None);

    assert!(parse_cli_version_output("").is_none());
    assert!(parse_cli_version_output("dev-launcher-cli not-a-version").is_none());
}

#[test]
fn cli_not_installed_reports_release_and_source_install_channels() {
    let target = PlatformTarget::MacOsAarch64;
    let asset = UpdateComponent::Cli.asset_name(target);
    let body = format!(
        r#"{{
            "tag_name": "v0.2.0",
            "assets": [
                {{"name": "{asset}", "browser_download_url": "https://example.test/{asset}"}},
                {{"name": "{CHECKSUMS_ASSET_NAME}", "browser_download_url": "https://example.test/{CHECKSUMS_ASSET_NAME}"}}
            ]
        }}"#
    );
    let api_url = SelfUpdateConfig::default().latest_release_api_url();
    let http = FakeHttp::new().with_text(&api_url, Ok(json_response(body)));
    let h = Harness::new(target, http, FakeRemote::ok(SHA_B)).with_component(UpdateComponent::Cli);
    let status = h.updater_optional(None).check_for_update();
    assert!(matches!(
        status,
        SelfUpdateStatus::NotInstalled {
            channel: UpdateChannel::Release(ref info)
        } if info.asset_name == asset
    ));

    let mut h_main = Harness::new(target, FakeHttp::new(), FakeRemote::ok(SHA_B))
        .with_component(UpdateComponent::Cli);
    h_main.config = h_main
        .config
        .with_strategy(UpdateCheckStrategy::SourceBranchOnly);
    let main_status = h_main.updater_optional(None).check_for_update();
    assert!(matches!(
        main_status,
        SelfUpdateStatus::NotInstalled {
            channel: UpdateChannel::SourceBuild {
                ref remote_sha,
                fallback_reason: ReleaseFallbackReason::ExplicitSourceBranch,
            }
        } if remote_sha == SHA_B
    ));
}

#[test]
fn cli_installed_reports_update_available_and_up_to_date() {
    let target = PlatformTarget::MacOsAarch64;
    let asset = UpdateComponent::Cli.asset_name(target);
    let body = format!(
        r#"{{
            "tag_name": "v0.2.0",
            "assets": [
                {{"name": "{asset}", "browser_download_url": "https://example.test/{asset}"}},
                {{"name": "{CHECKSUMS_ASSET_NAME}", "browser_download_url": "https://example.test/{CHECKSUMS_ASSET_NAME}"}}
            ]
        }}"#
    );
    let api_url = SelfUpdateConfig::default().latest_release_api_url();
    let http_outdated = FakeHttp::new().with_text(&api_url, Ok(json_response(body.clone())));
    let h_outdated = Harness::new(target, http_outdated, FakeRemote::ok(SHA_B))
        .with_component(UpdateComponent::Cli);
    assert!(matches!(
        h_outdated.updater("0.1.0", Some(SHA_A)).check_for_update(),
        SelfUpdateStatus::UpdateAvailable {
            channel: UpdateChannel::Release(ref info),
            ..
        } if info.asset_name == asset
    ));

    let http_current = FakeHttp::new().with_text(&api_url, Ok(json_response(body)));
    let h_current = Harness::new(target, http_current, FakeRemote::ok(SHA_B))
        .with_component(UpdateComponent::Cli);
    assert!(matches!(
        h_current.updater("0.2.0", Some(SHA_B)).check_for_update(),
        SelfUpdateStatus::UpToDate {
            channel: UpToDateChannel::Release,
            ..
        }
    ));

    let mut h_main = Harness::new(target, FakeHttp::new(), FakeRemote::ok(SHA_A))
        .with_component(UpdateComponent::Cli);
    h_main.config = h_main
        .config
        .with_strategy(UpdateCheckStrategy::SourceBranchOnly);
    assert!(matches!(
        h_main.updater("0.1.0", Some(SHA_A)).check_for_update(),
        SelfUpdateStatus::UpToDate {
            channel: UpToDateChannel::SourceBuild,
            ..
        }
    ));
}

#[test]
fn apply_to_path_installs_and_replaces_cli_from_release_and_source() {
    let target = PlatformTarget::MacOsAarch64;
    let asset = UpdateComponent::Cli.asset_name(target);
    let dir = TempDir::new().unwrap();
    let tgz = dir.path().join(&asset);
    create_tar_gz(&tgz, CLI_BINARY_BASENAME, b"cli-release-v0.2.0");
    let sum = compute_file_sha256(&tgz).unwrap();
    let sums = format!("{sum}  {asset}\n");
    let api_url = SelfUpdateConfig::default().latest_release_api_url();
    let body = format!(
        r#"{{
            "tag_name": "v0.2.0",
            "assets": [
                {{"name": "{asset}", "browser_download_url": "https://example.test/{asset}"}},
                {{"name": "{CHECKSUMS_ASSET_NAME}", "browser_download_url": "https://example.test/{CHECKSUMS_ASSET_NAME}"}}
            ]
        }}"#
    );
    let http = FakeHttp::new()
        .with_text(&api_url, Ok(json_response(body)))
        .with_file(
            &format!("https://example.test/{CHECKSUMS_ASSET_NAME}"),
            sums.into_bytes(),
        )
        .with_file(
            &format!("https://example.test/{asset}"),
            fs::read(&tgz).unwrap(),
        );
    let h = Harness::new(target, http, FakeRemote::ok(SHA_B)).with_component(UpdateComponent::Cli);
    let updater = h.updater_optional(None);
    let SelfUpdateStatus::NotInstalled { channel } = updater.check_for_update() else {
        panic!("expected not installed release channel")
    };
    let dest = dir.path().join("bin").join(CLI_BINARY_BASENAME);
    let apply_rel = ApplyRequest {
        channel: &channel,
        cancel: &AtomicBool::new(false),
    };
    let outcome = updater
        .apply_to_path(
            &PathInstallRequest {
                apply: &apply_rel,
                dest: &dest,
                installer: &SystemBinaryInstaller,
            },
            &mut |_| {},
        )
        .unwrap();
    assert!(!outcome.restarted && outcome.cleanup_warning.is_none());
    assert_eq!(fs::read(&dest).unwrap(), b"cli-release-v0.2.0");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_ne!(fs::metadata(&dest).unwrap().permissions().mode() & 0o111, 0);
    }

    let h_src = Harness::new(target, FakeHttp::new(), FakeRemote::ok(SHA_B))
        .with_component(UpdateComponent::Cli)
        .with_cli_source_runner(false);
    let src_channel = UpdateChannel::SourceBuild {
        remote_sha: SHA_B.to_owned(),
        fallback_reason: ReleaseFallbackReason::ExplicitSourceBranch,
    };
    let apply_src = ApplyRequest {
        channel: &src_channel,
        cancel: &AtomicBool::new(false),
    };
    let src_outcome = h_src
        .updater("0.1.0", Some(SHA_A))
        .apply_to_path(
            &PathInstallRequest {
                apply: &apply_src,
                dest: &dest,
                installer: &SystemBinaryInstaller,
            },
            &mut |_| {},
        )
        .unwrap();
    assert!(!src_outcome.restarted && src_outcome.cleanup_warning.is_none());
    assert_eq!(fs::read(&dest).unwrap(), b"new-source-binary");
    assert!(
        h_src
            .runner
            .recorded()
            .iter()
            .any(|c| c.contains("cargo build --release --locked -p launcher-cli"))
    );
}

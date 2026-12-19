//! Hybrid self-update engine: GitHub Releases (with SHA-256 verification) and source-build fallback.

pub mod archive;
pub mod config;
pub mod error;
pub mod http;
pub mod release;
pub mod replace;
pub mod source_build;
pub mod updater;
pub mod verify;

pub use archive::{ExtractSpec, MAX_BINARY_BYTES, extract_binary};
pub use config::{
    BINARY_BASENAME, BuildInfo, CHECKSUMS_ASSET_NAME, CLI_BINARY_BASENAME, CLI_CRATE_NAME,
    DEFAULT_BRANCH, DEFAULT_GIT_URL, DEFAULT_GITHUB_REPO, PlatformTarget, SELF_TOOL_ID,
    SelfUpdateConfig, UpdateCheckStrategy, UpdateComponent, commit_shas_match,
    normalize_commit_sha, parse_cli_version_output, probe_cli_build_info,
};
pub use error::SelfUpdateError;
pub use http::{DownloadRequest, HttpClient, HttpError, HttpResponse, UreqHttpClient};
pub use release::{
    ReleaseAssetInfo, ReleaseCheckRequest, ReleaseCheckResult, ReleaseFallbackReason,
    check_github_release, parse_release_tag,
};
pub use replace::{
    BinaryInstaller, BinaryReplacer, ProcessRestarter, SystemBinaryInstaller, SystemBinaryReplacer,
    SystemProcessRestarter,
};
pub use source_build::{SourceBuildRequest, build_from_source, clean_source_target};
pub use updater::{
    ApplyRequest, PathInstallRequest, SelfUpdateOutcome, SelfUpdateStatus, SelfUpdater,
    SelfUpdaterDeps, UpToDateChannel, UpdateChannel,
};
pub use verify::{compute_file_sha256, parse_sha256_sums, verify_file_sha256};

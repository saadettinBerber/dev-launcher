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
    BINARY_BASENAME, BuildInfo, CHECKSUMS_ASSET_NAME, DEFAULT_BRANCH, DEFAULT_GIT_URL,
    DEFAULT_GITHUB_REPO, PlatformTarget, SELF_TOOL_ID, SelfUpdateConfig, UpdateCheckStrategy,
    normalize_commit_sha,
};
pub use error::SelfUpdateError;
pub use http::{DownloadRequest, HttpClient, HttpError, HttpResponse, UreqHttpClient};
pub use release::{
    ReleaseAssetInfo, ReleaseCheckRequest, ReleaseCheckResult, ReleaseFallbackReason,
    check_github_release, parse_release_tag,
};
pub use replace::{BinaryReplacer, ProcessRestarter, SystemBinaryReplacer, SystemProcessRestarter};
pub use source_build::{SourceBuildRequest, build_from_source, clean_source_target};
pub use updater::{
    ApplyRequest, SelfUpdateOutcome, SelfUpdateStatus, SelfUpdater, SelfUpdaterDeps,
    UpToDateChannel, UpdateChannel,
};
pub use verify::{compute_file_sha256, parse_sha256_sums, verify_file_sha256};

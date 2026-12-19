//! Tool catalog manifest, user overrides, icon helpers, local installation state, settings, and commit SHA checks.

pub mod error;
pub mod icons;
pub mod manifest;
pub mod state;
pub mod status;
pub mod user_catalog;

pub use error::CatalogError;
pub use icons::{MAX_ICON_FILE_BYTES, import_icon_file, validate_icon_source};
pub use manifest::{
    BUNDLED_CATALOG_TOML, CORE_PREREQUISITES, Catalog, SUPPORTED_ICON_EXTENSIONS, ToolIcon,
    ToolKind, ToolOrigin, ToolSpec, ToolSpecDraft, collect_prerequisite_names, derive_monogram,
    parse_command_args, parse_requires_list, redact_url_credentials, resolve_git_url,
    slugify_tool_id, validate_repo_spec,
};
pub use state::{
    DEFAULT_ACCENT, DEFAULT_CHECK_INTERVAL_MINUTES, InstalledRecord, InstalledState,
    LauncherSettings, SelfUpdateChannelPreference, ThemePreference, ViewMode,
};
pub use status::{
    ExternalInstallation, ExternalSource, ExternalVersionState, GitLocalCommitLookup,
    GitLsRemoteLookup, LocalCommitLookup, NoLocalCommitLookup, RemoteCommitLookup, ToolStatus,
    evaluate_catalog, evaluate_tool_status, evaluate_tool_status_with_external,
    evaluate_tool_status_with_external_and_local, git_urls_match, parse_ls_remote_sha,
    parse_ls_remote_sha_for_ref, short_sha,
};
pub use user_catalog::{USER_CATALOG_SCHEMA_VERSION, UserCatalog};

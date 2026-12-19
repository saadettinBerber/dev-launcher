//! Tool catalog manifest, user overrides, local installation state, settings, and commit SHA checks.

pub mod error;
pub mod manifest;
pub mod state;
pub mod status;
pub mod user_catalog;

pub use error::CatalogError;
pub use manifest::{
    BUNDLED_CATALOG_TOML, Catalog, SUPPORTED_ICON_EXTENSIONS, ToolIcon, ToolKind, ToolOrigin,
    ToolSpec, ToolSpecDraft, redact_url_credentials, resolve_git_url, validate_repo_spec,
};
pub use state::{
    DEFAULT_ACCENT, DEFAULT_CHECK_INTERVAL_MINUTES, InstalledRecord, InstalledState,
    LauncherSettings, ThemePreference, ViewMode,
};
pub use status::{
    GitLsRemoteLookup, RemoteCommitLookup, ToolStatus, evaluate_catalog, evaluate_tool_status,
    parse_ls_remote_sha, parse_ls_remote_sha_for_ref,
};
pub use user_catalog::{USER_CATALOG_SCHEMA_VERSION, UserCatalog};

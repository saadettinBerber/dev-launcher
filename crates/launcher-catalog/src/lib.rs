//! Tool catalog manifest, local installation state, settings, and commit SHA checks.

pub mod error;
pub mod manifest;
pub mod state;
pub mod status;

pub use error::CatalogError;
pub use manifest::{BUNDLED_CATALOG_TOML, Catalog, ToolKind, ToolSpec};
pub use state::{
    DEFAULT_ACCENT, DEFAULT_CHECK_INTERVAL_MINUTES, InstalledRecord, InstalledState,
    LauncherSettings, ThemePreference, ViewMode,
};
pub use status::{
    GitLsRemoteLookup, RemoteCommitLookup, ToolStatus, evaluate_catalog, evaluate_tool_status,
    parse_ls_remote_sha,
};

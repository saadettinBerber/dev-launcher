use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error("failed to parse catalog manifest: {0}")]
    ParseCatalog(#[from] toml::de::Error),
    #[error("failed to parse state file {path}: {source}")]
    ParseState {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("failed to serialize state file: {0}")]
    SerializeState(#[from] serde_json::Error),
    #[error("unsupported user catalog schema version {found} (supported: {supported})")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    #[error("duplicate tool id in catalog: {0}")]
    DuplicateToolId(String),
    #[error("tool not found in catalog: {0}")]
    ToolNotFound(String),
    #[error("cannot delete bundled tool '{0}'; reset it to defaults instead")]
    CannotDeleteBundledTool(String),
    #[error("override key '{key}' does not match tool id '{tool_id}'")]
    OverrideIdMismatch { key: String, tool_id: String },
    #[error("invalid catalog field '{field}' for tool '{tool_id}': {reason}")]
    InvalidField {
        tool_id: String,
        field: &'static str,
        reason: String,
    },
    #[error("invalid icon file {path}: {reason}")]
    InvalidIcon { path: PathBuf, reason: String },
    #[error("failed to look up remote commit for {repo}: {message}")]
    RemoteLookupFailed { repo: String, message: String },
    #[error("filesystem error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

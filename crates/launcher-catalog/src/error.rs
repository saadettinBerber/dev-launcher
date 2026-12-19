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
    #[error("duplicate tool id in catalog: {0}")]
    DuplicateToolId(String),
    #[error("invalid catalog field '{field}' for tool '{tool_id}'")]
    InvalidField {
        tool_id: String,
        field: &'static str,
    },
    #[error("failed to look up remote commit for {repo}: {message}")]
    RemoteLookupFailed { repo: String, message: String },
    #[error("filesystem error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

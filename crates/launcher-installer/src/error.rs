use std::path::PathBuf;

use launcher_catalog::CatalogError;
use launcher_platform::PlatformError;

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error("missing required prerequisite '{name}' for tool '{tool_id}'")]
    MissingPrerequisite { tool_id: String, name: String },
    #[error("command '{program}' failed (exit {exit_code:?}): {details}")]
    CommandFailed {
        program: String,
        exit_code: Option<i32>,
        details: String,
    },
    #[error("knowledge link source does not exist: {0}")]
    MissingLinkSource(PathBuf),
    #[error("invalid commit SHA returned from git for {repo_url}: '{raw}'")]
    InvalidCommitSha { repo_url: String, raw: String },
    #[error("installation cancelled for tool '{tool_id}'")]
    Cancelled { tool_id: String },
    #[error("filesystem error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

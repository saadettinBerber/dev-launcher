use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("could not determine user home directory")]
    MissingHomeDir,
    #[error("could not determine system config directory")]
    MissingConfigDir,
    #[error("could not determine system local data directory")]
    MissingDataDir,
    #[error("link target does not exist: {0}")]
    TargetNotFound(PathBuf),
    #[error("link target is not a directory: {0}")]
    TargetNotDirectory(PathBuf),
    #[error("cannot replace non-symlink entry at link path: {0}")]
    LinkTargetOccupied(PathBuf),
    #[error("filesystem error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

//! Source clone/pull, build/install adapters, shared workspace coordination, and post-build cleanup.

pub mod error;
pub mod git;
pub mod installer;
pub mod runner;
pub mod workspace;

pub use error::InstallError;
pub use git::{
    GitErrorKind, RepoSyncSpec, SyncContext, classify_git_failure, sync_repository,
    sync_repository_guarded,
};
pub use installer::{InstallResult, Installer, PrerequisiteChecker, SystemPrerequisiteChecker};
pub use runner::{
    CommandOutput, CommandRunner, CommandSpec, RunContext, SystemCommandRunner, run_command_checked,
};
pub use workspace::{
    DeleteToolOutcome, LauncherWorkspace, LoadMode, ResetToolOutcome, SaveToolOutcome,
};

pub fn crate_name() -> &'static str {
    env!("CARGO_PKG_NAME")
}

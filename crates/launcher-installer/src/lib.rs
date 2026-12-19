//! Source clone/pull, build/install adapters, and post-build cleanup.

pub mod error;
pub mod git;
pub mod installer;
pub mod runner;

pub use error::InstallError;
pub use git::{GitErrorKind, classify_git_failure, sync_repository};
pub use installer::{InstallResult, Installer, PrerequisiteChecker, SystemPrerequisiteChecker};
pub use runner::{CommandOutput, CommandRunner, CommandSpec, SystemCommandRunner};

pub fn crate_name() -> &'static str {
    env!("CARGO_PKG_NAME")
}

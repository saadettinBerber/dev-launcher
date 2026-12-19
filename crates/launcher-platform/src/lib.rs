//! Operating-system path resolution, prerequisite discovery, and filesystem helpers.

pub mod discovery;
pub mod error;
pub mod fs_link;
pub mod paths;
pub mod prereq;
#[cfg(test)]
pub(crate) mod test_support;

pub use discovery::{
    CliInstallTarget, CliSearchEnv, find_binary_on_system, find_repo_in_scan_dirs,
    inspect_knowledge_link, is_path_inside, resolve_cli_install_target,
    resolve_cli_install_target_in, resolve_symlink_target,
};
pub use error::PlatformError;
pub use fs_link::{ensure_dir, remove_directory_link, sync_directory_link};
pub use paths::{LauncherPaths, SystemBaseDirs, TargetOs};
pub use prereq::{
    PrerequisiteStatus, augmented_path_env, check_prerequisites, find_executable_in_dirs,
    missing_prerequisites, parse_version_token,
};

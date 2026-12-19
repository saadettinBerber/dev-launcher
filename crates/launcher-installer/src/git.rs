use std::path::Path;
use std::sync::atomic::AtomicBool;

use launcher_platform::ensure_dir;

use crate::error::InstallError;
use crate::runner::{CommandRunner, CommandSpec, run_checked_cancellable};

const COMMIT_SHA_HEX_LEN: usize = 40;

pub fn sync_repository(
    repo_url: &str,
    branch: &str,
    dest_dir: &Path,
    runner: &dyn CommandRunner,
    on_log: &mut dyn FnMut(&str),
) -> Result<String, InstallError> {
    let never_cancel = AtomicBool::new(false);
    sync_repository_cancellable(
        repo_url,
        branch,
        dest_dir,
        runner,
        &never_cancel,
        "",
        on_log,
    )
}

pub(crate) fn sync_repository_cancellable(
    repo_url: &str,
    branch: &str,
    dest_dir: &Path,
    runner: &dyn CommandRunner,
    cancel: &AtomicBool,
    tool_id: &str,
    on_log: &mut dyn FnMut(&str),
) -> Result<String, InstallError> {
    if dest_dir.join(".git").exists() {
        on_log(&format!("Updating {} ({branch})", dest_dir.display()));
        let fetch = CommandSpec::new("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["fetch", "origin", branch])
            .cwd(dest_dir);
        run_checked_cancellable(runner, &fetch, cancel, tool_id, on_log)?;

        let checkout = CommandSpec::new("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["checkout", branch])
            .cwd(dest_dir);
        run_checked_cancellable(runner, &checkout, cancel, tool_id, on_log)?;

        let pull = CommandSpec::new("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["pull", "--ff-only", "origin", branch])
            .cwd(dest_dir);
        run_checked_cancellable(runner, &pull, cancel, tool_id, on_log)?;
    } else {
        if let Some(parent) = dest_dir.parent() {
            ensure_dir(parent)?;
        }
        on_log(&format!("Cloning {repo_url} ({branch})"));
        let dest = dest_dir.to_string_lossy().into_owned();
        let clone = CommandSpec::new("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args([
                "clone",
                "--branch",
                branch,
                "--single-branch",
                repo_url,
                &dest,
            ]);
        run_checked_cancellable(runner, &clone, cancel, tool_id, on_log)?;
    }

    let rev_parse = CommandSpec::new("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["rev-parse", "HEAD"])
        .cwd(dest_dir);
    let output = run_checked_cancellable(runner, &rev_parse, cancel, tool_id, on_log)?;
    let raw_sha = output.stdout.trim();
    if is_valid_commit_sha(raw_sha) {
        Ok(raw_sha.to_ascii_lowercase())
    } else {
        Err(InstallError::InvalidCommitSha {
            repo_url: repo_url.to_owned(),
            raw: raw_sha.to_owned(),
        })
    }
}

fn is_valid_commit_sha(value: &str) -> bool {
    value.len() == COMMIT_SHA_HEX_LEN && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

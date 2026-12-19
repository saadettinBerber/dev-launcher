use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use launcher_catalog::{git_urls_match, redact_url_credentials};
use launcher_platform::ensure_dir;

use crate::error::InstallError;
use crate::runner::{CommandOutput, CommandRunner, CommandSpec};

const COMMIT_SHA_HEX_LEN: usize = 40;
const DEFAULT_GIT_SSH_COMMAND: &str = "ssh -o BatchMode=yes -o ConnectTimeout=15";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitErrorKind {
    SshHostKey,
    SshAuth,
    HttpsAuth,
    BranchNotFound,
    NetworkTimeout,
    Other,
}

pub fn classify_git_failure(
    repo_url: &str,
    branch: &str,
    details: &str,
) -> (GitErrorKind, Option<String>) {
    let lower = details.to_ascii_lowercase();
    if lower.contains("host key verification failed") || lower.contains("known_hosts") {
        let host = extract_ssh_host(repo_url).unwrap_or("sunucu");
        return (
            GitErrorKind::SshHostKey,
            Some(format!(
                "SSH sunucu anahtarı doğrulanamadı ({host}). Terminalde bir kez `ssh -T git@{host}` çalıştırıp onaylayın."
            )),
        );
    }
    if lower.contains("permission denied (publickey")
        || lower.contains("publickey")
        || (repo_url.starts_with("git@") || repo_url.starts_with("ssh://"))
            && lower.contains("could not read from remote repository")
    {
        return (
            GitErrorKind::SshAuth,
            Some(
                "SSH kimlik doğrulaması başarısız. Anahtarın ssh-agent içinde yüklü olduğunu (`ssh-add -l`) ve git sağlayıcısında tanımlı olduğunu kontrol edin."
                    .to_owned(),
            ),
        );
    }
    if lower.contains("terminal prompts disabled")
        || lower.contains("authentication failed")
        || lower.contains("could not read username")
        || lower.contains("could not read password")
        || lower.contains("repository") && lower.contains("not found")
    {
        return (
            GitErrorKind::HttpsAuth,
            Some(
                "HTTPS kimlik doğrulaması başarısız veya depo erişilemiyor. Git credential helper (Keychain / GCM) yapılandırın ya da SSH URL kullanın."
                    .to_owned(),
            ),
        );
    }
    if lower.contains("couldn't find remote ref")
        || lower.contains("remote branch") && lower.contains("not found")
    {
        return (
            GitErrorKind::BranchNotFound,
            Some(format!("Uzak depoda '{branch}' dalı bulunamadı.")),
        );
    }
    if lower.contains("could not resolve host")
        || lower.contains("timed out")
        || lower.contains("failed to connect")
        || lower.contains("network is unreachable")
    {
        return (
            GitErrorKind::NetworkTimeout,
            Some(
                "Uzak sunucuya ulaşılamadı. İnternet veya VPN bağlantınızı kontrol edin."
                    .to_owned(),
            ),
        );
    }
    (GitErrorKind::Other, None)
}

fn extract_ssh_host(repo_url: &str) -> Option<&str> {
    if let Some(rest) = repo_url.strip_prefix("ssh://") {
        let after_user = rest.split_once('@').map_or(rest, |(_, host)| host);
        let host_port = after_user.split('/').next()?;
        return host_port.split(':').next().filter(|host| !host.is_empty());
    }
    let (_, rest) = repo_url.split_once('@')?;
    let (host, _) = rest.split_once(':')?;
    (!host.is_empty()).then_some(host)
}

fn git_command(args: &[&str], cwd: Option<&Path>) -> CommandSpec {
    let mut cmd = CommandSpec::new("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .args(["-c", "credential.interactive=never"]);
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        cmd = cmd.env("GIT_SSH_COMMAND", DEFAULT_GIT_SSH_COMMAND);
    }
    cmd = cmd.args(args.iter().copied());
    if let Some(dir) = cwd {
        cmd = cmd.cwd(dir);
    }
    cmd
}

fn run_git_checked(
    runner: &dyn CommandRunner,
    spec: &CommandSpec,
    cancel: &AtomicBool,
    tool_id: &str,
    repo_url: &str,
    branch: &str,
    on_log: &mut dyn FnMut(&str),
) -> Result<CommandOutput, InstallError> {
    let output = runner.run_cancellable(spec, cancel, tool_id, &mut |line| {
        on_log(&redact_url_credentials(line));
    })?;
    if !output.success {
        let safe_repo = redact_url_credentials(repo_url);
        let safe_details = redact_url_credentials(&output.failure_details());
        let (_, hint) = classify_git_failure(repo_url, branch, &safe_details);
        if let Some(ref hint_text) = hint {
            on_log(&format!("İpucu: {hint_text}"));
        }
        return Err(InstallError::GitFailed {
            repo_url: safe_repo,
            hint,
            details: safe_details,
        });
    }
    Ok(output)
}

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

pub struct RepoSyncSpec<'a> {
    pub repo_url: &'a str,
    pub branch: &'a str,
    pub dest_dir: &'a Path,
}

pub struct ExternalRepoSyncSpec<'a> {
    pub repo_url: &'a str,
    pub branch: &'a str,
    pub external_path: &'a Path,
}

pub struct SyncContext<'a> {
    pub runner: &'a dyn CommandRunner,
    pub cancel: &'a AtomicBool,
    pub tool_id: &'a str,
    pub on_log: &'a mut dyn FnMut(&str),
}

pub fn sync_repository_guarded(
    spec: &RepoSyncSpec<'_>,
    ctx: &mut SyncContext<'_>,
) -> Result<String, InstallError> {
    sync_repository_cancellable(
        spec.repo_url,
        spec.branch,
        spec.dest_dir,
        ctx.runner,
        ctx.cancel,
        ctx.tool_id,
        ctx.on_log,
    )
}

pub(crate) fn sync_external_repository_cancellable(
    spec: &ExternalRepoSyncSpec<'_>,
    ctx: &mut SyncContext<'_>,
) -> Result<(PathBuf, String), InstallError> {
    let repo_root = resolve_external_repo_root(spec.external_path, ctx)?;
    verify_external_origin(&repo_root, spec.repo_url, ctx)?;
    verify_external_branch_and_clean_tree(&repo_root, spec, ctx)?;
    fetch_and_fast_forward_external(&repo_root, spec, ctx)?;
    let sha = read_head_commit_sha(&repo_root, spec, ctx)?;
    Ok((repo_root, sha))
}

fn resolve_external_repo_root(
    external_path: &Path,
    ctx: &SyncContext<'_>,
) -> Result<PathBuf, InstallError> {
    if !external_path.is_dir() {
        return Err(external_blocked(
            ctx.tool_id,
            external_path,
            "harici yol bir dizin değil",
        ));
    }

    let toplevel_cmd = git_command(&["rev-parse", "--show-toplevel"], Some(external_path));
    let toplevel_out =
        ctx.runner
            .run_cancellable(&toplevel_cmd, ctx.cancel, ctx.tool_id, &mut |_| {})?;
    let toplevel = toplevel_out.stdout.trim();
    if !toplevel_out.success || toplevel.is_empty() {
        return Err(external_blocked(
            ctx.tool_id,
            external_path,
            "dizin geçerli bir git deposu değil",
        ));
    }
    Ok(PathBuf::from(toplevel))
}

fn verify_external_origin(
    repo_root: &Path,
    expected_repo_url: &str,
    ctx: &SyncContext<'_>,
) -> Result<(), InstallError> {
    let origin_cmd = git_command(&["remote", "get-url", "origin"], Some(repo_root));
    let origin_out =
        ctx.runner
            .run_cancellable(&origin_cmd, ctx.cancel, ctx.tool_id, &mut |_| {})?;
    if !origin_out.success || origin_out.stdout.trim().is_empty() {
        return Err(external_blocked(
            ctx.tool_id,
            repo_root,
            "harici depoda 'origin' uzak deposu tanımlı değil",
        ));
    }
    if !git_urls_match(origin_out.stdout.trim(), expected_repo_url) {
        return Err(external_blocked(
            ctx.tool_id,
            repo_root,
            "harici deponun 'origin' adresi araç tanımıyla eşleşmiyor",
        ));
    }
    Ok(())
}

fn verify_external_branch_and_clean_tree(
    repo_root: &Path,
    spec: &ExternalRepoSyncSpec<'_>,
    ctx: &mut SyncContext<'_>,
) -> Result<(), InstallError> {
    let branch_cmd = git_command(&["symbolic-ref", "--short", "HEAD"], Some(repo_root));
    let branch_out =
        ctx.runner
            .run_cancellable(&branch_cmd, ctx.cancel, ctx.tool_id, &mut |_| {})?;
    if !branch_out.success {
        return Err(external_blocked(
            ctx.tool_id,
            repo_root,
            "harici depo detached HEAD durumunda; otomatik güncelleme durduruldu",
        ));
    }
    let current_branch = branch_out.stdout.trim();
    if current_branch != spec.branch {
        return Err(external_blocked(
            ctx.tool_id,
            repo_root,
            &format!(
                "harici depo '{current_branch}' dalında; beklenen dal '{}'",
                spec.branch
            ),
        ));
    }

    let status_cmd = git_command(
        &["status", "--porcelain", "--untracked-files=no"],
        Some(repo_root),
    );
    let status_out = run_git_checked(
        ctx.runner,
        &status_cmd,
        ctx.cancel,
        ctx.tool_id,
        spec.repo_url,
        spec.branch,
        ctx.on_log,
    )?;
    if !status_out.stdout.trim().is_empty() {
        return Err(external_blocked(
            ctx.tool_id,
            repo_root,
            "harici depoda kaydedilmemiş değişiklikler var; güncelleme durduruldu",
        ));
    }
    Ok(())
}

fn fetch_and_fast_forward_external(
    repo_root: &Path,
    spec: &ExternalRepoSyncSpec<'_>,
    ctx: &mut SyncContext<'_>,
) -> Result<(), InstallError> {
    (ctx.on_log)(&format!(
        "Fetching {} ({})",
        repo_root.display(),
        spec.branch
    ));
    let refspec = format!(
        "+refs/heads/{}:refs/remotes/origin/{}",
        spec.branch, spec.branch
    );
    let fetch_cmd = git_command(&["fetch", "origin", "--", &refspec], Some(repo_root));
    run_git_checked(
        ctx.runner,
        &fetch_cmd,
        ctx.cancel,
        ctx.tool_id,
        spec.repo_url,
        spec.branch,
        ctx.on_log,
    )?;

    let remote_ref = format!("refs/remotes/origin/{}", spec.branch);
    (ctx.on_log)(&format!(
        "Fast-forwarding {} to origin/{}",
        repo_root.display(),
        spec.branch
    ));
    let merge_cmd = git_command(&["merge", "--ff-only", &remote_ref], Some(repo_root));
    let merge_out =
        ctx.runner
            .run_cancellable(&merge_cmd, ctx.cancel, ctx.tool_id, &mut |line| {
                (ctx.on_log)(&redact_url_credentials(line));
            })?;
    if merge_out.success {
        return Ok(());
    }

    let safe_details = redact_url_credentials(&merge_out.failure_details());
    let lower = safe_details.to_ascii_lowercase();
    if lower.contains("not possible to fast-forward")
        || lower.contains("cannot fast-forward")
        || lower.contains("would be overwritten by merge")
    {
        return Err(external_blocked(
            ctx.tool_id,
            repo_root,
            "yerel commit veya çakışan dosya nedeniyle fast-forward yapılamadı",
        ));
    }
    let safe_repo = redact_url_credentials(spec.repo_url);
    let (_, hint) = classify_git_failure(spec.repo_url, spec.branch, &safe_details);
    if let Some(ref hint_text) = hint {
        (ctx.on_log)(&format!("İpucu: {hint_text}"));
    }
    Err(InstallError::GitFailed {
        repo_url: safe_repo,
        hint,
        details: safe_details,
    })
}

fn read_head_commit_sha(
    repo_root: &Path,
    spec: &ExternalRepoSyncSpec<'_>,
    ctx: &mut SyncContext<'_>,
) -> Result<String, InstallError> {
    let safe_repo = redact_url_credentials(spec.repo_url);
    let rev_parse = git_command(&["rev-parse", "HEAD"], Some(repo_root));
    let rev_out = run_git_checked(
        ctx.runner,
        &rev_parse,
        ctx.cancel,
        ctx.tool_id,
        spec.repo_url,
        spec.branch,
        ctx.on_log,
    )?;
    let raw_sha = rev_out.stdout.trim();
    if is_valid_commit_sha(raw_sha) {
        Ok(raw_sha.to_ascii_lowercase())
    } else {
        Err(InstallError::InvalidCommitSha {
            repo_url: safe_repo,
            raw: raw_sha.to_owned(),
        })
    }
}

fn external_blocked(tool_id: &str, path: &Path, reason: &str) -> InstallError {
    InstallError::ExternalUpdateBlocked {
        tool_id: tool_id.to_owned(),
        path: path.to_path_buf(),
        reason: reason.to_owned(),
    }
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
    let safe_repo = redact_url_credentials(repo_url);

    if dest_dir.join(".git").exists() {
        sync_existing_remote(runner, cancel, tool_id, repo_url, branch, dest_dir, on_log)?;

        on_log(&format!("Fetching {} ({branch})", dest_dir.display()));
        let refspec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
        let fetch = git_command(
            &["fetch", "--prune", "origin", "--", &refspec],
            Some(dest_dir),
        );
        run_git_checked(runner, &fetch, cancel, tool_id, repo_url, branch, on_log)?;

        let remote_ref = format!("refs/remotes/origin/{branch}");
        let checkout = git_command(
            &[
                "checkout",
                "--force",
                "--no-track",
                "-B",
                branch,
                &remote_ref,
            ],
            Some(dest_dir),
        );
        run_git_checked(runner, &checkout, cancel, tool_id, repo_url, branch, on_log)?;
    } else {
        prepare_clean_clone_dir(dest_dir)?;
        if let Some(parent) = dest_dir.parent() {
            ensure_dir(parent)?;
        }
        on_log(&format!("Cloning {safe_repo} ({branch})"));
        let dest = dest_dir.to_string_lossy().into_owned();
        let clone = git_command(
            &[
                "clone",
                "--branch",
                branch,
                "--single-branch",
                "--",
                repo_url,
                &dest,
            ],
            None,
        );
        if let Err(err) = run_git_checked(runner, &clone, cancel, tool_id, repo_url, branch, on_log)
        {
            let _ = fs::remove_dir_all(dest_dir);
            return Err(err);
        }
    }

    let rev_parse = git_command(&["rev-parse", "HEAD"], Some(dest_dir));
    let output = run_git_checked(
        runner, &rev_parse, cancel, tool_id, repo_url, branch, on_log,
    )?;
    let raw_sha = output.stdout.trim();
    if is_valid_commit_sha(raw_sha) {
        Ok(raw_sha.to_ascii_lowercase())
    } else {
        Err(InstallError::InvalidCommitSha {
            repo_url: safe_repo,
            raw: raw_sha.to_owned(),
        })
    }
}

fn sync_existing_remote(
    runner: &dyn CommandRunner,
    cancel: &AtomicBool,
    tool_id: &str,
    repo_url: &str,
    branch: &str,
    dest_dir: &Path,
    on_log: &mut dyn FnMut(&str),
) -> Result<(), InstallError> {
    let get_url = git_command(&["remote", "get-url", "origin"], Some(dest_dir));
    let output = runner.run_cancellable(&get_url, cancel, tool_id, &mut |_| {})?;
    let safe_repo = redact_url_credentials(repo_url);

    if !output.success {
        on_log(&format!("Adding origin remote {safe_repo}"));
        let add_remote = git_command(&["remote", "add", "origin", "--", repo_url], Some(dest_dir));
        run_git_checked(
            runner,
            &add_remote,
            cancel,
            tool_id,
            repo_url,
            branch,
            on_log,
        )?;
        return Ok(());
    }

    let current_url = output.stdout.trim();
    if current_url != repo_url {
        on_log(&format!("Updating origin remote to {safe_repo}"));
        let set_url = git_command(
            &["remote", "set-url", "origin", "--", repo_url],
            Some(dest_dir),
        );
        run_git_checked(runner, &set_url, cancel, tool_id, repo_url, branch, on_log)?;
    }

    Ok(())
}

fn prepare_clean_clone_dir(dest_dir: &Path) -> Result<(), InstallError> {
    if !dest_dir.exists() {
        return Ok(());
    }
    let mut entries = fs::read_dir(dest_dir).map_err(|source| InstallError::Io {
        path: dest_dir.to_path_buf(),
        source,
    })?;
    if entries.next().is_none() {
        fs::remove_dir(dest_dir).map_err(|source| InstallError::Io {
            path: dest_dir.to_path_buf(),
            source,
        })?;
        return Ok(());
    }
    Err(InstallError::Io {
        path: dest_dir.to_path_buf(),
        source: std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "destination directory exists and is not a git repository",
        ),
    })
}

fn is_valid_commit_sha(value: &str) -> bool {
    value.len() == COMMIT_SHA_HEX_LEN && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::{GitErrorKind, classify_git_failure};

    #[test]
    fn classifies_common_ssh_https_branch_and_network_errors() {
        let (kind, hint) = classify_git_failure(
            "git@bitbucket.org:team/repo.git",
            "main",
            "Host key verification failed.",
        );
        assert_eq!(kind, GitErrorKind::SshHostKey);
        assert!(hint.expect("hint expected").contains("bitbucket.org"));

        let (kind, hint) = classify_git_failure(
            "git@github.com:org/private.git",
            "main",
            "git@github.com: Permission denied (publickey).",
        );
        assert_eq!(kind, GitErrorKind::SshAuth);
        assert!(hint.expect("hint expected").contains("ssh-agent"));

        let (kind, hint) = classify_git_failure(
            "https://bitbucket.org/team/repo.git",
            "main",
            "fatal: could not read Username for 'https://bitbucket.org': terminal prompts disabled",
        );
        assert_eq!(kind, GitErrorKind::HttpsAuth);
        assert!(hint.expect("hint expected").contains("credential helper"));

        let (kind, hint) = classify_git_failure(
            "https://gitlab.com/org/repo.git",
            "release/v2",
            "fatal: couldn't find remote ref refs/heads/release/v2",
        );
        assert_eq!(kind, GitErrorKind::BranchNotFound);
        assert!(hint.expect("hint expected").contains("release/v2"));

        let (kind, hint) = classify_git_failure(
            "https://git.internal/team/repo.git",
            "main",
            "fatal: unable to access: Failed to connect: Connection timed out",
        );
        assert_eq!(kind, GitErrorKind::NetworkTimeout);
        assert!(hint.expect("hint expected").contains("VPN"));
    }
}

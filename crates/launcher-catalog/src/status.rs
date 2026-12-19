use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::error::CatalogError;
use crate::manifest::{Catalog, ToolSpec, redact_url_credentials};
use crate::state::InstalledState;

const COMMIT_SHA_HEX_LEN: usize = 40;
const DEFAULT_GIT_SSH_COMMAND: &str = "ssh -o BatchMode=yes -o ConnectTimeout=15";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalSource {
    ManualPath,
    KnowledgeLink,
    SystemBinary,
    DiscoveryDir,
}

impl ExternalSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ManualPath => "manual_path",
            Self::KnowledgeLink => "knowledge_link",
            Self::SystemBinary => "system_binary",
            Self::DiscoveryDir => "discovery_dir",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ExternalVersionState {
    #[default]
    Unknown,
    UpToDate {
        local_sha: String,
    },
    UpdateAvailable {
        local_sha: String,
        remote_sha: String,
    },
    CheckFailed {
        local_sha: Option<String>,
        reason: String,
    },
}

impl ExternalVersionState {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::UpToDate { .. } => "up_to_date",
            Self::UpdateAvailable { .. } => "update_available",
            Self::CheckFailed { .. } => "check_failed",
        }
    }

    pub const fn is_git_backed(&self) -> bool {
        !matches!(self, Self::Unknown)
    }

    pub const fn has_update(&self) -> bool {
        matches!(self, Self::UpdateAvailable { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalInstallation {
    pub path: PathBuf,
    pub source: ExternalSource,
}

impl ExternalInstallation {
    pub fn to_tool_status(&self) -> ToolStatus {
        ToolStatus::External {
            path: self.path.clone(),
            source: self.source,
            version: ExternalVersionState::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolStatus {
    NotInstalled,
    External {
        path: PathBuf,
        source: ExternalSource,
        version: ExternalVersionState,
    },
    UpToDate {
        commit_sha: String,
    },
    UpdateAvailable {
        installed_sha: String,
        remote_sha: String,
    },
    CheckFailed {
        installed_sha: Option<String>,
        reason: String,
    },
}

pub trait RemoteCommitLookup {
    fn latest_commit_sha(&self, repo_url: &str, branch: &str) -> Result<String, CatalogError>;
}

pub trait LocalCommitLookup {
    fn local_commit_sha(
        &self,
        external: &ExternalInstallation,
        expected_repo_url: &str,
    ) -> Option<String>;
}

pub struct NoLocalCommitLookup;

impl LocalCommitLookup for NoLocalCommitLookup {
    fn local_commit_sha(
        &self,
        _external: &ExternalInstallation,
        _expected_repo_url: &str,
    ) -> Option<String> {
        None
    }
}

pub struct GitLocalCommitLookup;

impl LocalCommitLookup for GitLocalCommitLookup {
    fn local_commit_sha(
        &self,
        external: &ExternalInstallation,
        expected_repo_url: &str,
    ) -> Option<String> {
        if external.source == ExternalSource::SystemBinary || !external.path.is_dir() {
            return None;
        }
        let origin_url = run_readonly_git(&external.path, &["remote", "get-url", "origin"])?;
        if !git_urls_match(&origin_url, expected_repo_url) {
            return None;
        }
        let head = run_readonly_git(&external.path, &["rev-parse", "HEAD"])?;
        validate_sha(&head)
    }
}

pub fn git_urls_match(left: &str, right: &str) -> bool {
    let a = canonical_repo_identity(left);
    let b = canonical_repo_identity(right);
    !a.is_empty() && a == b
}

fn canonical_repo_identity(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    let without_git = strip_git_suffix(trimmed);
    if let Some(local_path) = without_git.strip_prefix("file://") {
        return strip_git_suffix(local_path.trim_end_matches('/')).to_owned();
    }
    if let Some((_, rest)) = without_git.split_once("://") {
        let host_and_path = rest.rsplit_once('@').map_or(rest, |(_, tail)| tail);
        return host_and_path.to_ascii_lowercase();
    }
    if is_scp_git_url(without_git) {
        let after_user = without_git
            .rsplit_once('@')
            .map_or(without_git, |(_, tail)| tail);
        if let Some((host, path)) = after_user.split_once(':') {
            return format!(
                "{}/{}",
                host.to_ascii_lowercase(),
                path.trim_start_matches('/').to_ascii_lowercase()
            );
        }
    }
    without_git.to_owned()
}

fn is_scp_git_url(value: &str) -> bool {
    if value.starts_with('/') || value.starts_with('.') {
        return false;
    }
    let Some((host_part, path_part)) = value.split_once(':') else {
        return false;
    };
    !host_part.is_empty()
        && !path_part.is_empty()
        && !host_part.contains('/')
        && !host_part.contains('\\')
        && !(host_part.len() == 1 && host_part.bytes().all(|b| b.is_ascii_alphabetic()))
}

fn strip_git_suffix(value: &str) -> &str {
    let bytes = value.as_bytes();
    if bytes.len() >= 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".git") {
        &value[..value.len() - 4]
    } else {
        value
    }
}

fn run_readonly_git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(dir)
        .args(args)
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never");
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    let trimmed = stdout.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

pub fn short_sha(sha: &str) -> String {
    sha.chars().take(7).collect()
}

pub fn parse_ls_remote_sha(stdout: &str) -> Option<String> {
    let first_line = stdout.lines().next()?.trim();
    let sha = first_line.split_whitespace().next()?;
    validate_sha(sha)
}

pub fn parse_ls_remote_sha_for_ref(stdout: &str, expected_ref: &str) -> Option<String> {
    for line in stdout.lines() {
        let mut parts = line.split_whitespace();
        let Some(sha) = parts.next() else {
            continue;
        };
        let Some(ref_name) = parts.next() else {
            continue;
        };
        if ref_name == expected_ref {
            return validate_sha(sha);
        }
    }
    None
}

fn validate_sha(raw: &str) -> Option<String> {
    let is_valid =
        raw.len() == COMMIT_SHA_HEX_LEN && raw.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_valid.then(|| raw.to_ascii_lowercase())
}

pub struct GitLsRemoteLookup;

impl RemoteCommitLookup for GitLsRemoteLookup {
    fn latest_commit_sha(&self, repo_url: &str, branch: &str) -> Result<String, CatalogError> {
        let ref_spec = format!("refs/heads/{branch}");
        let safe_repo = redact_url_credentials(repo_url);
        let mut cmd = Command::new("git");
        cmd.stdin(Stdio::null())
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GCM_INTERACTIVE", "never");
        if std::env::var_os("GIT_SSH_COMMAND").is_none() {
            cmd.env("GIT_SSH_COMMAND", DEFAULT_GIT_SSH_COMMAND);
        }

        let output = cmd
            .args([
                "-c",
                "credential.interactive=never",
                "-c",
                "http.lowSpeedLimit=1000",
                "-c",
                "http.lowSpeedTime=15",
                "ls-remote",
                "--heads",
                "--",
                repo_url,
                &ref_spec,
            ])
            .output()
            .map_err(|err| CatalogError::RemoteLookupFailed {
                repo: safe_repo.clone(),
                message: redact_url_credentials(&err.to_string()),
            })?;

        if !output.status.success() {
            let stderr = redact_url_credentials(String::from_utf8_lossy(&output.stderr).trim());
            return Err(CatalogError::RemoteLookupFailed {
                repo: safe_repo,
                message: if stderr.is_empty() {
                    format!("git ls-remote exited with status {}", output.status)
                } else {
                    stderr
                },
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_ls_remote_sha_for_ref(&stdout, &ref_spec).ok_or_else(|| {
            CatalogError::RemoteLookupFailed {
                repo: safe_repo,
                message: format!("could not parse commit SHA for {ref_spec}"),
            }
        })
    }
}

pub fn evaluate_tool_status(
    spec: &ToolSpec,
    installed: &InstalledState,
    lookup: &dyn RemoteCommitLookup,
) -> ToolStatus {
    evaluate_tool_status_with_external(spec, installed, None, lookup)
}

pub fn evaluate_tool_status_with_external(
    spec: &ToolSpec,
    installed: &InstalledState,
    external: Option<&ExternalInstallation>,
    lookup: &dyn RemoteCommitLookup,
) -> ToolStatus {
    evaluate_tool_status_with_external_and_local(
        spec,
        installed,
        external,
        lookup,
        &NoLocalCommitLookup,
    )
}

pub fn evaluate_tool_status_with_external_and_local(
    spec: &ToolSpec,
    installed: &InstalledState,
    external: Option<&ExternalInstallation>,
    remote_lookup: &dyn RemoteCommitLookup,
    local_lookup: &dyn LocalCommitLookup,
) -> ToolStatus {
    let installed_sha = installed
        .get(spec.id())
        .map(|record| record.commit_sha().to_ascii_lowercase());

    let Some(local_sha) = installed_sha else {
        let Some(ext) = external else {
            return ToolStatus::NotInstalled;
        };
        let repo_url = spec.git_url();
        let version = match local_lookup
            .local_commit_sha(ext, &repo_url)
            .and_then(|raw| validate_sha(&raw))
        {
            None => ExternalVersionState::Unknown,
            Some(ext_local_sha) => {
                match remote_lookup.latest_commit_sha(&repo_url, spec.branch()) {
                    Ok(remote_sha) => {
                        let normalized_remote = remote_sha.to_ascii_lowercase();
                        if ext_local_sha == normalized_remote {
                            ExternalVersionState::UpToDate {
                                local_sha: ext_local_sha,
                            }
                        } else {
                            ExternalVersionState::UpdateAvailable {
                                local_sha: ext_local_sha,
                                remote_sha: normalized_remote,
                            }
                        }
                    }
                    Err(err) => ExternalVersionState::CheckFailed {
                        local_sha: Some(ext_local_sha),
                        reason: err.to_string(),
                    },
                }
            }
        };
        return ToolStatus::External {
            path: ext.path.clone(),
            source: ext.source,
            version,
        };
    };

    match remote_lookup.latest_commit_sha(&spec.git_url(), spec.branch()) {
        Ok(remote_sha) => {
            let normalized_remote = remote_sha.to_ascii_lowercase();
            if local_sha == normalized_remote {
                ToolStatus::UpToDate {
                    commit_sha: local_sha,
                }
            } else {
                ToolStatus::UpdateAvailable {
                    installed_sha: local_sha,
                    remote_sha: normalized_remote,
                }
            }
        }
        Err(err) => ToolStatus::CheckFailed {
            installed_sha: Some(local_sha),
            reason: err.to_string(),
        },
    }
}

pub fn evaluate_catalog(
    catalog: &Catalog,
    installed: &InstalledState,
    lookup: &dyn RemoteCommitLookup,
) -> Vec<(String, ToolStatus)> {
    catalog
        .tools()
        .iter()
        .map(|spec| {
            let status = evaluate_tool_status(spec, installed, lookup);
            (spec.id().to_owned(), status)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        ExternalInstallation, ExternalSource, ExternalVersionState, GitLocalCommitLookup,
        LocalCommitLookup, RemoteCommitLookup, ToolStatus, evaluate_catalog, evaluate_tool_status,
        evaluate_tool_status_with_external, evaluate_tool_status_with_external_and_local,
        git_urls_match, parse_ls_remote_sha, parse_ls_remote_sha_for_ref,
    };
    use crate::error::CatalogError;
    use crate::manifest::Catalog;
    use crate::state::{InstalledRecord, InstalledState};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SHA_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct StubLocalLookup(Option<String>);

    impl LocalCommitLookup for StubLocalLookup {
        fn local_commit_sha(
            &self,
            _external: &ExternalInstallation,
            _expected_repo_url: &str,
        ) -> Option<String> {
            self.0.clone()
        }
    }

    struct TempGitDir(PathBuf);

    impl TempGitDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock after epoch")
                .as_nanos();
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "launcher-catalog-{label}-{}-{seq}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }
    }

    impl Drop for TempGitDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn run_git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("run git");
        assert!(
            output.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    struct StubLookup(Result<String, String>);

    impl RemoteCommitLookup for StubLookup {
        fn latest_commit_sha(&self, repo_url: &str, _branch: &str) -> Result<String, CatalogError> {
            self.0
                .clone()
                .map_err(|message| CatalogError::RemoteLookupFailed {
                    repo: repo_url.to_owned(),
                    message,
                })
        }
    }

    #[test]
    fn parses_valid_and_rejects_invalid_ls_remote_output() {
        let valid = format!("{SHA_A}\trefs/heads/main\n");
        assert_eq!(parse_ls_remote_sha(&valid), Some(SHA_A.to_owned()));

        let upper = format!("{}\trefs/heads/main\n", SHA_A.to_ascii_uppercase());
        assert_eq!(parse_ls_remote_sha(&upper), Some(SHA_A.to_owned()));

        assert_eq!(parse_ls_remote_sha(""), None);
        assert_eq!(parse_ls_remote_sha("not-a-sha\trefs/heads/main\n"), None);
        assert_eq!(parse_ls_remote_sha("123456\trefs/heads/main\n"), None);
    }

    #[test]
    fn parses_exact_ref_when_multiple_branches_share_prefix() {
        let output = format!("{SHA_B}\trefs/heads/main-v2\n{SHA_A}\trefs/heads/main\n");
        assert_eq!(
            parse_ls_remote_sha_for_ref(&output, "refs/heads/main"),
            Some(SHA_A.to_owned())
        );
        assert_eq!(
            parse_ls_remote_sha_for_ref(&output, "refs/heads/main-v2"),
            Some(SHA_B.to_owned())
        );
        assert_eq!(
            parse_ls_remote_sha_for_ref(&output, "refs/heads/develop"),
            None
        );
    }

    #[test]
    fn evaluates_not_installed_up_to_date_update_available_and_failed() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let kb = catalog.find("kb").expect("kb exists");
        let empty = InstalledState::default();

        let status = evaluate_tool_status(kb, &empty, &StubLookup(Ok(SHA_A.to_owned())));
        assert_eq!(status, ToolStatus::NotInstalled);

        let mut installed = InstalledState::default();
        installed.record("kb", InstalledRecord::new(SHA_A, 1_700_000_000, None));

        let up_to_date = evaluate_tool_status(kb, &installed, &StubLookup(Ok(SHA_A.to_owned())));
        assert_eq!(
            up_to_date,
            ToolStatus::UpToDate {
                commit_sha: SHA_A.to_owned()
            }
        );

        let update = evaluate_tool_status(kb, &installed, &StubLookup(Ok(SHA_B.to_owned())));
        assert_eq!(
            update,
            ToolStatus::UpdateAvailable {
                installed_sha: SHA_A.to_owned(),
                remote_sha: SHA_B.to_owned(),
            }
        );

        let failed = evaluate_tool_status(kb, &installed, &StubLookup(Err("offline".to_owned())));
        assert!(matches!(
            failed,
            ToolStatus::CheckFailed {
                installed_sha: Some(ref sha),
                ref reason,
            } if sha == SHA_A && reason.contains("offline")
        ));

        let all = evaluate_catalog(&catalog, &installed, &StubLookup(Ok(SHA_A.to_owned())));
        assert_eq!(all.len(), 8);
    }

    #[test]
    fn evaluate_with_external_prefers_managed_over_external_and_external_over_missing() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let kb = catalog.find("kb").expect("kb exists");
        let empty = InstalledState::default();
        let external = ExternalInstallation {
            path: PathBuf::from("/Users/dev/.cargo/bin/kb"),
            source: ExternalSource::SystemBinary,
        };

        let missing =
            evaluate_tool_status_with_external(kb, &empty, None, &StubLookup(Ok(SHA_A.to_owned())));
        assert_eq!(missing, ToolStatus::NotInstalled);

        let detected = evaluate_tool_status_with_external(
            kb,
            &empty,
            Some(&external),
            &StubLookup(Ok(SHA_A.to_owned())),
        );
        assert_eq!(
            detected,
            ToolStatus::External {
                path: PathBuf::from("/Users/dev/.cargo/bin/kb"),
                source: ExternalSource::SystemBinary,
                version: ExternalVersionState::Unknown,
            }
        );

        let mut installed = InstalledState::default();
        installed.record("kb", InstalledRecord::new(SHA_A, 1_700_000_000, None));
        let managed = evaluate_tool_status_with_external(
            kb,
            &installed,
            Some(&external),
            &StubLookup(Ok(SHA_A.to_owned())),
        );
        assert_eq!(
            managed,
            ToolStatus::UpToDate {
                commit_sha: SHA_A.to_owned()
            }
        );
    }

    #[test]
    fn evaluates_external_git_version_states_without_losing_metadata() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let dsh = catalog.find("dsh-bridge").expect("dsh-bridge exists");
        let empty = InstalledState::default();
        let external = ExternalInstallation {
            path: PathBuf::from("/Users/dev/dsh-bridge"),
            source: ExternalSource::DiscoveryDir,
        };

        let up_to_date = evaluate_tool_status_with_external_and_local(
            dsh,
            &empty,
            Some(&external),
            &StubLookup(Ok(SHA_A.to_owned())),
            &StubLocalLookup(Some(SHA_A.to_owned())),
        );
        assert_eq!(
            up_to_date,
            ToolStatus::External {
                path: external.path.clone(),
                source: ExternalSource::DiscoveryDir,
                version: ExternalVersionState::UpToDate {
                    local_sha: SHA_A.to_owned(),
                },
            }
        );

        let outdated = evaluate_tool_status_with_external_and_local(
            dsh,
            &empty,
            Some(&external),
            &StubLookup(Ok(SHA_B.to_owned())),
            &StubLocalLookup(Some(SHA_A.to_owned())),
        );
        assert_eq!(
            outdated,
            ToolStatus::External {
                path: external.path.clone(),
                source: ExternalSource::DiscoveryDir,
                version: ExternalVersionState::UpdateAvailable {
                    local_sha: SHA_A.to_owned(),
                    remote_sha: SHA_B.to_owned(),
                },
            }
        );

        let failed = evaluate_tool_status_with_external_and_local(
            dsh,
            &empty,
            Some(&external),
            &StubLookup(Err("offline".to_owned())),
            &StubLocalLookup(Some(SHA_A.to_owned())),
        );
        assert!(matches!(
            failed,
            ToolStatus::External {
                source: ExternalSource::DiscoveryDir,
                version: ExternalVersionState::CheckFailed {
                    local_sha: Some(ref sha),
                    ref reason,
                },
                ..
            } if sha == SHA_A && reason.contains("offline")
        ));

        let unknown = ExternalVersionState::Unknown;
        let up_to_date_ver = ExternalVersionState::UpToDate {
            local_sha: SHA_A.to_owned(),
        };
        let outdated_ver = ExternalVersionState::UpdateAvailable {
            local_sha: SHA_A.to_owned(),
            remote_sha: SHA_B.to_owned(),
        };
        let failed_ver = ExternalVersionState::CheckFailed {
            local_sha: Some(SHA_A.to_owned()),
            reason: "offline".to_owned(),
        };
        assert!(!unknown.is_git_backed() && !unknown.has_update());
        assert!(up_to_date_ver.is_git_backed() && !up_to_date_ver.has_update());
        assert!(outdated_ver.is_git_backed() && outdated_ver.has_update());
        assert!(failed_ver.is_git_backed() && !failed_ver.has_update());
    }

    #[test]
    fn matches_equivalent_git_urls_and_rejects_different_repos() {
        assert!(git_urls_match(
            "https://github.com/saadettinBerber/coding-principles.git",
            "git@github.com:saadettinberber/coding-principles"
        ));
        assert!(git_urls_match(
            "ssh://git@github.com/owner/repo.git",
            "https://github.com/owner/repo/"
        ));
        assert!(!git_urls_match(
            "https://github.com/owner/repo-a.git",
            "https://github.com/owner/repo-b.git"
        ));
        assert!(!git_urls_match(
            "https://github.com/owner/repo.git",
            "https://gitlab.com/owner/repo.git"
        ));
    }

    #[test]
    fn git_local_commit_lookup_reads_subdir_verifies_origin_and_skips_binaries() {
        let temp = TempGitDir::new("ext-local");
        let repo = temp.0.join("coding-principles");
        let sub = repo.join("principles");
        fs::create_dir_all(&sub).expect("create subdir");
        run_git(&repo, &["init", "-b", "main"]);
        run_git(&repo, &["config", "user.email", "test@example.com"]);
        run_git(&repo, &["config", "user.name", "Test"]);
        run_git(
            &repo,
            &[
                "remote",
                "add",
                "origin",
                "git@github.com:saadettinBerber/coding-principles.git",
            ],
        );
        fs::write(sub.join("rule.md"), b"# rule\n").expect("write rule");
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-m", "feat: init"]);
        let expected_sha = run_git(&repo, &["rev-parse", "HEAD"]);

        let lookup = GitLocalCommitLookup;
        let expected_url = "https://github.com/saadettinBerber/coding-principles.git";

        let knowledge = ExternalInstallation {
            path: sub.clone(),
            source: ExternalSource::KnowledgeLink,
        };
        assert_eq!(
            lookup.local_commit_sha(&knowledge, expected_url),
            Some(expected_sha)
        );
        assert_eq!(
            lookup.local_commit_sha(&knowledge, "https://github.com/saadettinBerber/other.git"),
            None
        );

        let binary = ExternalInstallation {
            path: sub.join("rule.md"),
            source: ExternalSource::SystemBinary,
        };
        assert_eq!(lookup.local_commit_sha(&binary, expected_url), None);

        let manual_file = ExternalInstallation {
            path: sub.join("rule.md"),
            source: ExternalSource::ManualPath,
        };
        assert_eq!(lookup.local_commit_sha(&manual_file, expected_url), None);
    }
}

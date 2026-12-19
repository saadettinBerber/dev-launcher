use std::path::PathBuf;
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
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolStatus {
    NotInstalled,
    External {
        path: PathBuf,
        source: ExternalSource,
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
    let installed_sha = installed
        .get(spec.id())
        .map(|record| record.commit_sha().to_ascii_lowercase());

    let Some(local_sha) = installed_sha else {
        return external.map_or(
            ToolStatus::NotInstalled,
            ExternalInstallation::to_tool_status,
        );
    };

    match lookup.latest_commit_sha(&spec.git_url(), spec.branch()) {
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
        ExternalInstallation, ExternalSource, RemoteCommitLookup, ToolStatus, evaluate_catalog,
        evaluate_tool_status, evaluate_tool_status_with_external, parse_ls_remote_sha,
        parse_ls_remote_sha_for_ref,
    };
    use crate::error::CatalogError;
    use crate::manifest::Catalog;
    use crate::state::{InstalledRecord, InstalledState};
    use std::path::PathBuf;

    const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SHA_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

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
        assert_eq!(all.len(), 7);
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
}

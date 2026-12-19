use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::paths::TargetOs;

const WINDOWS_EXTENSIONS: &[&str] = &["exe", "cmd", "bat"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrerequisiteStatus {
    name: String,
    resolved_path: Option<PathBuf>,
    version: Option<String>,
}

impl PrerequisiteStatus {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_available(&self) -> bool {
        self.resolved_path.is_some()
    }

    pub fn resolved_path(&self) -> Option<&Path> {
        self.resolved_path.as_deref()
    }

    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }
}

pub fn parse_version_token(output: &str) -> Option<String> {
    let first_line = output.lines().find(|line| !line.trim().is_empty())?;
    for raw_token in first_line.split_whitespace() {
        let token = raw_token.trim_matches(|ch: char| {
            matches!(ch, ',' | ';' | '(' | ')' | '[' | ']' | ':' | '"' | '\'')
        });
        let stripped = token.strip_prefix('v').unwrap_or(token);
        if is_version_like(stripped) {
            return Some(stripped.to_owned());
        }
    }
    None
}

fn is_version_like(token: &str) -> bool {
    let mut parts = token.split('.');
    let Some(first) = parts.next() else {
        return false;
    };
    let Some(second) = parts.next() else {
        return false;
    };
    !first.is_empty()
        && first.bytes().all(|b| b.is_ascii_digit())
        && !second.is_empty()
        && second.bytes().all(|b| b.is_ascii_digit())
}

fn probe_version(path: &Path) -> Option<String> {
    let output = Command::new(path)
        .stdin(Stdio::null())
        .arg("--version")
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if let Some(version) = parse_version_token(&stdout) {
        return Some(version);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_version_token(&stderr)
}

pub fn find_executable_in_dirs(name: &str, dirs: &[PathBuf], os: TargetOs) -> Option<PathBuf> {
    if name.trim().is_empty() {
        return None;
    }

    let has_extension = Path::new(name).extension().is_some();

    for dir in dirs {
        match os {
            TargetOs::Windows if !has_extension => {
                for ext in WINDOWS_EXTENSIONS {
                    let candidate = dir.join(format!("{name}.{ext}"));
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
            _ => {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    None
}

pub fn missing_prerequisites(prereqs: &[PrerequisiteStatus], required: &[&str]) -> Vec<String> {
    required
        .iter()
        .filter(|name| {
            !prereqs
                .iter()
                .find(|status| status.name() == **name)
                .is_some_and(PrerequisiteStatus::is_available)
        })
        .map(|name| (*name).to_owned())
        .collect()
}

pub fn check_prerequisites(names: &[&str]) -> Vec<PrerequisiteStatus> {
    let search_dirs = default_search_dirs();
    let os = TargetOs::current();

    names
        .iter()
        .map(|name| {
            let resolved_path = find_executable_in_dirs(name, &search_dirs, os);
            let version = resolved_path.as_deref().and_then(probe_version);
            PrerequisiteStatus {
                name: (*name).to_owned(),
                resolved_path,
                version,
            }
        })
        .collect()
}

pub fn augmented_path_env() -> Option<OsString> {
    let mut seen = BTreeSet::new();
    let dirs: Vec<PathBuf> = default_search_dirs()
        .into_iter()
        .filter(|dir| !dir.as_os_str().is_empty() && seen.insert(dir.clone()))
        .collect();
    std::env::join_paths(dirs).ok()
}

pub(crate) fn env_path_dirs() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|path_var| std::env::split_paths(&path_var).collect())
        .unwrap_or_default()
}

pub(crate) fn default_search_dirs() -> Vec<PathBuf> {
    let mut result = env_path_dirs();

    if let Some(home) = dirs::home_dir() {
        result.push(home.join(".cargo").join("bin"));
        if !cfg!(target_os = "windows") {
            result.push(home.join(".local").join("bin"));
        }
    }

    if cfg!(target_os = "macos") {
        result.push(PathBuf::from("/opt/homebrew/bin"));
        result.push(PathBuf::from("/usr/local/bin"));
    }

    result
}

#[cfg(test)]
mod tests {
    use super::{find_executable_in_dirs, missing_prerequisites, parse_version_token};
    use crate::paths::TargetOs;
    use crate::test_support::TempDir;
    use std::fs;

    #[test]
    fn finds_unix_executable_in_search_dirs() {
        let dir = TempDir::new("prereq-unix");
        let binary = dir.0.join("git");
        fs::write(&binary, b"stub").expect("should write stub");

        let found = find_executable_in_dirs("git", std::slice::from_ref(&dir.0), TargetOs::MacOs);
        assert_eq!(found, Some(binary));
    }

    #[test]
    fn finds_windows_executable_with_exe_extension() {
        let dir = TempDir::new("win");
        let binary = dir.0.join("cargo.exe");
        fs::write(&binary, b"stub").expect("should write stub");

        let found =
            find_executable_in_dirs("cargo", std::slice::from_ref(&dir.0), TargetOs::Windows);
        assert_eq!(found, Some(binary));
    }

    #[test]
    fn returns_none_when_executable_is_missing() {
        let dir = TempDir::new("missing");
        let found = find_executable_in_dirs(
            "nonexistent-tool",
            std::slice::from_ref(&dir.0),
            TargetOs::Linux,
        );
        assert_eq!(found, None);
    }

    #[test]
    fn parses_common_cli_version_outputs() {
        assert_eq!(
            parse_version_token("git version 2.47.0"),
            Some("2.47.0".to_owned())
        );
        assert_eq!(
            parse_version_token("cargo 1.99.1 (5f94df478 2026-08-27)"),
            Some("1.99.1".to_owned())
        );
        assert_eq!(
            parse_version_token("v22.14.0\n"),
            Some("22.14.0".to_owned())
        );
        assert_eq!(parse_version_token("no version here"), None);
    }

    #[test]
    fn reports_missing_or_unprobed_prerequisites() {
        let statuses = vec![
            super::PrerequisiteStatus {
                name: "git".to_owned(),
                resolved_path: Some(std::path::PathBuf::from("/usr/bin/git")),
                version: Some("2.47.0".to_owned()),
            },
            super::PrerequisiteStatus {
                name: "node".to_owned(),
                resolved_path: None,
                version: None,
            },
        ];

        assert_eq!(
            missing_prerequisites(&statuses, &["git", "node", "dsh"]),
            vec!["node", "dsh"]
        );
        assert!(missing_prerequisites(&statuses, &["git"]).is_empty());
    }
}

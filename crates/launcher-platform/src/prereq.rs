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
        result.extend(extra_search_dirs_for_home(&home, TargetOs::current()));
    }

    if cfg!(target_os = "macos") {
        result.push(PathBuf::from("/opt/homebrew/bin"));
        result.push(PathBuf::from("/usr/local/bin"));
    }

    result
}

fn extra_search_dirs_for_home(home: &Path, os: TargetOs) -> Vec<PathBuf> {
    let mut dirs = vec![home.join(".cargo").join("bin")];

    if os == TargetOs::Windows {
        for candidate in [
            home.join("AppData").join("Roaming").join("npm"),
            home.join(".volta").join("bin"),
            home.join(".bun").join("bin"),
        ] {
            if candidate.is_dir() {
                dirs.push(candidate);
            }
        }
        return dirs;
    }

    dirs.push(home.join(".local").join("bin"));
    dirs.extend(nvm_node_bin_dirs(home));

    for candidate in [
        home.join("bin"),
        home.join(".volta").join("bin"),
        home.join(".fnm").join("current").join("bin"),
        home.join(".local")
            .join("share")
            .join("fnm")
            .join("current")
            .join("bin"),
        home.join(".bun").join("bin"),
        home.join(".npm-global").join("bin"),
        home.join(".local").join("share").join("mise").join("shims"),
        home.join(".asdf").join("shims"),
    ] {
        if candidate.is_dir() {
            dirs.push(candidate);
        }
    }

    dirs
}

fn nvm_node_bin_dirs(home: &Path) -> Vec<PathBuf> {
    let node_root = home.join(".nvm").join("versions").join("node");
    let Ok(entries) = std::fs::read_dir(&node_root) else {
        return Vec::new();
    };

    let mut versions: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            let bin = entry.path().join("bin");
            bin.is_dir().then_some((name, bin))
        })
        .collect();

    versions.sort_by(|(a_name, _), (b_name, _)| {
        parse_nvm_version(b_name)
            .cmp(&parse_nvm_version(a_name))
            .then_with(|| b_name.cmp(a_name))
    });

    if let Some(default_name) = read_nvm_default_alias(home) {
        let normalized_default = default_name.strip_prefix('v').unwrap_or(&default_name);
        if let Some(idx) = versions
            .iter()
            .position(|(name, _)| name.strip_prefix('v').unwrap_or(name) == normalized_default)
        {
            let preferred = versions.remove(idx);
            versions.insert(0, preferred);
        }
    }

    versions.into_iter().map(|(_, bin)| bin).collect()
}

fn parse_nvm_version(dir_name: &str) -> (u64, u64, u64) {
    let core = dir_name.strip_prefix('v').unwrap_or(dir_name);
    let mut parts = core.split('.').map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn read_nvm_default_alias(home: &Path) -> Option<String> {
    let alias_path = home.join(".nvm").join("alias").join("default");
    let raw = std::fs::read_to_string(alias_path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::{
        extra_search_dirs_for_home, find_executable_in_dirs, missing_prerequisites,
        parse_version_token,
    };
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

    #[test]
    fn discovers_nvm_versions_sorted_newest_first_and_honors_explicit_default_alias() {
        let home = TempDir::new("prereq-nvm");
        for ver in ["v9.11.2", "v18.19.0", "v22.20.0"] {
            fs::create_dir_all(home.0.join(".nvm/versions/node").join(ver).join("bin"))
                .expect("create nvm bin");
        }
        let dsh_path = home.0.join(".nvm/versions/node/v22.20.0/bin/dsh");
        fs::write(&dsh_path, b"stub").expect("write dsh stub");

        let dirs = extra_search_dirs_for_home(&home.0, TargetOs::Linux);
        let v22 = home.0.join(".nvm/versions/node/v22.20.0/bin");
        let v18 = home.0.join(".nvm/versions/node/v18.19.0/bin");
        let v9 = home.0.join(".nvm/versions/node/v9.11.2/bin");

        let i22 = dirs.iter().position(|d| d == &v22).expect("v22 present");
        let i18 = dirs.iter().position(|d| d == &v18).expect("v18 present");
        let i9 = dirs.iter().position(|d| d == &v9).expect("v9 present");
        assert!(i22 < i18 && i18 < i9, "expected numeric descending order");
        assert_eq!(
            find_executable_in_dirs("dsh", &dirs, TargetOs::Linux),
            Some(dsh_path)
        );

        let alias_dir = home.0.join(".nvm/alias");
        fs::create_dir_all(&alias_dir).expect("create alias dir");
        fs::write(alias_dir.join("default"), "18.19.0\n").expect("write default alias");

        let with_alias = extra_search_dirs_for_home(&home.0, TargetOs::Linux);
        let a18 = with_alias
            .iter()
            .position(|d| d == &v18)
            .expect("v18 present");
        let a22 = with_alias
            .iter()
            .position(|d| d == &v22)
            .expect("v22 present");
        assert!(a18 < a22, "explicit default alias should come first");
    }

    #[test]
    fn includes_only_existing_version_manager_dirs() {
        let home = TempDir::new("prereq-vm-dirs");
        let volta = home.0.join(".volta/bin");
        let bun = home.0.join(".bun/bin");
        let mise = home.0.join(".local/share/mise/shims");
        fs::create_dir_all(&volta).expect("create volta");
        fs::create_dir_all(&bun).expect("create bun");

        let dirs = extra_search_dirs_for_home(&home.0, TargetOs::Linux);
        assert!(dirs.contains(&home.0.join(".cargo/bin")));
        assert!(dirs.contains(&home.0.join(".local/bin")));
        assert!(dirs.contains(&volta));
        assert!(dirs.contains(&bun));
        assert!(!dirs.contains(&mise));

        let win_npm = home.0.join("AppData/Roaming/npm");
        fs::create_dir_all(&win_npm).expect("create win npm");
        let win_dirs = extra_search_dirs_for_home(&home.0, TargetOs::Windows);
        assert!(win_dirs.contains(&win_npm));
        assert!(win_dirs.contains(&volta));
        assert!(win_dirs.contains(&bun));
        assert!(!win_dirs.contains(&home.0.join(".local/bin")));
    }
}

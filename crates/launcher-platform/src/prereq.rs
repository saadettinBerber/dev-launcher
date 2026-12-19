use std::path::{Path, PathBuf};

use crate::paths::TargetOs;

const WINDOWS_EXTENSIONS: &[&str] = &["exe", "cmd", "bat"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrerequisiteStatus {
    name: String,
    resolved_path: Option<PathBuf>,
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

pub fn check_prerequisites(names: &[&str]) -> Vec<PrerequisiteStatus> {
    let search_dirs = default_search_dirs();
    let os = TargetOs::current();

    names
        .iter()
        .map(|name| PrerequisiteStatus {
            name: (*name).to_owned(),
            resolved_path: find_executable_in_dirs(name, &search_dirs, os),
        })
        .collect()
}

fn default_search_dirs() -> Vec<PathBuf> {
    let mut result = Vec::new();

    if let Some(path_var) = std::env::var_os("PATH") {
        result.extend(std::env::split_paths(&path_var));
    }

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
    use super::find_executable_in_dirs;
    use crate::paths::TargetOs;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock should be after epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "dev-launcher-prereq-{label}-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("should create temp dir");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn finds_unix_executable_in_search_dirs() {
        let dir = TempDir::new("unix");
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
}

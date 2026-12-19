use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::paths::{LauncherPaths, TargetOs};
use crate::prereq::{default_search_dirs, env_path_dirs, find_executable_in_dirs};

/// Resolved install or update target for a companion CLI binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliInstallTarget {
    pub target_path: PathBuf,
    pub already_installed: bool,
    pub in_path: bool,
}

/// Search environment passed to [`resolve_cli_install_target_in`].
#[derive(Debug, Clone, Copy)]
pub struct CliSearchEnv<'a> {
    pub bin_dir: &'a Path,
    pub path_dirs: &'a [PathBuf],
    pub search_dirs: &'a [PathBuf],
    pub os: TargetOs,
}

/// Resolves where `binary_name` is already installed or should be installed by default.
pub fn resolve_cli_install_target(paths: &LauncherPaths, binary_name: &str) -> CliInstallTarget {
    let path_dirs = env_path_dirs();
    let search_dirs = default_search_dirs();
    let env = CliSearchEnv {
        bin_dir: paths.bin_dir(),
        path_dirs: &path_dirs,
        search_dirs: &search_dirs,
        os: TargetOs::current(),
    };
    resolve_cli_install_target_in(&env, binary_name)
}

/// Pure resolver for tests and cross-platform checks.
pub fn resolve_cli_install_target_in(
    env: &CliSearchEnv<'_>,
    binary_name: &str,
) -> CliInstallTarget {
    if let Some(existing) = find_executable_in_dirs(binary_name, env.search_dirs, env.os) {
        let in_path = dir_in_path(existing.parent(), env.path_dirs);
        return CliInstallTarget {
            target_path: existing,
            already_installed: true,
            in_path,
        };
    }

    let filename = platform_binary_filename(binary_name, env.os);
    CliInstallTarget {
        target_path: env.bin_dir.join(filename),
        already_installed: false,
        in_path: dir_in_path(Some(env.bin_dir), env.path_dirs),
    }
}

fn platform_binary_filename(binary_name: &str, os: TargetOs) -> String {
    if os == TargetOs::Windows && Path::new(binary_name).extension().is_none() {
        format!("{binary_name}.exe")
    } else {
        binary_name.to_owned()
    }
}

fn dir_in_path(dir: Option<&Path>, path_dirs: &[PathBuf]) -> bool {
    let Some(target) = dir else {
        return false;
    };
    path_dirs.iter().any(|entry| paths_equal(target, entry))
}

fn paths_equal(left: &Path, right: &Path) -> bool {
    if let (Ok(canon_left), Ok(canon_right)) = (fs::canonicalize(left), fs::canonicalize(right)) {
        return canon_left == canon_right;
    }
    normalize_lexical(left) == normalize_lexical(right)
}

/// Inspects a knowledge-bank entry to detect an externally managed directory.
///
/// For a symlink, relative targets are resolved against `link_path.parent()`.
/// Dangling symlinks and targets inside `managed_sources_dir` return `None`.
/// External symlink targets are returned canonicalized when possible (falling
/// back to the resolved path). A real directory returns `link_path` as given.
pub fn inspect_knowledge_link(link_path: &Path, managed_sources_dir: &Path) -> Option<PathBuf> {
    let metadata = fs::symlink_metadata(link_path).ok()?;

    if metadata.file_type().is_symlink() {
        let resolved = resolve_symlink_target(link_path)?;
        if !resolved.exists() || is_path_inside(&resolved, managed_sources_dir) {
            return None;
        }
        return Some(fs::canonicalize(&resolved).unwrap_or(resolved));
    }

    if metadata.is_dir() {
        return Some(link_path.to_path_buf());
    }

    None
}

/// Returns whether `candidate` resides inside (or equals) `root`.
///
/// Canonicalizes both paths when possible so platform aliases such as macOS
/// `/var` and `/private/var` compare consistently, falling back to lexical
/// prefix comparison otherwise.
pub fn is_path_inside(candidate: &Path, root: &Path) -> bool {
    if let (Ok(canon_candidate), Ok(canon_root)) =
        (fs::canonicalize(candidate), fs::canonicalize(root))
    {
        return canon_candidate.starts_with(&canon_root);
    }
    normalize_lexical(candidate).starts_with(normalize_lexical(root))
}

/// Searches standard system and user binary directories for `binary_name`.
pub fn find_binary_on_system(binary_name: &str) -> Option<PathBuf> {
    if binary_name.trim().is_empty() {
        return None;
    }
    find_executable_in_dirs(binary_name, &default_search_dirs(), TargetOs::current())
}

/// Looks for the first matching directory one level below each directory in `scan_dirs`.
///
/// Empty candidate names and names containing path separators or traversal
/// components are skipped.
pub fn find_repo_in_scan_dirs(scan_dirs: &[PathBuf], candidate_names: &[&str]) -> Option<PathBuf> {
    for scan_dir in scan_dirs {
        for candidate_name in candidate_names {
            if !is_single_directory_name(candidate_name) {
                continue;
            }
            let candidate_path = scan_dir.join(candidate_name);
            if candidate_path.is_dir() {
                return Some(candidate_path);
            }
        }
    }
    None
}

/// Resolves a symlink's target, anchoring relative targets to `link_path.parent()`.
pub fn resolve_symlink_target(link_path: &Path) -> Option<PathBuf> {
    let raw_target = fs::read_link(link_path).ok()?;
    if raw_target.is_relative() {
        Some(link_path.parent()?.join(raw_target))
    } else {
        Some(raw_target)
    }
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                ) {
                    normalized.push(component);
                } else {
                    normalized.pop();
                }
            }
            other => normalized.push(other),
        }
    }
    normalized
}

fn is_single_directory_name(name: &str) -> bool {
    if name.trim().is_empty() || name.contains('/') || name.contains('\\') {
        return false;
    }
    let mut components = Path::new(name).components();
    matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(_)), None)
    )
}

#[cfg(test)]
mod tests {
    use super::{
        find_binary_on_system, find_repo_in_scan_dirs, inspect_knowledge_link, is_path_inside,
    };
    use crate::paths::TargetOs;
    use crate::test_support::TempDir;
    use std::fs;
    use std::path::{Path, PathBuf};

    #[cfg(unix)]
    fn symlink_dir(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).expect("create symlink");
    }

    #[cfg(windows)]
    fn symlink_dir(target: &Path, link: &Path) {
        std::os::windows::fs::symlink_dir(target, link).expect("create symlink");
    }

    #[test]
    fn symlink_pointing_outside_managed_sources_returns_external_target() {
        let root = TempDir::new("kb-external");
        let managed = root.0.join("managed-sources");
        let external = root.0.join("dev").join("coding-principles");
        let link = root.0.join("kb").join("principles");
        fs::create_dir_all(&managed).expect("create managed");
        fs::create_dir_all(&external).expect("create external");
        fs::create_dir_all(link.parent().expect("parent")).expect("create link parent");
        symlink_dir(&external, &link);

        let expected = fs::canonicalize(&external).expect("canonical external");
        assert_eq!(inspect_knowledge_link(&link, &managed), Some(expected));
    }

    #[test]
    fn symlink_pointing_inside_managed_sources_returns_none() {
        let root = TempDir::new("kb-managed");
        let managed = root.0.join("managed-sources");
        let inside = managed.join("coding-principles").join("principles");
        let link = root.0.join("kb").join("principles");
        fs::create_dir_all(&inside).expect("create inside");
        fs::create_dir_all(link.parent().expect("parent")).expect("create link parent");
        let canonical_managed = fs::canonicalize(&managed).expect("canonical managed");
        symlink_dir(&inside, &link);

        assert_eq!(inspect_knowledge_link(&link, &canonical_managed), None);
        assert_eq!(inspect_knowledge_link(&link, &managed), None);
    }

    #[test]
    fn relative_symlink_resolves_against_link_parent() {
        let root = TempDir::new("kb-relative");
        let managed = root.0.join("managed");
        let inside = managed.join("inside-repo");
        let external = root.0.join("external-repo");
        let kb_dir = root.0.join("kb");
        fs::create_dir_all(&inside).expect("create inside");
        fs::create_dir_all(&external).expect("create external");
        fs::create_dir_all(&kb_dir).expect("create kb_dir");

        let external_link = kb_dir.join("ext");
        symlink_dir(Path::new("../external-repo"), &external_link);
        let expected = fs::canonicalize(&external).expect("canonical external");
        assert_eq!(
            inspect_knowledge_link(&external_link, &managed),
            Some(expected)
        );

        let managed_link = kb_dir.join("int");
        symlink_dir(Path::new("../managed/inside-repo"), &managed_link);
        assert_eq!(inspect_knowledge_link(&managed_link, &managed), None);
    }

    #[test]
    fn dangling_symlink_returns_none() {
        let root = TempDir::new("kb-dangling");
        let managed = root.0.join("managed");
        let missing = root.0.join("deleted-repo");
        let link = root.0.join("principles");
        fs::create_dir_all(&managed).expect("create managed");
        symlink_dir(&missing, &link);

        assert_eq!(inspect_knowledge_link(&link, &managed), None);
    }

    #[test]
    fn real_directory_returns_link_path_as_given() {
        let root = TempDir::new("kb-real-dir");
        let managed = root.0.join("managed");
        let real_dir = root.0.join("principles");
        fs::create_dir_all(&managed).expect("create managed");
        fs::create_dir_all(&real_dir).expect("create real_dir");

        assert_eq!(inspect_knowledge_link(&real_dir, &managed), Some(real_dir));
    }

    #[test]
    fn regular_file_and_missing_path_return_none() {
        let root = TempDir::new("kb-non-dir");
        let managed = root.0.join("managed");
        let file = root.0.join("notes.md");
        let missing = root.0.join("missing");
        fs::create_dir_all(&managed).expect("create managed");
        fs::write(&file, b"content").expect("write file");

        assert_eq!(inspect_knowledge_link(&file, &managed), None);
        assert_eq!(inspect_knowledge_link(&missing, &managed), None);
    }

    #[test]
    fn is_path_inside_matches_nested_paths_and_rejects_siblings() {
        let root = TempDir::new("path-inside");
        let managed = root.0.join("sources");
        let nested = managed.join("tool-a");
        let sibling = root.0.join("sources-other");
        fs::create_dir_all(&nested).expect("create nested");
        fs::create_dir_all(&sibling).expect("create sibling");

        assert!(is_path_inside(&nested, &managed));
        assert!(is_path_inside(&managed, &managed));
        assert!(!is_path_inside(&sibling, &managed));
        assert!(!is_path_inside(
            &PathBuf::from("/nonexistent/child"),
            &PathBuf::from("/nonexistent/other")
        ));
        assert!(!is_path_inside(
            &PathBuf::from("/nonexistent/sources/sub/../../outside"),
            &PathBuf::from("/nonexistent/sources")
        ));
        assert!(is_path_inside(
            &PathBuf::from("/nonexistent/sources/sub/../tool-a"),
            &PathBuf::from("/nonexistent/sources")
        ));
    }

    #[test]
    fn find_binary_on_system_ignores_empty_names() {
        assert_eq!(find_binary_on_system(""), None);
        assert_eq!(find_binary_on_system("   "), None);
        assert_eq!(
            find_binary_on_system("definitely-nonexistent-dev-launcher-binary-xyz"),
            None
        );
    }

    #[test]
    fn find_repo_in_scan_dirs_matches_first_valid_directory() {
        let root = TempDir::new("scan-dirs");
        let dir_a = root.0.join("dir-a");
        let dir_b = root.0.join("dir-b");
        let nested_first = dir_a.join("my-repo");
        let nested_second = dir_b.join("my-repo");
        let plain_file = dir_a.join("tool-file");
        let escaped = root.0.join("escaped");
        fs::create_dir_all(&nested_first).expect("create nested_first");
        fs::create_dir_all(&nested_second).expect("create nested_second");
        fs::create_dir_all(&escaped).expect("create escaped");
        fs::write(&plain_file, b"not a dir").expect("create plain_file");

        let scan_dirs = vec![dir_a.clone(), dir_b];

        assert_eq!(
            find_repo_in_scan_dirs(
                &scan_dirs,
                &["", "  ", "../escaped", "tool-file", "my-repo"]
            ),
            Some(nested_first)
        );
        assert_eq!(
            find_repo_in_scan_dirs(&scan_dirs, &["a/b", "a\\b", ".", "..", "tool-file"]),
            None
        );
        assert_eq!(find_repo_in_scan_dirs(&scan_dirs, &["unknown"]), None);
    }

    #[test]
    fn resolve_cli_install_target_defaults_to_bin_dir_when_missing() {
        let root = TempDir::new("cli-target-missing");
        let bin_dir = root.0.join("cargo-bin");
        let other_dir = root.0.join("other-bin");
        fs::create_dir_all(&bin_dir).expect("create bin_dir");
        fs::create_dir_all(&other_dir).expect("create other_dir");

        let in_path_env = super::CliSearchEnv {
            bin_dir: &bin_dir,
            path_dirs: std::slice::from_ref(&bin_dir),
            search_dirs: std::slice::from_ref(&bin_dir),
            os: TargetOs::MacOs,
        };
        let in_path = super::resolve_cli_install_target_in(&in_path_env, "dev-launcher-cli");
        assert_eq!(in_path.target_path, bin_dir.join("dev-launcher-cli"));
        assert!(!in_path.already_installed);
        assert!(in_path.in_path);

        let not_in_path_env = super::CliSearchEnv {
            bin_dir: &bin_dir,
            path_dirs: std::slice::from_ref(&other_dir),
            search_dirs: std::slice::from_ref(&bin_dir),
            os: TargetOs::Linux,
        };
        let not_in_path =
            super::resolve_cli_install_target_in(&not_in_path_env, "dev-launcher-cli");
        assert_eq!(not_in_path.target_path, bin_dir.join("dev-launcher-cli"));
        assert!(!not_in_path.already_installed);
        assert!(!not_in_path.in_path);
    }

    #[test]
    fn resolve_cli_install_target_preserves_existing_installation_path() {
        let root = TempDir::new("cli-target-existing");
        let bin_dir = root.0.join("cargo-bin");
        let local_bin = root.0.join("local-bin");
        fs::create_dir_all(&bin_dir).expect("create bin_dir");
        fs::create_dir_all(&local_bin).expect("create local_bin");

        let local_cli = local_bin.join("dev-launcher-cli");
        fs::write(&local_cli, b"stub").expect("write local_cli");
        let ext_search = [local_bin.clone(), bin_dir.clone()];
        let ext_env = super::CliSearchEnv {
            bin_dir: &bin_dir,
            path_dirs: std::slice::from_ref(&local_bin),
            search_dirs: &ext_search,
            os: TargetOs::MacOs,
        };
        let found_external = super::resolve_cli_install_target_in(&ext_env, "dev-launcher-cli");
        assert_eq!(found_external.target_path, local_cli);
        assert!(found_external.already_installed);
        assert!(found_external.in_path);

        let bin_cli = bin_dir.join("dev-launcher-cli");
        fs::write(&bin_cli, b"stub").expect("write bin_cli");
        let bin_search = [bin_dir.clone(), local_bin];
        let bin_env = super::CliSearchEnv {
            bin_dir: &bin_dir,
            path_dirs: std::slice::from_ref(&bin_dir),
            search_dirs: &bin_search,
            os: TargetOs::Linux,
        };
        let found_bin = super::resolve_cli_install_target_in(&bin_env, "dev-launcher-cli");
        assert_eq!(found_bin.target_path, bin_cli);
        assert!(found_bin.already_installed);
        assert!(found_bin.in_path);
    }

    #[test]
    fn resolve_cli_install_target_appends_exe_on_windows_when_missing() {
        let root = TempDir::new("cli-target-win");
        let bin_dir = root.0.join("cargo-bin");
        let env = super::CliSearchEnv {
            bin_dir: &bin_dir,
            path_dirs: &[],
            search_dirs: std::slice::from_ref(&bin_dir),
            os: TargetOs::Windows,
        };
        let resolved = super::resolve_cli_install_target_in(&env, "dev-launcher-cli");
        assert_eq!(resolved.target_path, bin_dir.join("dev-launcher-cli.exe"));
        assert!(!resolved.already_installed);
        assert!(!resolved.in_path);
    }
}

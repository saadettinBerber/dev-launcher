use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::paths::TargetOs;
use crate::prereq::{default_search_dirs, find_executable_in_dirs};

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
}

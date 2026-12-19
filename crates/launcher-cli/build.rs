use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=DEV_LAUNCHER_BUILD_SHA");
    let pkg_version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_owned());
    let resolved_sha = resolve_build_sha();

    if let Some(sha) = resolved_sha {
        println!("cargo:rustc-env=DEV_LAUNCHER_BUILD_SHA={sha}");
        println!("cargo:rustc-env=DEV_LAUNCHER_CLI_VERSION={pkg_version} ({sha})");
    } else {
        println!("cargo:rustc-env=DEV_LAUNCHER_CLI_VERSION={pkg_version}");
    }
}

fn resolve_build_sha() -> Option<String> {
    if let Ok(env_sha) = env::var("DEV_LAUNCHER_BUILD_SHA")
        && let Some(valid) = normalize_sha(&env_sha)
    {
        return Some(valid);
    }
    read_git_head_sha()
}

fn read_git_head_sha() -> Option<String> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").ok()?);
    let (git_dir, common_dir) = find_git_dirs(&manifest_dir)?;
    let head_path = git_dir.join("HEAD");
    println!("cargo:rerun-if-changed={}", head_path.display());

    let head = fs::read_to_string(&head_path).ok()?;
    let trimmed = head.trim();
    if let Some(ref_name) = trimmed.strip_prefix("ref: ") {
        return read_ref_sha(&git_dir, &common_dir, ref_name.trim());
    }
    normalize_sha(trimmed)
}

fn find_git_dirs(start: &Path) -> Option<(PathBuf, PathBuf)> {
    for ancestor in start.ancestors() {
        let dot_git = ancestor.join(".git");
        if dot_git.is_dir() {
            return Some((dot_git.clone(), dot_git));
        }
        if dot_git.is_file() {
            return parse_worktree_git_dirs(ancestor, &dot_git);
        }
    }
    None
}

fn parse_worktree_git_dirs(repo_root: &Path, dot_git_file: &Path) -> Option<(PathBuf, PathBuf)> {
    let text = fs::read_to_string(dot_git_file).ok()?;
    let raw = text.trim().strip_prefix("gitdir: ")?;
    let git_dir = resolve_relative(repo_root, raw.trim());
    let common_file = git_dir.join("commondir");
    let common_dir = fs::read_to_string(&common_file)
        .ok()
        .map(|rel| resolve_relative(&git_dir, rel.trim()))
        .unwrap_or_else(|| git_dir.clone());
    Some((git_dir, common_dir))
}

fn resolve_relative(base: &Path, raw: &str) -> PathBuf {
    let path = Path::new(raw);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    }
}

fn read_ref_sha(git_dir: &Path, common_dir: &Path, ref_name: &str) -> Option<String> {
    for base in [git_dir, common_dir] {
        let ref_file = base.join(ref_name);
        if ref_file.is_file() {
            println!("cargo:rerun-if-changed={}", ref_file.display());
            return normalize_sha(&fs::read_to_string(ref_file).ok()?);
        }
    }
    read_packed_ref(common_dir, ref_name)
}

fn read_packed_ref(common_dir: &Path, ref_name: &str) -> Option<String> {
    let packed = common_dir.join("packed-refs");
    if !packed.is_file() {
        return None;
    }
    println!("cargo:rerun-if-changed={}", packed.display());
    let text = fs::read_to_string(packed).ok()?;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('^') {
            continue;
        }
        let Some((sha, name)) = trimmed.split_once(' ') else {
            continue;
        };
        if name.trim() == ref_name {
            return normalize_sha(sha);
        }
    }
    None
}

fn normalize_sha(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let valid_len = (7..=40).contains(&trimmed.len());
    let all_hex = trimmed.bytes().all(|byte| byte.is_ascii_hexdigit());
    (valid_len && all_hex).then(|| trimmed.to_ascii_lowercase())
}

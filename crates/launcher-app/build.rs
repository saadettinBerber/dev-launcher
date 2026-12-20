use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=DEV_LAUNCHER_BUILD_SHA");
    if let Ok(env_sha) = env::var("DEV_LAUNCHER_BUILD_SHA")
        && let Some(valid) = normalize_sha(&env_sha)
    {
        println!("cargo:rustc-env=DEV_LAUNCHER_BUILD_SHA={valid}");
    } else if let Some(sha) = read_git_head_sha() {
        println!("cargo:rustc-env=DEV_LAUNCHER_BUILD_SHA={sha}");
    }

    embed_windows_icon_resource();
}

fn embed_windows_icon_resource() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let manifest_dir = match env::var("CARGO_MANIFEST_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => return,
    };
    let icon_path = manifest_dir.join("assets").join("app-icon.ico");
    println!("cargo:rerun-if-changed={}", icon_path.display());
    if !icon_path.is_file() {
        println!(
            "cargo:warning=Windows icon not found at {}; skipping resource embed",
            icon_path.display()
        );
        return;
    }

    let out_dir = match env::var("OUT_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => return,
    };
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".to_owned());
    let (major, minor, patch) = parse_version_tuple(&version);
    let escaped_icon = icon_path.to_string_lossy().replace('\\', "\\\\");
    let rc_content = format!(
        r#"1 ICON "{escaped_icon}"
1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "ProductName", "Dev Launcher\0"
      VALUE "FileDescription", "Desktop launcher for managing developer tools and repositories\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "ProductVersion", "{version}\0"
      VALUE "OriginalFilename", "launcher-app.exe\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );

    let rc_path = out_dir.join("dev-launcher.rc");
    if let Err(err) = fs::write(&rc_path, rc_content) {
        println!("cargo:warning=Failed to write Windows resource script: {err}");
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let res_path = out_dir.join("dev-launcher.res");
    if target_env == "msvc" {
        if let Some(rc_exe) = find_msvc_rc_exe() {
            let status = Command::new(&rc_exe)
                .args([
                    "/nologo",
                    "/fo",
                    &res_path.to_string_lossy(),
                    &rc_path.to_string_lossy(),
                ])
                .status();
            match status {
                Ok(exit) if exit.success() => {
                    println!("cargo:rustc-link-arg-bins={}", res_path.display());
                }
                Ok(exit) => {
                    println!(
                        "cargo:warning=rc.exe failed with status {exit}; Windows icon was not embedded"
                    );
                }
                Err(err) => {
                    println!(
                        "cargo:warning=Failed to execute {}: {err}",
                        rc_exe.display()
                    );
                }
            }
        } else {
            println!(
                "cargo:warning=Could not locate Windows SDK rc.exe; launcher-app.exe icon was not embedded"
            );
        }
    } else if let Some(windres) = find_in_path("windres") {
        let obj_path = out_dir.join("dev-launcher-res.o");
        let status = Command::new(&windres)
            .args([
                "-i",
                &rc_path.to_string_lossy(),
                "-O",
                "coff",
                "-o",
                &obj_path.to_string_lossy(),
            ])
            .status();
        if let Ok(exit) = status
            && exit.success()
        {
            println!("cargo:rustc-link-arg-bins={}", obj_path.display());
        } else {
            println!("cargo:warning=windres failed; Windows icon was not embedded");
        }
    }
}

fn parse_version_tuple(version: &str) -> (u32, u32, u32) {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut parts = core.split('.').map(|part| part.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn find_msvc_rc_exe() -> Option<PathBuf> {
    if let Ok(explicit) = env::var("RC") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(found) = find_in_path("rc.exe").or_else(|| find_in_path("rc")) {
        return Some(found);
    }

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let arch_dir = match target_arch.as_str() {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };

    for root_var in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Ok(program_files) = env::var(root_var) else {
            continue;
        };
        let kits_bin = Path::new(&program_files)
            .join("Windows Kits")
            .join("10")
            .join("bin");
        let Ok(entries) = fs::read_dir(&kits_bin) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for dir in versions {
            let candidate = dir.join(arch_dir).join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_in_path(program: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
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

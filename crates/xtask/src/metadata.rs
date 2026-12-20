use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "Dev Launcher";
pub const APP_SLUG: &str = "dev-launcher";
pub const APP_DESCRIPTION: &str = "Desktop launcher for managing developer tools and repositories";
pub const APP_MAINTAINER: &str = "Saadettin Berber <saadettinberber@users.noreply.github.com>";
pub const APP_PUBLISHER: &str = "Saadettin Berber";
pub const APP_HOMEPAGE: &str = "https://github.com/saadettinBerber/dev-launcher";
pub const BUNDLE_NAME: &str = "Dev Launcher.app";
#[cfg(any(target_os = "macos", test))]
pub const BUNDLE_ID: &str = "com.saadettinberber.dev-launcher";
pub const APP_BINARY: &str = "launcher-app";
pub const CLI_BINARY: &str = "dev-launcher-cli";
pub const ICON_PNG_128_REL_PATH: &str = "crates/launcher-app/assets/app-icon-128.png";
pub const ICON_PNG_256_REL_PATH: &str = "crates/launcher-app/assets/app-icon-256.png";
pub const ICON_PNG_512_REL_PATH: &str = "crates/launcher-app/assets/app-icon.png";
pub const ICON_ICO_REL_PATH: &str = "crates/launcher-app/assets/app-icon.ico";
#[cfg(any(target_os = "macos", test))]
pub const MIN_MACOS_VERSION: &str = "12.0";

pub fn repo_root() -> Result<PathBuf, String> {
    if let Some(candidate) = manifest_repo_root()
        && is_workspace_root(&candidate)
    {
        return Ok(candidate);
    }

    let current =
        env::current_dir().map_err(|err| format!("Failed to read current directory: {err}"))?;
    for ancestor in current.ancestors() {
        if is_workspace_root(ancestor) {
            return Ok(ancestor.to_path_buf());
        }
    }

    Err("Could not locate workspace root containing Cargo.toml".to_owned())
}

fn manifest_repo_root() -> Option<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

fn is_workspace_root(dir: &Path) -> bool {
    let manifest = dir.join("Cargo.toml");
    let Ok(contents) = fs::read_to_string(manifest) else {
        return false;
    };
    contents.lines().any(|line| line.trim() == "[workspace]")
}

pub fn read_workspace_version(repo_root: &Path) -> Result<String, String> {
    let manifest_path = repo_root.join("Cargo.toml");
    let manifest = fs::read_to_string(&manifest_path)
        .map_err(|err| format!("Failed to read {}: {err}", manifest_path.display()))?;
    parse_workspace_version(&manifest)
}

fn parse_workspace_version(manifest: &str) -> Result<String, String> {
    let mut in_workspace_package = false;
    for raw_line in manifest.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            in_workspace_package = line == "[workspace.package]";
            continue;
        }
        if !in_workspace_package {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "version" {
            continue;
        }
        return parse_quoted_value(value)
            .filter(|version| !version.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| "Invalid version literal in [workspace.package]".to_owned());
    }
    Err("Missing [workspace.package] version in Cargo.toml".to_owned())
}

fn parse_quoted_value(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .or_else(|| {
            trimmed
                .strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
        })
        .map(str::trim)
}

pub fn verify_release_tag(repo_root: &Path, tag: &str) -> Result<(), String> {
    let version = read_workspace_version(repo_root)?;
    let expected = format!("v{version}");
    if tag != expected {
        return Err(format!(
            "Tag '{tag}' does not match workspace version '{expected}'"
        ));
    }
    Ok(())
}

pub fn host_target_triple() -> Result<&'static str, String> {
    target_triple_for(env::consts::OS, env::consts::ARCH)
}

fn target_triple_for(os: &str, arch: &str) -> Result<&'static str, String> {
    match (os, arch) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        _ => Err(format!("Unsupported host platform: {os}/{arch}")),
    }
}

pub fn is_windows_target(target: &str) -> bool {
    target.contains("windows")
}

pub fn is_macos_target(target: &str) -> bool {
    target.contains("apple-darwin")
}

pub fn is_linux_target(target: &str) -> bool {
    target.contains("linux")
}

pub fn binary_filename(base: &str, target: &str) -> String {
    if is_windows_target(target) {
        format!("{base}.exe")
    } else {
        base.to_owned()
    }
}

pub fn deb_arch_for_target(target: &str) -> Result<&'static str, String> {
    if target.starts_with("x86_64-") {
        Ok("amd64")
    } else if target.starts_with("aarch64-") {
        Ok("arm64")
    } else {
        Err(format!(
            "Unsupported target architecture for .deb package: {target}"
        ))
    }
}

pub fn appimage_arch_for_target(target: &str) -> Result<&'static str, String> {
    if target.starts_with("x86_64-") {
        Ok("x86_64")
    } else if target.starts_with("aarch64-") {
        Ok("aarch64")
    } else {
        Err(format!(
            "Unsupported target architecture for .AppImage package: {target}"
        ))
    }
}

pub fn windows_arch_for_target(target: &str) -> Result<&'static str, String> {
    if target.starts_with("x86_64-") {
        Ok("x86_64")
    } else if target.starts_with("aarch64-") {
        Ok("arm64")
    } else {
        Err(format!(
            "Unsupported target architecture for Windows installer: {target}"
        ))
    }
}

pub fn find_program_in_path(program: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn release_dir_for(repo_root: &Path, target: Option<&str>) -> PathBuf {
    match target {
        Some(triple) => repo_root.join("target").join(triple).join("release"),
        None => repo_root.join("target").join("release"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write_manifest(dir: &Path, content: &str) {
        fs::write(dir.join("Cargo.toml"), content).expect("write Cargo.toml");
    }

    #[test]
    fn reads_workspace_version_only_from_workspace_package_section() {
        let dir = TempDir::new().expect("tempdir");
        write_manifest(
            dir.path(),
            r#"
[workspace]
members = ["crates/xtask"]

[package]
name = "other"
version = "9.9.9"

[workspace.package]
version = "0.2.3" # release version
edition = "2024"
"#,
        );

        let version = read_workspace_version(dir.path()).expect("read version");

        assert_eq!(version, "0.2.3");
    }

    #[test]
    fn reads_single_quoted_workspace_version() {
        let dir = TempDir::new().expect("tempdir");
        write_manifest(dir.path(), "[workspace.package]\nversion = '1.4.0'\n");

        let version = read_workspace_version(dir.path()).expect("read version");

        assert_eq!(version, "1.4.0");
    }

    #[test]
    fn rejects_missing_or_blank_workspace_version() {
        let dir = TempDir::new().expect("tempdir");
        write_manifest(dir.path(), "[workspace.package]\nedition = \"2024\"\n");
        assert!(read_workspace_version(dir.path()).is_err());

        write_manifest(dir.path(), "[workspace.package]\nversion = \"   \"\n");
        assert!(read_workspace_version(dir.path()).is_err());
    }

    #[test]
    fn verifies_matching_release_tag_and_rejects_mismatch() {
        let dir = TempDir::new().expect("tempdir");
        write_manifest(dir.path(), "[workspace.package]\nversion = \"0.1.0\"\n");

        assert!(verify_release_tag(dir.path(), "v0.1.0").is_ok());

        let err = verify_release_tag(dir.path(), "v0.2.0").expect_err("mismatch");
        assert!(err.contains("v0.2.0"));
        assert!(err.contains("v0.1.0"));
        assert!(verify_release_tag(dir.path(), "0.1.0").is_err());
    }

    #[test]
    fn classifies_supported_targets_and_binary_names() {
        assert!(is_macos_target("aarch64-apple-darwin"));
        assert!(is_macos_target("x86_64-apple-darwin"));
        assert!(!is_macos_target("x86_64-unknown-linux-gnu"));

        assert!(is_linux_target("x86_64-unknown-linux-gnu"));
        assert!(is_linux_target("aarch64-unknown-linux-gnu"));
        assert!(!is_linux_target("x86_64-pc-windows-msvc"));

        assert!(is_windows_target("x86_64-pc-windows-msvc"));
        assert!(!is_windows_target("aarch64-apple-darwin"));

        assert_eq!(
            binary_filename(APP_BINARY, "x86_64-pc-windows-msvc"),
            "launcher-app.exe"
        );
        assert_eq!(
            binary_filename(CLI_BINARY, "x86_64-unknown-linux-gnu"),
            "dev-launcher-cli"
        );
    }

    #[test]
    fn maps_supported_host_platforms_and_rejects_unknown_ones() {
        assert_eq!(
            target_triple_for("macos", "aarch64"),
            Ok("aarch64-apple-darwin")
        );
        assert_eq!(
            target_triple_for("macos", "x86_64"),
            Ok("x86_64-apple-darwin")
        );
        assert_eq!(
            target_triple_for("linux", "x86_64"),
            Ok("x86_64-unknown-linux-gnu")
        );
        assert_eq!(
            target_triple_for("linux", "aarch64"),
            Ok("aarch64-unknown-linux-gnu")
        );
        assert_eq!(
            target_triple_for("windows", "x86_64"),
            Ok("x86_64-pc-windows-msvc")
        );
        assert!(target_triple_for("freebsd", "x86_64").is_err());
    }

    #[test]
    fn maps_target_architectures_for_native_installers() {
        assert_eq!(deb_arch_for_target("x86_64-unknown-linux-gnu"), Ok("amd64"));
        assert_eq!(
            deb_arch_for_target("aarch64-unknown-linux-gnu"),
            Ok("arm64")
        );
        assert!(deb_arch_for_target("riscv64gc-unknown-linux-gnu").is_err());

        assert_eq!(
            appimage_arch_for_target("x86_64-unknown-linux-gnu"),
            Ok("x86_64")
        );
        assert_eq!(
            appimage_arch_for_target("aarch64-unknown-linux-gnu"),
            Ok("aarch64")
        );
        assert!(appimage_arch_for_target("riscv64gc-unknown-linux-gnu").is_err());

        assert_eq!(
            windows_arch_for_target("x86_64-pc-windows-msvc"),
            Ok("x86_64")
        );
        assert_eq!(
            windows_arch_for_target("aarch64-pc-windows-msvc"),
            Ok("arm64")
        );
        assert!(windows_arch_for_target("i686-pc-windows-msvc").is_err());
    }

    #[test]
    fn resolves_release_directory_for_explicit_or_implicit_target() {
        let root = Path::new("/repo");
        assert_eq!(
            release_dir_for(root, None),
            PathBuf::from("/repo/target/release")
        );
        assert_eq!(
            release_dir_for(root, Some("aarch64-apple-darwin")),
            PathBuf::from("/repo/target/aarch64-apple-darwin/release")
        );
    }
}

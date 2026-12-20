use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::TempDirGuard;
use crate::archive::{ArchiveEntry, write_tar_gz_bytes};
use crate::metadata::{
    APP_BINARY, APP_DESCRIPTION, APP_HOMEPAGE, APP_MAINTAINER, APP_NAME, APP_SLUG,
    ICON_PNG_128_REL_PATH, ICON_PNG_256_REL_PATH, ICON_PNG_512_REL_PATH, appimage_arch_for_target,
    deb_arch_for_target, find_program_in_path,
};

pub struct LinuxPackageInput<'a> {
    pub binary_path: &'a Path,
    pub repo_root: &'a Path,
    pub target: &'a str,
    pub version: &'a str,
}

pub fn deb_filename(version: &str, target: &str) -> Result<String, String> {
    let arch = deb_arch_for_target(target)?;
    Ok(format!("{APP_SLUG}_{version}_{arch}.deb"))
}

pub fn appimage_filename(version: &str, target: &str) -> Result<String, String> {
    let arch = appimage_arch_for_target(target)?;
    Ok(format!("Dev-Launcher-{version}-{arch}.AppImage"))
}

pub fn render_deb_control(version: &str, deb_arch: &str, installed_size_kb: u64) -> String {
    format!(
        "Package: {APP_SLUG}\n\
         Version: {version}\n\
         Section: devel\n\
         Priority: optional\n\
         Architecture: {deb_arch}\n\
         Installed-Size: {installed_size_kb}\n\
         Maintainer: {APP_MAINTAINER}\n\
         Homepage: {APP_HOMEPAGE}\n\
         Depends: libc6, libfontconfig1, libxkbcommon0, libxkbcommon-x11-0, libxcb1, libx11-xcb1, libwayland-client0, libvulkan1, libzstd1, libssl3t64 | libssl3\n\
         Recommends: git\n\
         Description: {APP_DESCRIPTION}\n \
         Cross-platform desktop launcher built with Rust and GPUI to discover,\n \
         install, update, and manage Git-based developer tools and repositories.\n"
    )
}

pub fn render_deb_desktop_refresh_script() -> &'static str {
    "#!/bin/sh\n\
set -eu\n\
if command -v update-desktop-database >/dev/null 2>&1; then\n\
  update-desktop-database -q /usr/share/applications || true\n\
fi\n\
if command -v gtk-update-icon-cache >/dev/null 2>&1; then\n\
  gtk-update-icon-cache -q -f -t /usr/share/icons/hicolor || true\n\
fi\n"
}

pub fn render_app_run() -> &'static str {
    "#!/bin/sh\n\
set -eu\n\
HERE=\"$(CDPATH= cd -- \"$(dirname -- \"$0\")\" && pwd)\"\n\
exec \"$HERE/usr/bin/launcher-app\" \"$@\"\n"
}

pub fn render_desktop_entry(version: &str, exec_command: &str) -> String {
    let app_name = escape_desktop_value(APP_NAME);
    let version = escape_desktop_value(version);
    let exec = escape_desktop_value(exec_command);
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name={app_name}\n\
         Comment=Desktop launcher for managing developer tools and repositories\n\
         Exec={exec}\n\
         Icon=dev-launcher\n\
         Terminal=false\n\
         Categories=Development;\n\
         Keywords=dev;launcher;tools;cli;git;\n\
         StartupNotify=true\n\
         StartupWMClass={APP_BINARY}\n\
         X-AppImage-Version={version}\n"
    )
}

pub fn render_install_script(version: &str) -> String {
    format!(
        r#"#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${{BASH_SOURCE[0]}}")" && pwd)"
BIN_DIR="${{XDG_BIN_HOME:-$HOME/.local/bin}}"
DATA_DIR="${{XDG_DATA_HOME:-$HOME/.local/share}}"
APP_DIR="$DATA_DIR/applications"
ICON_ROOT="$DATA_DIR/icons/hicolor"
TARGET_BIN="$BIN_DIR/{APP_BINARY}"

mkdir -p "$BIN_DIR" "$APP_DIR"
install -m 0755 "$SCRIPT_DIR/{APP_BINARY}" "$TARGET_BIN"

for size in 128x128 256x256 512x512; do
  src="$SCRIPT_DIR/icons/$size/dev-launcher.png"
  if [ -f "$src" ]; then
    install -d "$ICON_ROOT/$size/apps"
    install -m 0644 "$src" "$ICON_ROOT/$size/apps/dev-launcher.png"
  fi
done

cat > "$APP_DIR/dev-launcher.desktop" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name={APP_NAME}
Comment=Desktop launcher for managing developer tools and repositories
Exec=$TARGET_BIN
Icon=dev-launcher
Terminal=false
Categories=Development;
Keywords=dev;launcher;tools;cli;git;
StartupNotify=true
StartupWMClass={APP_BINARY}
X-AppImage-Version={version}
EOF
chmod 0755 "$APP_DIR/dev-launcher.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$ICON_ROOT" >/dev/null 2>&1 || true
fi

echo "Installed {APP_NAME} v{version} to $TARGET_BIN"
echo "Desktop entry: $APP_DIR/dev-launcher.desktop"
"#
    )
}

pub fn render_uninstall_script() -> String {
    format!(
        r#"#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="${{XDG_BIN_HOME:-$HOME/.local/bin}}"
DATA_DIR="${{XDG_DATA_HOME:-$HOME/.local/share}}"
APP_DIR="$DATA_DIR/applications"
ICON_ROOT="$DATA_DIR/icons/hicolor"

rm -f "$BIN_DIR/{APP_BINARY}" "$APP_DIR/dev-launcher.desktop"
for size in 128x128 256x256 512x512; do
  rm -f "$ICON_ROOT/$size/apps/dev-launcher.png"
done

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$ICON_ROOT" >/dev/null 2>&1 || true
fi

echo "Removed {APP_NAME}"
"#
    )
}

fn escape_desktop_value(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            other => escaped.push(other),
        }
    }
    escaped
}

pub fn package_linux_desktop_bundle(
    binary_path: &Path,
    repo_root: &Path,
    version: &str,
    dest_archive: &Path,
) -> Result<(), String> {
    let binary_bytes = read_required_file(binary_path)?;
    let icon_128 = read_required_file(&repo_root.join(ICON_PNG_128_REL_PATH))?;
    let icon_256 = read_required_file(&repo_root.join(ICON_PNG_256_REL_PATH))?;
    let icon_512 = read_required_file(&repo_root.join(ICON_PNG_512_REL_PATH))?;
    let desktop_entry = render_desktop_entry(version, APP_BINARY);
    let install_script = render_install_script(version);
    let uninstall_script = render_uninstall_script();

    let entries = [
        ArchiveEntry {
            name: APP_BINARY,
            bytes: &binary_bytes,
            mode: 0o755,
        },
        ArchiveEntry {
            name: "dev-launcher.desktop",
            bytes: desktop_entry.as_bytes(),
            mode: 0o644,
        },
        ArchiveEntry {
            name: "dev-launcher.png",
            bytes: &icon_512,
            mode: 0o644,
        },
        ArchiveEntry {
            name: "icons/128x128/dev-launcher.png",
            bytes: &icon_128,
            mode: 0o644,
        },
        ArchiveEntry {
            name: "icons/256x256/dev-launcher.png",
            bytes: &icon_256,
            mode: 0o644,
        },
        ArchiveEntry {
            name: "icons/512x512/dev-launcher.png",
            bytes: &icon_512,
            mode: 0o644,
        },
        ArchiveEntry {
            name: "install.sh",
            bytes: install_script.as_bytes(),
            mode: 0o755,
        },
        ArchiveEntry {
            name: "uninstall.sh",
            bytes: uninstall_script.as_bytes(),
            mode: 0o755,
        },
    ];

    write_tar_gz_bytes(&entries, dest_archive)
}

pub fn stage_deb_tree(input: &LinuxPackageInput<'_>, stage_dir: &Path) -> Result<(), String> {
    let deb_arch = deb_arch_for_target(input.target)?;
    let binary_bytes = read_required_file(input.binary_path)?;
    let icon_128 = read_required_file(&input.repo_root.join(ICON_PNG_128_REL_PATH))?;
    let icon_256 = read_required_file(&input.repo_root.join(ICON_PNG_256_REL_PATH))?;
    let icon_512 = read_required_file(&input.repo_root.join(ICON_PNG_512_REL_PATH))?;
    let desktop_entry = render_desktop_entry(input.version, "/usr/bin/launcher-app");

    let mut total_bytes: u64 = 0;
    total_bytes += write_staged_file(
        &stage_dir.join("usr/bin/launcher-app"),
        &binary_bytes,
        0o755,
    )?;
    create_symlink_if_unix("launcher-app", &stage_dir.join("usr/bin/dev-launcher"))?;
    total_bytes += write_staged_file(
        &stage_dir.join("usr/share/applications/dev-launcher.desktop"),
        desktop_entry.as_bytes(),
        0o644,
    )?;
    total_bytes += write_staged_file(
        &stage_dir.join("usr/share/icons/hicolor/128x128/apps/dev-launcher.png"),
        &icon_128,
        0o644,
    )?;
    total_bytes += write_staged_file(
        &stage_dir.join("usr/share/icons/hicolor/256x256/apps/dev-launcher.png"),
        &icon_256,
        0o644,
    )?;
    total_bytes += write_staged_file(
        &stage_dir.join("usr/share/icons/hicolor/512x512/apps/dev-launcher.png"),
        &icon_512,
        0o644,
    )?;
    total_bytes += write_staged_file(
        &stage_dir.join("usr/share/pixmaps/dev-launcher.png"),
        &icon_512,
        0o644,
    )?;

    let installed_size_kb = total_bytes.div_ceil(1024).max(1);
    let control = render_deb_control(input.version, deb_arch, installed_size_kb);
    let refresh_script = render_deb_desktop_refresh_script();
    let debian_dir = stage_dir.join("DEBIAN");
    fs::create_dir_all(&debian_dir)
        .map_err(|err| format!("Failed to create {}: {err}", debian_dir.display()))?;
    set_path_mode(&debian_dir, 0o755)?;

    write_staged_file(&debian_dir.join("control"), control.as_bytes(), 0o644)?;
    write_staged_file(
        &debian_dir.join("postinst"),
        refresh_script.as_bytes(),
        0o755,
    )?;
    write_staged_file(&debian_dir.join("postrm"), refresh_script.as_bytes(), 0o755)?;

    Ok(())
}

pub fn build_deb_package(
    input: &LinuxPackageInput<'_>,
    dest_deb: &Path,
    require_tool: bool,
) -> Result<Option<PathBuf>, String> {
    let Some(dpkg_deb) = find_program_in_path("dpkg-deb") else {
        if require_tool {
            return Err("Required tool 'dpkg-deb' was not found in PATH".to_owned());
        }
        eprintln!("Warning: 'dpkg-deb' not found; skipping .deb package");
        return Ok(None);
    };

    let temp = TempDirGuard::create("dev-launcher-deb")?;
    let stage_dir = temp.path().join(APP_SLUG);
    stage_deb_tree(input, &stage_dir)?;
    prepare_output_path(dest_deb)?;

    let status = Command::new(&dpkg_deb)
        .args(["--root-owner-group", "--build"])
        .arg(&stage_dir)
        .arg(dest_deb)
        .status()
        .map_err(|err| format!("Failed to execute {}: {err}", dpkg_deb.display()))?;
    if !status.success() {
        return Err(format!("dpkg-deb failed with status {status}"));
    }

    Ok(Some(dest_deb.to_path_buf()))
}

pub fn stage_appdir(input: &LinuxPackageInput<'_>, appdir: &Path) -> Result<(), String> {
    let binary_bytes = read_required_file(input.binary_path)?;
    let icon_128 = read_required_file(&input.repo_root.join(ICON_PNG_128_REL_PATH))?;
    let icon_256 = read_required_file(&input.repo_root.join(ICON_PNG_256_REL_PATH))?;
    let icon_512 = read_required_file(&input.repo_root.join(ICON_PNG_512_REL_PATH))?;
    let desktop_entry = render_desktop_entry(input.version, APP_BINARY);

    write_staged_file(&appdir.join("AppRun"), render_app_run().as_bytes(), 0o755)?;
    write_staged_file(
        &appdir.join("dev-launcher.desktop"),
        desktop_entry.as_bytes(),
        0o644,
    )?;
    write_staged_file(&appdir.join("dev-launcher.png"), &icon_512, 0o644)?;
    create_symlink_if_unix("dev-launcher.png", &appdir.join(".DirIcon"))?;
    write_staged_file(&appdir.join("usr/bin/launcher-app"), &binary_bytes, 0o755)?;
    write_staged_file(
        &appdir.join("usr/share/applications/dev-launcher.desktop"),
        desktop_entry.as_bytes(),
        0o644,
    )?;
    write_staged_file(
        &appdir.join("usr/share/icons/hicolor/128x128/apps/dev-launcher.png"),
        &icon_128,
        0o644,
    )?;
    write_staged_file(
        &appdir.join("usr/share/icons/hicolor/256x256/apps/dev-launcher.png"),
        &icon_256,
        0o644,
    )?;
    write_staged_file(
        &appdir.join("usr/share/icons/hicolor/512x512/apps/dev-launcher.png"),
        &icon_512,
        0o644,
    )?;

    Ok(())
}

pub fn build_appimage_package(
    input: &LinuxPackageInput<'_>,
    dest_appimage: &Path,
    require_tool: bool,
) -> Result<Option<PathBuf>, String> {
    let Some(appimagetool) = find_appimagetool() else {
        if require_tool {
            return Err(
                "Required tool 'appimagetool' was not found (set APPIMAGETOOL or add it to PATH)"
                    .to_owned(),
            );
        }
        eprintln!("Warning: 'appimagetool' not found; skipping .AppImage package");
        return Ok(None);
    };

    let appimage_arch = appimage_arch_for_target(input.target)?;
    let temp = TempDirGuard::create("dev-launcher-appimage")?;
    let appdir = temp.path().join("DevLauncher.AppDir");
    stage_appdir(input, &appdir)?;
    prepare_output_path(dest_appimage)?;

    let status = Command::new(&appimagetool)
        .arg("--no-appstream")
        .arg(&appdir)
        .arg(dest_appimage)
        .env("ARCH", appimage_arch)
        .env("APPIMAGE_EXTRACT_AND_RUN", "1")
        .status()
        .map_err(|err| format!("Failed to execute {}: {err}", appimagetool.display()))?;
    if !status.success() {
        return Err(format!("appimagetool failed with status {status}"));
    }

    set_path_mode(dest_appimage, 0o755)?;
    Ok(Some(dest_appimage.to_path_buf()))
}

fn find_appimagetool() -> Option<PathBuf> {
    if let Ok(explicit) = env::var("APPIMAGETOOL") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
    }
    find_program_in_path("appimagetool")
}

fn prepare_output_path(dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create {}: {err}", parent.display()))?;
    }
    if dest.exists() {
        fs::remove_file(dest)
            .map_err(|err| format!("Failed to remove stale {}: {err}", dest.display()))?;
    }
    Ok(())
}

fn write_staged_file(path: &Path, bytes: &[u8], mode: u32) -> Result<u64, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create {}: {err}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|err| format!("Failed to write {}: {err}", path.display()))?;
    set_path_mode(path, mode)?;
    Ok(bytes.len() as u64)
}

#[cfg(unix)]
fn set_path_mode(path: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)
        .map_err(|err| format!("Failed to stat {}: {err}", path.display()))?
        .permissions();
    perms.set_mode(mode);
    fs::set_permissions(path, perms)
        .map_err(|err| format!("Failed to chmod {}: {err}", path.display()))
}

#[cfg(not(unix))]
fn set_path_mode(_path: &Path, _mode: u32) -> Result<(), String> {
    Ok(())
}

#[cfg(unix)]
fn create_symlink_if_unix(target: &str, link: &Path) -> Result<(), String> {
    if let Some(parent) = link.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create {}: {err}", parent.display()))?;
    }
    if link.exists() || link.symlink_metadata().is_ok() {
        fs::remove_file(link)
            .map_err(|err| format!("Failed to replace symlink {}: {err}", link.display()))?;
    }
    std::os::unix::fs::symlink(target, link).map_err(|err| {
        format!(
            "Failed to create symlink {} -> {target}: {err}",
            link.display()
        )
    })
}

#[cfg(not(unix))]
fn create_symlink_if_unix(_target: &str, _link: &Path) -> Result<(), String> {
    Ok(())
}

fn read_required_file(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::GzDecoder;
    use std::fs::File;
    use std::io::Read;
    use tar::Archive;
    use tempfile::TempDir;

    #[test]
    fn renders_freedesktop_entry_with_expected_fields_and_version() {
        let entry = render_desktop_entry("0.3.1", "launcher-app");

        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("Type=Application\n"));
        assert!(entry.contains("Version=1.0\n"));
        assert!(entry.contains("Name=Dev Launcher\n"));
        assert!(entry.contains("Exec=launcher-app\n"));
        assert!(entry.contains("Icon=dev-launcher\n"));
        assert!(entry.contains("Terminal=false\n"));
        assert!(entry.contains("Categories=Development;\n"));
        assert!(entry.contains("Keywords=dev;launcher;tools;cli;git;\n"));
        assert!(entry.contains("StartupNotify=true\n"));
        assert!(entry.contains("StartupWMClass=launcher-app\n"));
        assert!(entry.contains("X-AppImage-Version=0.3.1\n"));
    }

    #[test]
    fn escapes_control_characters_and_backslashes_in_desktop_entry_version() {
        let entry = render_desktop_entry("0.3.1\nExec=evil\\path", "launcher-app");

        assert!(entry.contains("X-AppImage-Version=0.3.1\\nExec=evil\\\\path\n"));
        assert!(!entry.contains("\nExec=evil"));
    }

    #[test]
    fn packages_linux_desktop_bundle_with_png_icons_and_install_scripts() {
        let temp = TempDir::new().expect("tempdir");
        let binary = temp.path().join("launcher-app");
        let assets = temp.path().join("crates/launcher-app/assets");
        fs::create_dir_all(&assets).expect("create assets");
        fs::write(&binary, b"elf-bin").expect("write binary");
        fs::write(assets.join("app-icon-128.png"), b"png-128").expect("write 128");
        fs::write(assets.join("app-icon-256.png"), b"png-256").expect("write 256");
        fs::write(assets.join("app-icon.png"), b"png-512").expect("write 512");
        let archive_path = temp.path().join("dev-launcher-desktop.tar.gz");

        package_linux_desktop_bundle(&binary, temp.path(), "0.2.0", &archive_path)
            .expect("package bundle");

        let file = File::open(&archive_path).expect("open archive");
        let mut archive = Archive::new(GzDecoder::new(file));
        let mut items = Vec::new();
        for entry in archive.entries().expect("entries") {
            let mut entry = entry.expect("entry");
            let name = entry.path().expect("path").to_string_lossy().into_owned();
            let mode = entry.header().mode().expect("mode") & 0o777;
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).expect("read bytes");
            items.push((name, mode, bytes));
        }

        let summary: Vec<(&str, u32)> = items
            .iter()
            .map(|(name, mode, _)| (name.as_str(), *mode))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("launcher-app", 0o755),
                ("dev-launcher.desktop", 0o644),
                ("dev-launcher.png", 0o644),
                ("icons/128x128/dev-launcher.png", 0o644),
                ("icons/256x256/dev-launcher.png", 0o644),
                ("icons/512x512/dev-launcher.png", 0o644),
                ("install.sh", 0o755),
                ("uninstall.sh", 0o755),
            ]
        );
        assert!(String::from_utf8_lossy(&items[1].2).contains("X-AppImage-Version=0.2.0"));
        assert!(String::from_utf8_lossy(&items[6].2).contains("gtk-update-icon-cache"));
        assert!(String::from_utf8_lossy(&items[7].2).contains("Removed Dev Launcher"));
    }

    fn write_fake_linux_fixture(root: &Path) -> PathBuf {
        let binary = root.join("launcher-app");
        let assets = root.join("crates/launcher-app/assets");
        fs::create_dir_all(&assets).expect("create assets");
        fs::write(&binary, b"elf-bin").expect("write binary");
        fs::write(assets.join("app-icon-128.png"), b"png-128").expect("write 128");
        fs::write(assets.join("app-icon-256.png"), b"png-256").expect("write 256");
        fs::write(assets.join("app-icon.png"), b"png-512").expect("write 512");
        binary
    }

    #[test]
    fn formats_linux_native_installer_filenames_and_deb_control() {
        assert_eq!(
            deb_filename("0.1.0", "x86_64-unknown-linux-gnu"),
            Ok("dev-launcher_0.1.0_amd64.deb".to_owned())
        );
        assert_eq!(
            deb_filename("0.1.0", "aarch64-unknown-linux-gnu"),
            Ok("dev-launcher_0.1.0_arm64.deb".to_owned())
        );
        assert_eq!(
            appimage_filename("0.1.0", "x86_64-unknown-linux-gnu"),
            Ok("Dev-Launcher-0.1.0-x86_64.AppImage".to_owned())
        );
        assert_eq!(
            appimage_filename("0.1.0", "aarch64-unknown-linux-gnu"),
            Ok("Dev-Launcher-0.1.0-aarch64.AppImage".to_owned())
        );

        let control = render_deb_control("0.2.3", "amd64", 42);
        assert!(control.contains("Package: dev-launcher\n"));
        assert!(control.contains("Version: 0.2.3\n"));
        assert!(control.contains("Architecture: amd64\n"));
        assert!(control.contains("Installed-Size: 42\n"));
        assert!(control.contains("Recommends: git\n"));
        assert!(control.contains("libssl3t64 | libssl3"));
    }

    #[test]
    fn stages_deb_tree_and_appdir_with_expected_layout() {
        let temp = TempDir::new().expect("tempdir");
        let binary = write_fake_linux_fixture(temp.path());
        let input = LinuxPackageInput {
            binary_path: &binary,
            repo_root: temp.path(),
            target: "x86_64-unknown-linux-gnu",
            version: "0.2.0",
        };

        let deb_stage = temp.path().join("deb-stage");
        stage_deb_tree(&input, &deb_stage).expect("stage deb");
        assert!(deb_stage.join("usr/bin/launcher-app").is_file());
        assert!(
            deb_stage
                .join("usr/share/applications/dev-launcher.desktop")
                .is_file()
        );
        assert!(
            deb_stage
                .join("usr/share/icons/hicolor/128x128/apps/dev-launcher.png")
                .is_file()
        );
        assert!(
            deb_stage
                .join("usr/share/icons/hicolor/256x256/apps/dev-launcher.png")
                .is_file()
        );
        assert!(
            deb_stage
                .join("usr/share/icons/hicolor/512x512/apps/dev-launcher.png")
                .is_file()
        );
        assert!(
            deb_stage
                .join("usr/share/pixmaps/dev-launcher.png")
                .is_file()
        );
        assert!(deb_stage.join("DEBIAN/control").is_file());
        assert!(deb_stage.join("DEBIAN/postinst").is_file());
        assert!(deb_stage.join("DEBIAN/postrm").is_file());
        let desktop =
            fs::read_to_string(deb_stage.join("usr/share/applications/dev-launcher.desktop"))
                .expect("read desktop");
        assert!(desktop.contains("Exec=/usr/bin/launcher-app\n"));
        #[cfg(unix)]
        assert_eq!(
            fs::read_link(deb_stage.join("usr/bin/dev-launcher")).expect("symlink"),
            PathBuf::from("launcher-app")
        );

        let appdir = temp.path().join("DevLauncher.AppDir");
        stage_appdir(&input, &appdir).expect("stage appdir");
        assert!(appdir.join("AppRun").is_file());
        assert!(appdir.join("dev-launcher.desktop").is_file());
        assert!(appdir.join("dev-launcher.png").is_file());
        assert!(appdir.join("usr/bin/launcher-app").is_file());
        assert!(
            appdir
                .join("usr/share/applications/dev-launcher.desktop")
                .is_file()
        );
        assert!(
            appdir
                .join("usr/share/icons/hicolor/512x512/apps/dev-launcher.png")
                .is_file()
        );
        #[cfg(unix)]
        assert_eq!(
            fs::read_link(appdir.join(".DirIcon")).expect("diricon symlink"),
            PathBuf::from("dev-launcher.png")
        );
    }

    #[test]
    fn builds_valid_deb_when_dpkg_deb_is_available() {
        let Some(dpkg_deb) = find_program_in_path("dpkg-deb") else {
            return;
        };

        let temp = TempDir::new().expect("tempdir");
        let binary = write_fake_linux_fixture(temp.path());
        let input = LinuxPackageInput {
            binary_path: &binary,
            repo_root: temp.path(),
            target: "x86_64-unknown-linux-gnu",
            version: "0.2.0",
        };
        let dest = temp.path().join("out/dev-launcher_0.2.0_amd64.deb");

        let built = build_deb_package(&input, &dest, true)
            .expect("build deb")
            .expect("deb path");
        assert_eq!(built, dest);
        assert!(dest.is_file());

        let info = Command::new(&dpkg_deb)
            .args(["--info"])
            .arg(&dest)
            .output()
            .expect("dpkg-deb --info");
        assert!(info.status.success());
        let info_text = String::from_utf8_lossy(&info.stdout);
        assert!(info_text.contains("Package: dev-launcher"));
        assert!(info_text.contains("Version: 0.2.0"));

        let contents = Command::new(&dpkg_deb)
            .args(["--contents"])
            .arg(&dest)
            .output()
            .expect("dpkg-deb --contents");
        assert!(contents.status.success());
        let contents_text = String::from_utf8_lossy(&contents.stdout);
        assert!(contents_text.contains("./usr/bin/launcher-app"));
        assert!(contents_text.contains("./usr/bin/dev-launcher"));
        assert!(contents_text.contains("./usr/share/applications/dev-launcher.desktop"));
        assert!(contents_text.contains("./usr/share/icons/hicolor/512x512/apps/dev-launcher.png"));
    }
}

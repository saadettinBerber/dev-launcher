use std::fs;
use std::path::Path;

use crate::archive::{ArchiveEntry, write_tar_gz_bytes};
use crate::metadata::{APP_BINARY, APP_NAME};

pub fn render_desktop_entry(version: &str) -> String {
    let app_name = escape_desktop_value(APP_NAME);
    let version = escape_desktop_value(version);
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name={app_name}\n\
         Comment=Desktop launcher for managing developer tools and repositories\n\
         Exec={APP_BINARY}\n\
         Icon=dev-launcher\n\
         Terminal=false\n\
         Categories=Development;Utility;\n\
         StartupWMClass={APP_BINARY}\n\
         X-AppImage-Version={version}\n"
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
    icon_source: &Path,
    version: &str,
    dest_archive: &Path,
) -> Result<(), String> {
    let binary_bytes = fs::read(binary_path)
        .map_err(|err| format!("Failed to read {}: {err}", binary_path.display()))?;
    let icon_bytes = fs::read(icon_source)
        .map_err(|err| format!("Failed to read {}: {err}", icon_source.display()))?;
    let desktop_entry = render_desktop_entry(version);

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
            name: "dev-launcher.jpg",
            bytes: &icon_bytes,
            mode: 0o644,
        },
    ];

    write_tar_gz_bytes(&entries, dest_archive)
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
        let entry = render_desktop_entry("0.3.1");

        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("Type=Application\n"));
        assert!(entry.contains("Version=1.0\n"));
        assert!(entry.contains("Name=Dev Launcher\n"));
        assert!(entry.contains("Exec=launcher-app\n"));
        assert!(entry.contains("Icon=dev-launcher\n"));
        assert!(entry.contains("Terminal=false\n"));
        assert!(entry.contains("Categories=Development;Utility;\n"));
        assert!(entry.contains("StartupWMClass=launcher-app\n"));
        assert!(entry.contains("X-AppImage-Version=0.3.1\n"));
    }

    #[test]
    fn escapes_control_characters_and_backslashes_in_desktop_entry_version() {
        let entry = render_desktop_entry("0.3.1\nExec=evil\\path");

        assert!(entry.contains("X-AppImage-Version=0.3.1\\nExec=evil\\\\path\n"));
        assert!(!entry.contains("\nExec=evil"));
    }

    #[test]
    fn packages_linux_desktop_bundle_with_binary_desktop_file_and_icon() {
        let temp = TempDir::new().expect("tempdir");
        let binary = temp.path().join("launcher-app");
        let icon = temp.path().join("app-icon.jpg");
        let archive_path = temp.path().join("dev-launcher-desktop.tar.gz");
        fs::write(&binary, b"elf-bin").expect("write binary");
        fs::write(&icon, b"jpg-bytes").expect("write icon");

        package_linux_desktop_bundle(&binary, &icon, "0.1.0", &archive_path)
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

        assert_eq!(items.len(), 3);
        assert_eq!(items[0].0, "launcher-app");
        assert_eq!(items[0].1, 0o755);
        assert_eq!(items[0].2, b"elf-bin");
        assert_eq!(items[1].0, "dev-launcher.desktop");
        assert_eq!(items[1].1, 0o644);
        assert!(String::from_utf8_lossy(&items[1].2).contains("X-AppImage-Version=0.1.0"));
        assert_eq!(items[2].0, "dev-launcher.jpg");
        assert_eq!(items[2].1, 0o644);
        assert_eq!(items[2].2, b"jpg-bytes");
    }
}

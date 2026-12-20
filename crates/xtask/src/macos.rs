use std::path::{Path, PathBuf};

#[cfg(any(target_os = "macos", test))]
use crate::metadata::{APP_BINARY, APP_NAME, BUNDLE_ID, MIN_MACOS_VERSION};

#[cfg(any(target_os = "macos", test))]
pub fn render_info_plist(version: &str) -> String {
    let app_name = xml_escape(APP_NAME);
    let bundle_id = xml_escape(BUNDLE_ID);
    let app_binary = xml_escape(APP_BINARY);
    let version = xml_escape(version);
    let min_macos = xml_escape(MIN_MACOS_VERSION);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>{app_name}</string>
  <key>CFBundleDisplayName</key>
  <string>{app_name}</string>
  <key>CFBundleIdentifier</key>
  <string>{bundle_id}</string>
  <key>CFBundleExecutable</key>
  <string>{app_binary}</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>{version}</string>
  <key>CFBundleVersion</key>
  <string>{version}</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>LSMinimumSystemVersion</key>
  <string>{min_macos}</string>
</dict>
</plist>
"#
    )
}

#[cfg(any(target_os = "macos", test))]
fn xml_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(target_os = "macos")]
pub fn build_app_bundle(
    binary_path: &Path,
    icon_source: &Path,
    version: &str,
    output_app_dir: &Path,
) -> Result<(), String> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    if !binary_path.is_file() {
        return Err(format!("Binary not found at {}", binary_path.display()));
    }
    if !icon_source.is_file() {
        return Err(format!(
            "Icon source not found at {}",
            icon_source.display()
        ));
    }

    let work_dir = crate::TempDirGuard::create("dev-launcher-app")?;
    let stage_app = work_dir.path().join(crate::metadata::BUNDLE_NAME);
    let macos_dir = stage_app.join("Contents/MacOS");
    let resources_dir = stage_app.join("Contents/Resources");
    fs::create_dir_all(&macos_dir)
        .map_err(|err| format!("Failed to create {}: {err}", macos_dir.display()))?;
    fs::create_dir_all(&resources_dir)
        .map_err(|err| format!("Failed to create {}: {err}", resources_dir.display()))?;

    let icns_path = resources_dir.join("AppIcon.icns");
    build_icns(icon_source, &icns_path, work_dir.path())?;

    let staged_binary = macos_dir.join(APP_BINARY);
    fs::copy(binary_path, &staged_binary).map_err(|err| {
        format!(
            "Failed to copy binary to {}: {err}",
            staged_binary.display()
        )
    })?;
    let mut perms = fs::metadata(&staged_binary)
        .map_err(|err| format!("Failed to stat {}: {err}", staged_binary.display()))?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&staged_binary, perms)
        .map_err(|err| format!("Failed to chmod {}: {err}", staged_binary.display()))?;

    let plist_path = stage_app.join("Contents/Info.plist");
    fs::write(&plist_path, render_info_plist(version))
        .map_err(|err| format!("Failed to write {}: {err}", plist_path.display()))?;

    run_tool("plutil", &["-lint", path_str(&plist_path)?])?;
    run_tool(
        "codesign",
        &["--force", "--deep", "--sign", "-", path_str(&stage_app)?],
    )?;

    if let Some(parent) = output_app_dir.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create {}: {err}", parent.display()))?;
    }
    if output_app_dir.exists() {
        fs::remove_dir_all(output_app_dir)
            .map_err(|err| format!("Failed to remove {}: {err}", output_app_dir.display()))?;
    }
    run_tool("ditto", &[path_str(&stage_app)?, path_str(output_app_dir)?])?;

    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn build_app_bundle(
    _binary_path: &Path,
    _icon_source: &Path,
    _version: &str,
    _output_app_dir: &Path,
) -> Result<(), String> {
    Err("macOS .app bundle creation is only supported on macOS".to_owned())
}

#[cfg(target_os = "macos")]
pub fn install_app_bundle(bundle_dir: &Path, dest_dir: Option<&Path>) -> Result<PathBuf, String> {
    use std::fs;
    use std::process;

    use crate::metadata::BUNDLE_NAME;

    if !bundle_dir.is_dir() {
        return Err(format!("App bundle not found at {}", bundle_dir.display()));
    }

    let install_root = resolve_install_dir(dest_dir)?;
    let target_app = install_root.join(BUNDLE_NAME);
    let temp_app = install_root.join(format!(".{BUNDLE_NAME}.tmp.{}", process::id()));
    let backup_app = install_root.join(format!(".{BUNDLE_NAME}.backup.{}", process::id()));

    remove_dir_if_exists(&temp_app)?;
    remove_dir_if_exists(&backup_app)?;

    let temp_str = match path_str(&temp_app) {
        Ok(value) => value,
        Err(err) => {
            fs::remove_dir_all(&temp_app).ok();
            return Err(err);
        }
    };
    if let Err(err) = run_tool("ditto", &[path_str(bundle_dir)?, temp_str]) {
        fs::remove_dir_all(&temp_app).ok();
        return Err(err);
    }

    let had_existing = target_app.exists();
    if had_existing && let Err(err) = fs::rename(&target_app, &backup_app) {
        fs::remove_dir_all(&temp_app).ok();
        return Err(format!(
            "Failed to stage existing {}: {err}",
            target_app.display()
        ));
    }

    if let Err(err) = fs::rename(&temp_app, &target_app) {
        fs::remove_dir_all(&temp_app).ok();
        if had_existing {
            fs::rename(&backup_app, &target_app).ok();
        }
        return Err(format!(
            "Failed to move {} to {}: {err}",
            temp_app.display(),
            target_app.display()
        ));
    }

    if had_existing {
        fs::remove_dir_all(&backup_app).ok();
    }

    run_tool("touch", &[path_str(&target_app)?])?;
    Ok(target_app)
}

#[cfg(target_os = "macos")]
fn remove_dir_if_exists(path: &Path) -> Result<(), String> {
    if path.exists() {
        std::fs::remove_dir_all(path)
            .map_err(|err| format!("Failed to clean {}: {err}", path.display()))?;
    }
    Ok(())
}

pub fn dmg_filename(version: &str, target: &str) -> String {
    format!("Dev-Launcher-{version}-{target}.dmg")
}

#[cfg(target_os = "macos")]
pub fn build_dmg_installer(bundle_dir: &Path, dest_dmg: &Path) -> Result<PathBuf, String> {
    use std::fs;

    if !bundle_dir.is_dir() {
        return Err(format!("App bundle not found at {}", bundle_dir.display()));
    }

    let work_dir = crate::TempDirGuard::create("dev-launcher-dmg")?;
    let stage_dir = work_dir.path().join("stage");
    fs::create_dir_all(&stage_dir)
        .map_err(|err| format!("Failed to create {}: {err}", stage_dir.display()))?;

    let staged_app = stage_dir.join(crate::metadata::BUNDLE_NAME);
    run_tool("ditto", &[path_str(bundle_dir)?, path_str(&staged_app)?])?;
    std::os::unix::fs::symlink("/Applications", stage_dir.join("Applications"))
        .map_err(|err| format!("Failed to create Applications symlink: {err}"))?;

    if let Some(parent) = dest_dmg.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create {}: {err}", parent.display()))?;
    }
    if dest_dmg.exists() {
        fs::remove_file(dest_dmg)
            .map_err(|err| format!("Failed to remove stale {}: {err}", dest_dmg.display()))?;
    }

    run_tool(
        "hdiutil",
        &[
            "create",
            "-volname",
            crate::metadata::APP_NAME,
            "-srcfolder",
            path_str(&stage_dir)?,
            "-ov",
            "-format",
            "UDZO",
            path_str(dest_dmg)?,
        ],
    )?;

    Ok(dest_dmg.to_path_buf())
}

#[cfg(not(target_os = "macos"))]
#[allow(dead_code)]
pub fn build_dmg_installer(_bundle_dir: &Path, _dest_dmg: &Path) -> Result<PathBuf, String> {
    Err("macOS .dmg creation is only supported on macOS".to_owned())
}

#[cfg(not(target_os = "macos"))]
pub fn install_app_bundle(_bundle_dir: &Path, _dest_dir: Option<&Path>) -> Result<PathBuf, String> {
    Err("Installing macOS .app bundles is only supported on macOS".to_owned())
}

#[cfg(target_os = "macos")]
const ICONSET_SIZES: &[(u32, &str)] = &[
    (16, "icon_16x16.png"),
    (32, "icon_16x16@2x.png"),
    (32, "icon_32x32.png"),
    (64, "icon_32x32@2x.png"),
    (128, "icon_128x128.png"),
    (256, "icon_128x128@2x.png"),
    (256, "icon_256x256.png"),
    (512, "icon_256x256@2x.png"),
    (512, "icon_512x512.png"),
    (1024, "icon_512x512@2x.png"),
];

#[cfg(target_os = "macos")]
fn build_icns(icon_source: &Path, output_icns: &Path, work_dir: &Path) -> Result<(), String> {
    use std::fs;

    let base_png = work_dir.join("base.png");
    let iconset_dir = work_dir.join("AppIcon.iconset");
    fs::create_dir_all(&iconset_dir)
        .map_err(|err| format!("Failed to create {}: {err}", iconset_dir.display()))?;

    run_tool(
        "sips",
        &[
            "-s",
            "format",
            "png",
            path_str(icon_source)?,
            "--out",
            path_str(&base_png)?,
        ],
    )?;

    let width = read_sips_dimension(&base_png, "pixelWidth")?;
    let height = read_sips_dimension(&base_png, "pixelHeight")?;
    if width != height {
        let min_dim = width.min(height).to_string();
        run_tool("sips", &["-c", &min_dim, &min_dim, path_str(&base_png)?])?;
    }

    let base_png_str = path_str(&base_png)?;
    for (size, filename) in ICONSET_SIZES {
        let size_arg = size.to_string();
        let out_path = iconset_dir.join(filename);
        run_tool(
            "sips",
            &[
                "-z",
                &size_arg,
                &size_arg,
                base_png_str,
                "--out",
                path_str(&out_path)?,
            ],
        )?;
    }

    run_tool(
        "iconutil",
        &[
            "-c",
            "icns",
            path_str(&iconset_dir)?,
            "-o",
            path_str(output_icns)?,
        ],
    )
}

#[cfg(target_os = "macos")]
fn read_sips_dimension(image_path: &Path, property: &str) -> Result<u32, String> {
    use std::process::Command;

    let output = Command::new("sips")
        .args(["-g", property, path_str(image_path)?])
        .output()
        .map_err(|err| format!("Failed to execute sips: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "sips -g {property} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let prefix = format!("{property}:");
    stdout
        .lines()
        .find_map(|line| line.trim().strip_prefix(&prefix))
        .map(str::trim)
        .and_then(|value| value.parse::<u32>().ok())
        .ok_or_else(|| format!("Could not parse {property} from sips output"))
}

#[cfg(target_os = "macos")]
fn resolve_install_dir(dest_dir: Option<&Path>) -> Result<PathBuf, String> {
    use std::env;

    if let Some(explicit) = dest_dir {
        return ensure_writable_dir(explicit);
    }

    let system_apps = Path::new("/Applications");
    if system_apps.is_dir() && is_dir_writable(system_apps) {
        return Ok(system_apps.to_path_buf());
    }

    let home =
        env::var_os("HOME").ok_or_else(|| "HOME environment variable is not set".to_owned())?;
    let user_apps = PathBuf::from(home).join("Applications");
    ensure_writable_dir(&user_apps)
}

#[cfg(target_os = "macos")]
fn ensure_writable_dir(dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir)
        .map_err(|err| format!("Failed to create {}: {err}", dir.display()))?;
    if !is_dir_writable(dir) {
        return Err(format!(
            "Destination directory '{}' is not writable",
            dir.display()
        ));
    }
    Ok(dir.to_path_buf())
}

#[cfg(target_os = "macos")]
fn is_dir_writable(dir: &Path) -> bool {
    use std::fs::OpenOptions;
    use std::process;

    let probe = dir.join(format!(".dev-launcher-write-probe-{}", process::id()));
    let created = OpenOptions::new().write(true).create_new(true).open(&probe);
    if created.is_ok() {
        std::fs::remove_file(&probe).ok();
        true
    } else {
        false
    }
}

#[cfg(target_os = "macos")]
fn run_tool(program: &str, args: &[&str]) -> Result<(), String> {
    use std::process::Command;

    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|err| format!("Failed to execute '{program}': {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if !stderr.trim().is_empty() {
            stderr.trim()
        } else {
            stdout.trim()
        };
        return Err(format!("'{program}' failed: {detail}"));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn path_str(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| format!("Path contains non-UTF-8 characters: {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_info_plist_with_required_bundle_metadata() {
        let plist = render_info_plist("0.4.2");

        assert!(plist.contains("<key>CFBundleName</key>\n  <string>Dev Launcher</string>"));
        assert!(plist.contains("<key>CFBundleDisplayName</key>\n  <string>Dev Launcher</string>"));
        assert!(plist.contains(
            "<key>CFBundleIdentifier</key>\n  <string>com.saadettinberber.dev-launcher</string>"
        ));
        assert!(plist.contains("<key>CFBundleExecutable</key>\n  <string>launcher-app</string>"));
        assert!(plist.contains("<key>CFBundleIconFile</key>\n  <string>AppIcon</string>"));
        assert!(plist.contains("<key>CFBundlePackageType</key>\n  <string>APPL</string>"));
        assert!(plist.contains("<key>CFBundleShortVersionString</key>\n  <string>0.4.2</string>"));
        assert!(plist.contains("<key>CFBundleVersion</key>\n  <string>0.4.2</string>"));
        assert!(plist.contains("<key>NSHighResolutionCapable</key>\n  <true/>"));
        assert!(plist.contains("<key>LSMinimumSystemVersion</key>\n  <string>12.0</string>"));
    }

    #[test]
    fn formats_dmg_filename_with_version_and_target() {
        assert_eq!(
            dmg_filename("0.1.0", "aarch64-apple-darwin"),
            "Dev-Launcher-0.1.0-aarch64-apple-darwin.dmg"
        );
    }

    #[test]
    fn escapes_xml_characters_in_info_plist_version() {
        let plist = render_info_plist("1.0.0-alpha&<\"test\">'");

        assert!(plist.contains(
            "<key>CFBundleShortVersionString</key>\n  <string>1.0.0-alpha&amp;&lt;&quot;test&quot;&gt;&apos;</string>"
        ));
        assert!(plist.contains(
            "<key>CFBundleVersion</key>\n  <string>1.0.0-alpha&amp;&lt;&quot;test&quot;&gt;&apos;</string>"
        ));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn install_app_bundle_replaces_existing_bundle_without_leftover_temp_dirs() {
        use std::fs;
        use tempfile::TempDir;

        let temp = TempDir::new().expect("tempdir");
        let source_v1 = temp.path().join("src1/Dev Launcher.app");
        let source_v2 = temp.path().join("src2/Dev Launcher.app");
        let dest = temp.path().join("Apps");
        fs::create_dir_all(source_v1.join("Contents")).expect("create v1");
        fs::create_dir_all(source_v2.join("Contents")).expect("create v2");
        fs::write(source_v1.join("Contents/marker"), b"v1").expect("write v1");
        fs::write(source_v2.join("Contents/marker"), b"v2").expect("write v2");

        let installed = install_app_bundle(&source_v1, Some(&dest)).expect("install v1");
        assert_eq!(
            fs::read(installed.join("Contents/marker")).expect("read v1"),
            b"v1"
        );

        let replaced = install_app_bundle(&source_v2, Some(&dest)).expect("install v2");
        assert_eq!(replaced, installed);
        assert_eq!(
            fs::read(replaced.join("Contents/marker")).expect("read v2"),
            b"v2"
        );

        let entries: Vec<String> = fs::read_dir(&dest)
            .expect("read dest")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(entries, vec!["Dev Launcher.app"]);
    }
}

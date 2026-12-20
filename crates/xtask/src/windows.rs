use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::TempDirGuard;
use crate::archive::{ArchiveEntry, write_zip_bytes, write_zip_single_file};
use crate::metadata::{
    APP_BINARY, APP_HOMEPAGE, APP_NAME, APP_PUBLISHER, CLI_BINARY, ICON_ICO_REL_PATH,
    binary_filename, find_program_in_path, windows_arch_for_target,
};

pub struct WindowsPackageRequest<'a> {
    pub repo_root: &'a Path,
    pub release_dir: &'a Path,
    pub target: &'a str,
    pub version: &'a str,
    pub dist_dir: &'a Path,
    pub require_installers: bool,
}

pub fn setup_exe_filename(version: &str, target: &str) -> Result<String, String> {
    let arch = windows_arch_for_target(target)?;
    Ok(format!("Dev-Launcher-{version}-{arch}-setup.exe"))
}

pub fn render_nsis_script(version: &str, output_file: &str) -> String {
    let out_file = escape_nsis_string(output_file);
    let version = escape_nsis_string(version);
    format!(
        r#"Unicode True
!include "MUI2.nsh"

Name "{APP_NAME}"
OutFile "{out_file}"
InstallDir "$LOCALAPPDATA\Programs\{APP_NAME}"
InstallDirRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ICON "app-icon.ico"
!define MUI_UNICON "app-icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\{APP_BINARY}.exe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "{APP_NAME} (Required)" SecCore
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "{APP_BINARY}.exe"
  File "app-icon.ico"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\{APP_NAME}"
  CreateShortcut "$SMPROGRAMS\{APP_NAME}\{APP_NAME}.lnk" "$INSTDIR\{APP_BINARY}.exe" "" "$INSTDIR\app-icon.ico" 0

  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher" "DisplayName" "{APP_NAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher" "DisplayVersion" "{version}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher" "Publisher" "{APP_PUBLISHER}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher" "DisplayIcon" "$INSTDIR\app-icon.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher" "URLInfoAbout" "{APP_HOMEPAGE}"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher" "NoRepair" 1
SectionEnd

Section "Desktop Shortcut" SecDesktop
  CreateShortcut "$DESKTOP\{APP_NAME}.lnk" "$INSTDIR\{APP_BINARY}.exe" "" "$INSTDIR\app-icon.ico" 0
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\{APP_NAME}.lnk"
  Delete "$SMPROGRAMS\{APP_NAME}\{APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\{APP_NAME}"
  Delete "$INSTDIR\{APP_BINARY}.exe"
  Delete "$INSTDIR\app-icon.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DevLauncher"
SectionEnd
"#
    )
}

fn escape_nsis_string(value: &str) -> String {
    value.replace('$', "$$").replace('"', "$\\\"")
}

pub fn render_windows_install_script(version: &str) -> String {
    format!(
        r#"# Installs {APP_NAME} v{version} for the current Windows user with a Start Menu shortcut.
$ErrorActionPreference = 'Stop'

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\{APP_NAME}'
$TargetExe = Join-Path $InstallDir '{APP_BINARY}.exe'
$TargetIcon = Join-Path $InstallDir 'app-icon.ico'

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item -Force (Join-Path $ScriptDir '{APP_BINARY}.exe') $TargetExe
Copy-Item -Force (Join-Path $ScriptDir 'app-icon.ico') $TargetIcon

$StartMenuDir = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
New-Item -ItemType Directory -Force -Path $StartMenuDir | Out-Null
$ShortcutPath = Join-Path $StartMenuDir '{APP_NAME}.lnk'

$WshShell = New-Object -ComObject WScript.Shell
$Shortcut = $WshShell.CreateShortcut($ShortcutPath)
$Shortcut.TargetPath = $TargetExe
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.IconLocation = "$TargetIcon,0"
$Shortcut.Description = 'Desktop launcher for managing developer tools and repositories'
$Shortcut.Save()

Write-Host "Installed {APP_NAME} v{version} to $TargetExe"
Write-Host "Start Menu shortcut: $ShortcutPath"
"#
    )
}

pub fn render_windows_uninstall_script() -> String {
    format!(
        r#"# Removes {APP_NAME} and its Start Menu shortcut for the current Windows user.
$ErrorActionPreference = 'Stop'

$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\{APP_NAME}'
$ShortcutPath = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\{APP_NAME}.lnk'

if (Test-Path $ShortcutPath) {{
    Remove-Item -Force $ShortcutPath
}}
if (Test-Path $InstallDir) {{
    Remove-Item -Recurse -Force $InstallDir
}}

Write-Host "Removed {APP_NAME}"
"#
    )
}

pub fn package_windows_archives(req: &WindowsPackageRequest<'_>) -> Result<Vec<PathBuf>, String> {
    let app_bin_name = binary_filename(APP_BINARY, req.target);
    let cli_bin_name = binary_filename(CLI_BINARY, req.target);
    let app_bin_path = req.release_dir.join(&app_bin_name);
    let cli_bin_path = req.release_dir.join(&cli_bin_name);

    let app_archive = req
        .dist_dir
        .join(format!("{APP_BINARY}-{}.zip", req.target));
    let cli_archive = req
        .dist_dir
        .join(format!("{CLI_BINARY}-{}.zip", req.target));
    let desktop_archive = req
        .dist_dir
        .join(format!("dev-launcher-desktop-{}.zip", req.target));

    write_zip_single_file(&app_bin_path, &app_bin_name, &app_archive)?;
    write_zip_single_file(&cli_bin_path, &cli_bin_name, &cli_archive)?;
    package_windows_desktop_bundle(&app_bin_path, req.repo_root, req.version, &desktop_archive)?;

    let mut created = vec![app_archive, cli_archive, desktop_archive];
    let setup_name = setup_exe_filename(req.version, req.target)?;
    let setup_path = req.dist_dir.join(setup_name);
    if let Some(built) = build_windows_setup_exe(&app_bin_path, req, &setup_path)? {
        created.push(built);
    }

    Ok(created)
}

pub fn build_windows_setup_exe(
    binary_path: &Path,
    req: &WindowsPackageRequest<'_>,
    dest_exe: &Path,
) -> Result<Option<PathBuf>, String> {
    let Some(makensis) = find_makensis() else {
        if req.require_installers {
            return Err(
                "Required tool 'makensis' (NSIS) was not found (set MAKENSIS or add it to PATH)"
                    .to_owned(),
            );
        }
        eprintln!("Warning: 'makensis' not found; skipping Windows Setup.exe installer");
        return Ok(None);
    };

    let ico_path = req.repo_root.join(ICON_ICO_REL_PATH);
    let temp = TempDirGuard::create("dev-launcher-nsis")?;
    let stage_dir = temp.path();

    fs::copy(binary_path, stage_dir.join("launcher-app.exe"))
        .map_err(|err| format!("Failed to stage {}: {err}", binary_path.display()))?;
    fs::copy(&ico_path, stage_dir.join("app-icon.ico"))
        .map_err(|err| format!("Failed to stage {}: {err}", ico_path.display()))?;

    let script = render_nsis_script(req.version, "setup.exe");
    let script_path = stage_dir.join("installer.nsi");
    fs::write(&script_path, script)
        .map_err(|err| format!("Failed to write {}: {err}", script_path.display()))?;

    let status = Command::new(&makensis)
        .arg("installer.nsi")
        .current_dir(stage_dir)
        .status()
        .map_err(|err| format!("Failed to execute {}: {err}", makensis.display()))?;
    if !status.success() {
        return Err(format!("makensis failed with status {status}"));
    }

    let staged_exe = stage_dir.join("setup.exe");
    if !staged_exe.is_file() {
        return Err("makensis exited cleanly but did not produce setup.exe".to_owned());
    }

    if let Some(parent) = dest_exe.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create {}: {err}", parent.display()))?;
    }
    fs::copy(&staged_exe, dest_exe)
        .map_err(|err| format!("Failed to copy installer to {}: {err}", dest_exe.display()))?;

    Ok(Some(dest_exe.to_path_buf()))
}

fn find_makensis() -> Option<PathBuf> {
    if let Ok(explicit) = env::var("MAKENSIS") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(found) =
        find_program_in_path("makensis.exe").or_else(|| find_program_in_path("makensis"))
    {
        return Some(found);
    }
    if cfg!(target_os = "windows") {
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Ok(root) = env::var(var) {
                let candidate = Path::new(&root).join("NSIS").join("makensis.exe");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

pub fn package_windows_desktop_bundle(
    binary_path: &Path,
    repo_root: &Path,
    version: &str,
    dest_archive: &Path,
) -> Result<(), String> {
    let binary_bytes = fs::read(binary_path)
        .map_err(|err| format!("Failed to read {}: {err}", binary_path.display()))?;
    let ico_path = repo_root.join(ICON_ICO_REL_PATH);
    let ico_bytes = fs::read(&ico_path)
        .map_err(|err| format!("Failed to read {}: {err}", ico_path.display()))?;
    let install_ps1 = render_windows_install_script(version);
    let uninstall_ps1 = render_windows_uninstall_script();

    let entries = [
        ArchiveEntry {
            name: "launcher-app.exe",
            bytes: &binary_bytes,
            mode: 0o755,
        },
        ArchiveEntry {
            name: "app-icon.ico",
            bytes: &ico_bytes,
            mode: 0o644,
        },
        ArchiveEntry {
            name: "install.ps1",
            bytes: install_ps1.as_bytes(),
            mode: 0o644,
        },
        ArchiveEntry {
            name: "uninstall.ps1",
            bytes: uninstall_ps1.as_bytes(),
            mode: 0o644,
        },
    ];

    write_zip_bytes(&entries, dest_archive)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use tempfile::TempDir;
    use zip::ZipArchive;

    #[test]
    fn packages_windows_desktop_bundle_with_icon_and_shortcut_scripts() {
        let temp = TempDir::new().expect("tempdir");
        let binary = temp.path().join("launcher-app.exe");
        let assets = temp.path().join("crates/launcher-app/assets");
        fs::create_dir_all(&assets).expect("create assets");
        fs::write(&binary, b"windows-pe").expect("write exe");
        fs::write(assets.join("app-icon.ico"), b"ico-bytes").expect("write ico");
        let dest = temp.path().join("dev-launcher-desktop.zip");

        package_windows_desktop_bundle(&binary, temp.path(), "0.2.0", &dest)
            .expect("package windows desktop bundle");

        let file = fs::File::open(&dest).expect("open zip");
        let mut archive = ZipArchive::new(file).expect("read zip");
        assert_eq!(archive.len(), 4);

        let names: Vec<String> = (0..archive.len())
            .map(|idx| {
                archive
                    .by_index(idx)
                    .expect("entry")
                    .name()
                    .expect("entry name")
                    .into_owned()
            })
            .collect();
        assert_eq!(
            names,
            vec![
                "launcher-app.exe",
                "app-icon.ico",
                "install.ps1",
                "uninstall.ps1"
            ]
        );

        let mut install_text = String::new();
        archive
            .by_name("install.ps1")
            .expect("install.ps1")
            .read_to_string(&mut install_text)
            .expect("read install.ps1");
        assert!(install_text.contains("v0.2.0"));
        assert!(install_text.contains("Dev Launcher.lnk"));
        assert!(install_text.contains("IconLocation"));
    }

    #[test]
    fn formats_setup_exe_filename_and_renders_nsis_script() {
        assert_eq!(
            setup_exe_filename("0.1.0", "x86_64-pc-windows-msvc"),
            Ok("Dev-Launcher-0.1.0-x86_64-setup.exe".to_owned())
        );
        assert_eq!(
            setup_exe_filename("0.1.0", "aarch64-pc-windows-msvc"),
            Ok("Dev-Launcher-0.1.0-arm64-setup.exe".to_owned())
        );

        let script = render_nsis_script("0.3.0", "setup.exe");
        assert!(script.contains("Unicode True"));
        assert!(script.contains("!include \"MUI2.nsh\""));
        assert!(script.contains("OutFile \"setup.exe\""));
        assert!(script.contains("InstallDir \"$LOCALAPPDATA\\Programs\\Dev Launcher\""));
        assert!(script.contains("RequestExecutionLevel user"));
        assert!(script.contains("\"DisplayVersion\" \"0.3.0\""));
        assert!(script.contains("CreateShortcut \"$DESKTOP\\Dev Launcher.lnk\""));
        assert!(script.contains("Section \"Uninstall\""));
        assert!(script.contains("DeleteRegKey HKCU"));
    }
}

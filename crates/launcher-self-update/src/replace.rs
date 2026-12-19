use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::SelfUpdateError;

pub trait BinaryReplacer {
    fn current_exe(&self) -> Result<PathBuf, SelfUpdateError>;
    fn replace_current_exe(&self, new_binary: &Path) -> Result<(), SelfUpdateError>;
}

pub trait BinaryInstaller {
    fn install_binary(&self, new_binary: &Path, dest: &Path) -> Result<(), SelfUpdateError>;
}

pub trait ProcessRestarter {
    fn spawn_restarted(&self, exe: &Path, args: &[OsString]) -> Result<(), SelfUpdateError>;
}

pub struct SystemBinaryReplacer;

impl BinaryReplacer for SystemBinaryReplacer {
    fn current_exe(&self) -> Result<PathBuf, SelfUpdateError> {
        std::env::current_exe().map_err(|source| SelfUpdateError::Io {
            path: PathBuf::from("<current_exe>"),
            source,
        })
    }

    fn replace_current_exe(&self, new_binary: &Path) -> Result<(), SelfUpdateError> {
        let exe = self.current_exe()?;
        verify_parent_writable(&exe)?;
        self_replace::self_replace(new_binary)
            .map_err(|err| SelfUpdateError::ReplaceFailed(err.to_string()))
    }
}

pub struct SystemBinaryInstaller;

impl BinaryInstaller for SystemBinaryInstaller {
    fn install_binary(&self, new_binary: &Path, dest: &Path) -> Result<(), SelfUpdateError> {
        ensure_parent_dir(dest)?;
        verify_parent_writable(dest)?;
        let temp_path = sibling_temp_path(dest);
        if let Err(err) = stage_binary_file(new_binary, &temp_path) {
            fs::remove_file(&temp_path).ok();
            return Err(err);
        }
        if let Err(err) = replace_file_atomically(&temp_path, dest) {
            fs::remove_file(&temp_path).ok();
            return Err(err);
        }
        Ok(())
    }
}

fn ensure_parent_dir(dest: &Path) -> Result<(), SelfUpdateError> {
    let Some(dir) = dest.parent().filter(|dir| !dir.as_os_str().is_empty()) else {
        return Ok(());
    };
    fs::create_dir_all(dir).map_err(|source| {
        if source.kind() == std::io::ErrorKind::PermissionDenied {
            SelfUpdateError::PermissionDenied {
                path: dir.to_path_buf(),
            }
        } else {
            SelfUpdateError::Io {
                path: dir.to_path_buf(),
                source,
            }
        }
    })
}

fn sibling_temp_path(dest: &Path) -> PathBuf {
    let parent = dest.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!(".dev-launcher-install-{}.tmp", std::process::id()))
}

fn stage_binary_file(source: &Path, temp_path: &Path) -> Result<(), SelfUpdateError> {
    fs::copy(source, temp_path).map_err(|err| SelfUpdateError::ReplaceFailed(err.to_string()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o755);
        fs::set_permissions(temp_path, perms).map_err(|source| SelfUpdateError::Io {
            path: temp_path.to_path_buf(),
            source,
        })?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace_file_atomically(temp_path: &Path, dest: &Path) -> Result<(), SelfUpdateError> {
    fs::rename(temp_path, dest).map_err(|err| SelfUpdateError::ReplaceFailed(err.to_string()))
}

#[cfg(windows)]
fn replace_file_atomically(temp_path: &Path, dest: &Path) -> Result<(), SelfUpdateError> {
    let backup = dest.with_extension("old");
    if backup.exists() {
        fs::remove_file(&backup).ok();
    }
    let moved_existing = if dest.exists() {
        fs::rename(dest, &backup).map_err(|err| SelfUpdateError::ReplaceFailed(err.to_string()))?;
        true
    } else {
        false
    };
    if let Err(err) = fs::rename(temp_path, dest) {
        if moved_existing {
            fs::rename(&backup, dest).ok();
        }
        return Err(SelfUpdateError::ReplaceFailed(err.to_string()));
    }
    if moved_existing {
        fs::remove_file(&backup).ok();
    }
    Ok(())
}

fn verify_parent_writable(exe_path: &Path) -> Result<(), SelfUpdateError> {
    let Some(parent) = exe_path.parent() else {
        return Ok(());
    };
    let probe = parent.join(format!(".dev-launcher-write-probe-{}", std::process::id()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            fs::remove_file(&probe).ok();
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
            Err(SelfUpdateError::PermissionDenied {
                path: parent.to_path_buf(),
            })
        }
        Err(_) => Ok(()),
    }
}

pub struct SystemProcessRestarter;

impl ProcessRestarter for SystemProcessRestarter {
    fn spawn_restarted(&self, exe: &Path, args: &[OsString]) -> Result<(), SelfUpdateError> {
        Command::new(exe)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|err| SelfUpdateError::RestartFailed(err.to_string()))
    }
}

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::SelfUpdateError;

pub trait BinaryReplacer {
    fn current_exe(&self) -> Result<PathBuf, SelfUpdateError>;
    fn replace_current_exe(&self, new_binary: &Path) -> Result<(), SelfUpdateError>;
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

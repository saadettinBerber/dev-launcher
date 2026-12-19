use std::io::Write;

use launcher_catalog::RemoteCommitLookup;
use launcher_installer::{CommandRunner, PrerequisiteChecker, SystemPrerequisiteChecker};
use launcher_platform::{SystemBaseDirs, check_prerequisites};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrereqInfo {
    pub name: String,
    pub available: bool,
    pub path: Option<String>,
    pub version: Option<String>,
}

pub trait PrerequisiteProbe: PrerequisiteChecker {
    fn probe(&self, names: &[&str]) -> Vec<PrereqInfo>;
    fn as_checker(&self) -> &dyn PrerequisiteChecker;
}

pub struct SystemPrerequisiteProbe;

impl PrerequisiteChecker for SystemPrerequisiteProbe {
    fn is_available(&self, name: &str) -> bool {
        SystemPrerequisiteChecker.is_available(name)
    }
}

impl PrerequisiteProbe for SystemPrerequisiteProbe {
    fn probe(&self, names: &[&str]) -> Vec<PrereqInfo> {
        check_prerequisites(names)
            .into_iter()
            .map(|status| PrereqInfo {
                name: status.name().to_owned(),
                available: status.is_available(),
                path: status
                    .resolved_path()
                    .map(|path| path.display().to_string()),
                version: status.version().map(str::to_owned),
            })
            .collect()
    }

    fn as_checker(&self) -> &dyn PrerequisiteChecker {
        self
    }
}

pub struct CliEnv<'a> {
    pub base_dirs: Option<SystemBaseDirs>,
    pub runner: &'a dyn CommandRunner,
    pub lookup: &'a dyn RemoteCommitLookup,
    pub prereqs: &'a dyn PrerequisiteProbe,
    pub stdout: &'a mut dyn Write,
    pub stderr: &'a mut dyn Write,
}

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use launcher_catalog::{InstalledRecord, InstalledState, ToolKind, ToolSpec};
use launcher_platform::{LauncherPaths, check_prerequisites, sync_directory_link};

use crate::error::InstallError;
use crate::git::sync_repository_cancellable;
use crate::runner::{CommandRunner, CommandSpec, run_checked_cancellable};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallResult {
    tool_id: String,
    commit_sha: String,
    install_path: Option<PathBuf>,
}

impl InstallResult {
    pub fn tool_id(&self) -> &str {
        &self.tool_id
    }

    pub fn commit_sha(&self) -> &str {
        &self.commit_sha
    }

    pub fn install_path(&self) -> Option<&Path> {
        self.install_path.as_deref()
    }
}

pub trait PrerequisiteChecker {
    fn is_available(&self, name: &str) -> bool;
}

pub struct SystemPrerequisiteChecker;

impl PrerequisiteChecker for SystemPrerequisiteChecker {
    fn is_available(&self, name: &str) -> bool {
        check_prerequisites(&[name])
            .into_iter()
            .next()
            .is_some_and(|status| status.is_available())
    }
}

pub struct Installer<'a> {
    paths: &'a LauncherPaths,
    runner: &'a dyn CommandRunner,
    prereqs: &'a dyn PrerequisiteChecker,
}

impl<'a> Installer<'a> {
    pub fn new(
        paths: &'a LauncherPaths,
        runner: &'a dyn CommandRunner,
        prereqs: &'a dyn PrerequisiteChecker,
    ) -> Self {
        Self {
            paths,
            runner,
            prereqs,
        }
    }

    pub fn install_tool(
        &self,
        spec: &ToolSpec,
        state: &mut InstalledState,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<InstallResult, InstallError> {
        let never_cancel = AtomicBool::new(false);
        self.install_tool_cancellable(spec, state, &never_cancel, None, on_log)
    }

    pub fn install_tool_cancellable(
        &self,
        spec: &ToolSpec,
        state: &mut InstalledState,
        cancel: &AtomicBool,
        clean_target_override: Option<bool>,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<InstallResult, InstallError> {
        let repo_url = spec.github_https_url();
        self.install_tool_from_url_cancellable(
            spec,
            &repo_url,
            state,
            cancel,
            clean_target_override,
            on_log,
        )
    }

    pub fn install_tool_from_url(
        &self,
        spec: &ToolSpec,
        repo_url: &str,
        state: &mut InstalledState,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<InstallResult, InstallError> {
        let never_cancel = AtomicBool::new(false);
        self.install_tool_from_url_cancellable(spec, repo_url, state, &never_cancel, None, on_log)
    }

    pub fn install_tool_from_url_cancellable(
        &self,
        spec: &ToolSpec,
        repo_url: &str,
        state: &mut InstalledState,
        cancel: &AtomicBool,
        clean_target_override: Option<bool>,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<InstallResult, InstallError> {
        self.ensure_prerequisites(spec)?;

        let source_dir = self.paths.tool_source_dir(spec.id());
        let commit_sha = sync_repository_cancellable(
            repo_url,
            spec.branch(),
            &source_dir,
            self.runner,
            cancel,
            spec.id(),
            on_log,
        )?;

        let install_path = match spec.kind() {
            ToolKind::CargoBin => {
                self.install_cargo_bin(spec, &source_dir, cancel, clean_target_override, on_log)?
            }
            ToolKind::KnowledgeRepo => self.install_knowledge_repo(spec, &source_dir, on_log)?,
            ToolKind::ScriptTool => self.install_script_tool(spec, &source_dir, cancel, on_log)?,
        };

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        state.record(
            spec.id(),
            InstalledRecord::new(commit_sha.clone(), timestamp, install_path.clone()),
        );

        Ok(InstallResult {
            tool_id: spec.id().to_owned(),
            commit_sha,
            install_path,
        })
    }

    fn ensure_prerequisites(&self, spec: &ToolSpec) -> Result<(), InstallError> {
        let mut required: Vec<&str> = vec!["git"];
        match spec.kind() {
            ToolKind::CargoBin => required.push("cargo"),
            ToolKind::ScriptTool => {
                for name in spec.requires() {
                    required.push(name.as_str());
                }
            }
            ToolKind::KnowledgeRepo => {}
        }

        for name in required {
            if !self.prereqs.is_available(name) {
                return Err(InstallError::MissingPrerequisite {
                    tool_id: spec.id().to_owned(),
                    name: name.to_owned(),
                });
            }
        }
        Ok(())
    }

    fn install_cargo_bin(
        &self,
        spec: &ToolSpec,
        source_dir: &Path,
        cancel: &AtomicBool,
        clean_target_override: Option<bool>,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<Option<PathBuf>, InstallError> {
        let crate_dir = match spec.crate_path() {
            Some(sub) => source_dir.join(sub),
            None => source_dir.to_path_buf(),
        };

        let crate_path_str = crate_dir.to_string_lossy().into_owned();
        on_log(&format!(
            "Building and installing {} from {crate_path_str}",
            spec.id()
        ));
        let install_cmd = CommandSpec::new("cargo")
            .args(["install", "--path", &crate_path_str, "--locked", "--force"])
            .cwd(source_dir);
        run_checked_cancellable(self.runner, &install_cmd, cancel, spec.id(), on_log)?;

        if let Some((program, rest)) = spec.post_install().split_first() {
            on_log(&format!("Running post-install for {}", spec.id()));
            let post_cmd = CommandSpec::new(program).args(rest).cwd(source_dir);
            run_checked_cancellable(self.runner, &post_cmd, cancel, spec.id(), on_log)?;
        }

        let should_clean = clean_target_override.unwrap_or_else(|| spec.clean_target());
        if should_clean {
            on_log(&format!("Cleaning build artifacts for {}", spec.id()));
            let clean_cmd = CommandSpec::new("cargo").arg("clean").cwd(source_dir);
            run_checked_cancellable(self.runner, &clean_cmd, cancel, spec.id(), on_log)?;
        }

        let binary_name = spec.binary().unwrap_or(spec.id());
        let installed_binary = if cfg!(target_os = "windows") && !binary_name.ends_with(".exe") {
            self.paths.bin_dir().join(format!("{binary_name}.exe"))
        } else {
            self.paths.bin_dir().join(binary_name)
        };
        Ok(Some(installed_binary))
    }

    fn install_knowledge_repo(
        &self,
        spec: &ToolSpec,
        source_dir: &Path,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<Option<PathBuf>, InstallError> {
        let target = match spec.link_subpath() {
            Some(sub) => source_dir.join(sub),
            None => source_dir.to_path_buf(),
        };
        if !target.exists() {
            return Err(InstallError::MissingLinkSource(target));
        }

        let link_path = self.paths.knowledge_link_path(spec.id());
        on_log(&format!(
            "Linking {} -> {}",
            link_path.display(),
            target.display()
        ));
        sync_directory_link(&target, &link_path)?;
        Ok(Some(link_path))
    }

    fn install_script_tool(
        &self,
        spec: &ToolSpec,
        source_dir: &Path,
        cancel: &AtomicBool,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<Option<PathBuf>, InstallError> {
        let mjs_script = source_dir.join("scripts").join("reinstall.mjs");
        let sh_script = source_dir.join("scripts").join("reinstall.sh");

        if mjs_script.is_file() {
            on_log(&format!("Running scripts/reinstall.mjs for {}", spec.id()));
            let cmd = CommandSpec::new("node")
                .args(["scripts/reinstall.mjs"])
                .cwd(source_dir);
            run_checked_cancellable(self.runner, &cmd, cancel, spec.id(), on_log)?;
        } else if cfg!(unix) && sh_script.is_file() {
            on_log(&format!("Running scripts/reinstall.sh for {}", spec.id()));
            let cmd = CommandSpec::new("sh")
                .args(["scripts/reinstall.sh"])
                .cwd(source_dir);
            run_checked_cancellable(self.runner, &cmd, cancel, spec.id(), on_log)?;
        } else {
            on_log(&format!(
                "No reinstall script found for {}; repository synced",
                spec.id()
            ));
        }

        Ok(Some(source_dir.to_path_buf()))
    }
}

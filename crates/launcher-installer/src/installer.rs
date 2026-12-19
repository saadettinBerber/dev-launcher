use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use launcher_catalog::{InstalledRecord, InstalledState, ToolKind, ToolSpec};
use launcher_platform::{
    LauncherPaths, check_prerequisites, is_path_inside, remove_directory_link,
    resolve_symlink_target, sync_directory_link,
};

use crate::error::InstallError;
use crate::git::{
    ExternalRepoSyncSpec, SyncContext, sync_external_repository_cancellable,
    sync_repository_cancellable,
};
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
        let repo_url = spec.git_url();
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

        let source_dir = self.safe_source_dir(spec.id())?;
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
            ToolKind::CustomCommand => {
                self.install_custom_command(spec, &source_dir, cancel, on_log)?
            }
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

    pub fn update_external_tool_cancellable(
        &self,
        spec: &ToolSpec,
        external_path: &Path,
        cancel: &AtomicBool,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<InstallResult, InstallError> {
        let repo_url = spec.git_url();
        self.update_external_tool_from_url_cancellable(
            spec,
            &repo_url,
            external_path,
            cancel,
            on_log,
        )
    }

    pub fn update_external_tool_from_url_cancellable(
        &self,
        spec: &ToolSpec,
        repo_url: &str,
        external_path: &Path,
        cancel: &AtomicBool,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<InstallResult, InstallError> {
        self.ensure_prerequisites(spec)?;

        let sync_spec = ExternalRepoSyncSpec {
            repo_url,
            branch: spec.branch(),
            external_path,
        };
        let mut sync_ctx = SyncContext {
            runner: self.runner,
            cancel,
            tool_id: spec.id(),
            on_log,
        };
        let (repo_root, commit_sha) =
            sync_external_repository_cancellable(&sync_spec, &mut sync_ctx)?;

        let install_path = match spec.kind() {
            ToolKind::CargoBin => {
                self.install_cargo_bin(spec, &repo_root, cancel, Some(false), sync_ctx.on_log)?
            }
            ToolKind::KnowledgeRepo => Some(external_path.to_path_buf()),
            ToolKind::ScriptTool => {
                self.install_script_tool(spec, &repo_root, cancel, sync_ctx.on_log)?
            }
            ToolKind::CustomCommand => {
                self.install_custom_command(spec, &repo_root, cancel, sync_ctx.on_log)?
            }
        };

        Ok(InstallResult {
            tool_id: spec.id().to_owned(),
            commit_sha,
            install_path,
        })
    }

    pub fn uninstall_tool(
        &self,
        spec: &ToolSpec,
        state: &mut InstalledState,
        remove_source: bool,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<(), InstallError> {
        let source_dir = self.safe_source_dir(spec.id())?;

        if spec.kind() == ToolKind::KnowledgeRepo {
            let link_path = self.paths.knowledge_link_path(spec.id());
            remove_managed_knowledge_link(&link_path, self.paths.sources_dir(), on_log)?;
        }

        if remove_source && source_dir.exists() {
            on_log(&format!(
                "Removing source directory {}",
                source_dir.display()
            ));
            fs::remove_dir_all(&source_dir).map_err(|source| InstallError::Io {
                path: source_dir,
                source,
            })?;
        }

        state.remove(spec.id());
        Ok(())
    }

    fn safe_source_dir(&self, tool_id: &str) -> Result<PathBuf, InstallError> {
        let candidate = self.paths.tool_source_dir(tool_id);
        let parent_ok = candidate.parent() == Some(self.paths.sources_dir());
        let file_name_ok = candidate
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| !name.is_empty() && name != "." && name != "..");
        if !parent_ok || !file_name_ok {
            return Err(InstallError::UnsafeToolId(tool_id.to_owned()));
        }
        Ok(candidate)
    }

    fn ensure_prerequisites(&self, spec: &ToolSpec) -> Result<(), InstallError> {
        for name in spec.effective_prerequisites() {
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

        Ok(Some(
            self.installed_binary_path(spec.binary().unwrap_or(spec.id())),
        ))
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

    fn install_custom_command(
        &self,
        spec: &ToolSpec,
        source_dir: &Path,
        cancel: &AtomicBool,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<Option<PathBuf>, InstallError> {
        let work_dir = resolve_working_dir(spec.id(), source_dir, spec.working_dir())?;
        let raw_command = spec.install_command().unwrap_or("").trim();
        if raw_command.is_empty() {
            return Err(InstallError::MissingInstallCommand {
                tool_id: spec.id().to_owned(),
            });
        }

        on_log(&format!(
            "Running custom command for {} in {}",
            spec.id(),
            work_dir.display()
        ));
        let cmd = CommandSpec::shell(raw_command).cwd(&work_dir);
        run_checked_cancellable(self.runner, &cmd, cancel, spec.id(), on_log)?;

        if let Some((program, rest)) = spec.post_install().split_first() {
            on_log(&format!("Running post-install for {}", spec.id()));
            let post_cmd = CommandSpec::new(program).args(rest).cwd(&work_dir);
            run_checked_cancellable(self.runner, &post_cmd, cancel, spec.id(), on_log)?;
        }

        let install_path = spec
            .binary()
            .map(|name| self.installed_binary_path(name))
            .unwrap_or_else(|| source_dir.to_path_buf());
        Ok(Some(install_path))
    }

    fn installed_binary_path(&self, binary_name: &str) -> PathBuf {
        if cfg!(target_os = "windows") && !binary_name.ends_with(".exe") {
            self.paths.bin_dir().join(format!("{binary_name}.exe"))
        } else {
            self.paths.bin_dir().join(binary_name)
        }
    }
}

fn remove_managed_knowledge_link(
    link_path: &Path,
    sources_dir: &Path,
    on_log: &mut dyn FnMut(&str),
) -> Result<(), InstallError> {
    let metadata = match fs::symlink_metadata(link_path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(InstallError::Io {
                path: link_path.to_path_buf(),
                source,
            });
        }
    };

    if metadata.file_type().is_symlink() {
        let is_managed = resolve_symlink_target(link_path)
            .is_some_and(|target| is_path_inside(&target, sources_dir));
        if !is_managed {
            on_log(&format!(
                "Skipping removal of external link {}",
                link_path.display()
            ));
            return Ok(());
        }
    }

    if remove_directory_link(link_path)? {
        on_log(&format!("Removed link {}", link_path.display()));
    }
    Ok(())
}

fn resolve_working_dir(
    tool_id: &str,
    source_dir: &Path,
    working_dir: Option<&str>,
) -> Result<PathBuf, InstallError> {
    let Some(raw) = working_dir.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(source_dir.to_path_buf());
    };
    let rel = Path::new(raw);
    if rel.is_absolute() {
        return Err(InstallError::InvalidWorkingDir {
            tool_id: tool_id.to_owned(),
            path: raw.to_owned(),
        });
    }
    for component in rel.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(InstallError::InvalidWorkingDir {
                    tool_id: tool_id.to_owned(),
                    path: raw.to_owned(),
                });
            }
        }
    }

    let resolved = source_dir.join(rel);
    if !resolved.is_dir() {
        return Err(InstallError::MissingWorkingDir {
            tool_id: tool_id.to_owned(),
            path: resolved,
        });
    }
    Ok(resolved)
}

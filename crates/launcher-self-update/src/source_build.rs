use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use launcher_installer::{
    CommandRunner, CommandSpec, InstallError, PrerequisiteChecker, RepoSyncSpec, RunContext,
    SyncContext, run_command_checked, sync_repository_guarded,
};
use launcher_platform::LauncherPaths;

use crate::config::{PlatformTarget, SELF_TOOL_ID, SelfUpdateConfig, UpdateComponent};
use crate::error::SelfUpdateError;

pub struct SourceBuildRequest<'a> {
    pub paths: &'a LauncherPaths,
    pub config: &'a SelfUpdateConfig,
    pub runner: &'a dyn CommandRunner,
    pub prereqs: &'a dyn PrerequisiteChecker,
    pub cancel: &'a AtomicBool,
}

pub fn build_from_source(
    request: &SourceBuildRequest<'_>,
    on_log: &mut dyn FnMut(&str),
) -> Result<PathBuf, SelfUpdateError> {
    verify_source_prerequisites(request.prereqs)?;
    let source_dir = request.paths.tool_source_dir(SELF_TOOL_ID);
    let repo_spec = RepoSyncSpec {
        repo_url: &request.config.git_url,
        branch: &request.config.branch,
        dest_dir: &source_dir,
    };
    let mut sync_ctx = SyncContext {
        runner: request.runner,
        cancel: request.cancel,
        tool_id: SELF_TOOL_ID,
        on_log,
    };
    sync_repository_guarded(&repo_spec, &mut sync_ctx).map_err(map_install_error)?;
    run_release_build(&source_dir, request, on_log)?;
    locate_built_binary(&source_dir, request.config.component, request.config.target)
}

fn verify_source_prerequisites(prereqs: &dyn PrerequisiteChecker) -> Result<(), SelfUpdateError> {
    for tool in ["git", "cargo"] {
        if !prereqs.is_available(tool) {
            return Err(SelfUpdateError::MissingPrerequisite(tool.to_owned()));
        }
    }
    Ok(())
}

fn run_release_build(
    source_dir: &Path,
    request: &SourceBuildRequest<'_>,
    on_log: &mut dyn FnMut(&str),
) -> Result<(), SelfUpdateError> {
    let comp = request.config.component;
    on_log(&format!(
        "{} release sürümü derleniyor…",
        comp.display_name()
    ));
    let args = ["build", "--release", "--locked", "-p", comp.cargo_package()];
    let spec = CommandSpec::new("cargo").args(args).cwd(source_dir);
    let mut ctx = RunContext {
        runner: request.runner,
        cancel: request.cancel,
        tool_id: SELF_TOOL_ID,
        on_log,
    };
    run_command_checked(&spec, &mut ctx)
        .map(|_| ())
        .map_err(map_install_error)
}

fn locate_built_binary(
    source_dir: &Path,
    component: UpdateComponent,
    target: Option<PlatformTarget>,
) -> Result<PathBuf, SelfUpdateError> {
    let filename = target.map_or(component.binary_basename(), |t| {
        component.binary_filename(t)
    });
    let binary_path = source_dir.join("target").join("release").join(filename);
    if !binary_path.is_file() {
        return Err(SelfUpdateError::BinaryNotFound(
            binary_path.display().to_string(),
        ));
    }
    Ok(binary_path)
}

pub fn clean_source_target(
    request: &SourceBuildRequest<'_>,
    on_log: &mut dyn FnMut(&str),
) -> Option<String> {
    if !request.config.clean_target {
        return None;
    }
    let source_dir = request.paths.tool_source_dir(SELF_TOOL_ID);
    on_log("Derleme sonrası target/ klasörü temizleniyor…");
    let spec = CommandSpec::new("cargo").arg("clean").cwd(&source_dir);
    match request.runner.run(&spec, on_log) {
        Ok(output) if output.success => None,
        Ok(output) => Some(format!(
            "target/ temizliği tamamlanamadı: {}",
            output.failure_details()
        )),
        Err(err) => Some(format!("target/ temizliği tamamlanamadı: {err}")),
    }
}

fn map_install_error(err: InstallError) -> SelfUpdateError {
    match err {
        InstallError::Cancelled { .. } => SelfUpdateError::Cancelled,
        other => SelfUpdateError::Install(other),
    }
}

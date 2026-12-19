use std::sync::atomic::AtomicBool;

use launcher_catalog::{
    CatalogError, ExternalVersionState, GitLocalCommitLookup, ToolStatus,
    evaluate_tool_status_with_external_and_local, short_sha,
};
use launcher_installer::{InstallError, Installer, LauncherWorkspace};
use serde::Serialize;

use crate::cli::{InstallArgs, UninstallArgs, UpdateArgs};
use crate::env::CliEnv;
use crate::error::CliError;
use crate::output::{log_to_stderr, write_json_success};

#[derive(Debug, Serialize)]
pub(crate) struct InstallOutcomeDto {
    pub id: String,
    pub status: &'static str,
    pub commit_sha: String,
    pub install_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct UpdateAllItemDto {
    pub id: String,
    pub status: &'static str,
    pub commit_sha: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct UninstallOutcomeDto {
    pub id: String,
    pub removed_source: bool,
}

pub(crate) fn run_install(
    workspace: &mut LauncherWorkspace,
    args: &InstallArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    let spec = workspace
        .catalog()
        .find(&args.id)
        .cloned()
        .ok_or_else(|| CatalogError::ToolNotFound(args.id.clone()))?;

    let clean_override = resolve_clean_override(workspace, args.no_clean_target);
    let paths = workspace.paths().clone();
    let cancel = AtomicBool::new(false);
    let result = {
        let installer = Installer::new(&paths, env.runner, env.prereqs.as_checker());
        installer.install_tool_cancellable(
            &spec,
            workspace.installed_mut(),
            &cancel,
            clean_override,
            &mut |line| log_to_stderr(env.stderr, spec.id(), line),
        )?
    };
    workspace.save_installed()?;

    let dto = InstallOutcomeDto {
        id: result.tool_id().to_owned(),
        status: "installed",
        commit_sha: result.commit_sha().to_owned(),
        install_path: result.install_path().map(|p| p.display().to_string()),
    };

    if json {
        write_json_success(env.stdout, "install", &dto).map_err(io_err)?;
    } else {
        writeln!(
            env.stdout,
            "Installed {} ({})",
            dto.id,
            short_sha(&dto.commit_sha)
        )
        .map_err(io_err)?;
    }
    Ok(())
}

pub(crate) fn run_update(
    workspace: &mut LauncherWorkspace,
    args: &UpdateArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    if args.all {
        return run_update_all(workspace, args.no_clean_target, json, env);
    }

    let tool_id = args
        .id
        .as_deref()
        .ok_or_else(|| CliError::InvalidArgument {
            message: "specify a tool id or --all".to_owned(),
            hint: None,
        })?;
    let spec = workspace
        .catalog()
        .find(tool_id)
        .cloned()
        .ok_or_else(|| CatalogError::ToolNotFound(tool_id.to_owned()))?;

    let external = workspace.detect_external_tool(&spec);
    let status = evaluate_tool_status_with_external_and_local(
        &spec,
        workspace.installed(),
        external.as_ref(),
        env.lookup,
        &GitLocalCommitLookup,
    );
    match status {
        ToolStatus::NotInstalled => Err(CliError::ToolNotInstalled(tool_id.to_owned())),
        ToolStatus::External { path, version, .. } => match version {
            ExternalVersionState::Unknown => {
                let dto = InstallOutcomeDto {
                    id: spec.id().to_owned(),
                    status: "external_skipped",
                    commit_sha: String::new(),
                    install_path: Some(path.display().to_string()),
                };
                if json {
                    write_json_success(env.stdout, "update", &dto).map_err(io_err)?;
                } else {
                    writeln!(
                        env.stdout,
                        "Skipping {}: externally managed ({})",
                        dto.id,
                        path.display()
                    )
                    .map_err(io_err)?;
                }
                Ok(())
            }
            ExternalVersionState::UpToDate { local_sha } => {
                let dto = InstallOutcomeDto {
                    id: spec.id().to_owned(),
                    status: "up_to_date",
                    commit_sha: local_sha,
                    install_path: Some(path.display().to_string()),
                };
                if json {
                    write_json_success(env.stdout, "update", &dto).map_err(io_err)?;
                } else {
                    writeln!(
                        env.stdout,
                        "{} is already up to date ({})",
                        dto.id,
                        short_sha(&dto.commit_sha)
                    )
                    .map_err(io_err)?;
                }
                Ok(())
            }
            ExternalVersionState::CheckFailed { reason, .. } => {
                Err(CatalogError::RemoteLookupFailed {
                    repo: spec.git_url(),
                    message: reason,
                }
                .into())
            }
            ExternalVersionState::UpdateAvailable { .. } => {
                let paths = workspace.paths().clone();
                let cancel = AtomicBool::new(false);
                let result = {
                    let installer = Installer::new(&paths, env.runner, env.prereqs.as_checker());
                    installer.update_external_tool_cancellable(
                        &spec,
                        &path,
                        &cancel,
                        &mut |line| log_to_stderr(env.stderr, spec.id(), line),
                    )?
                };
                let dto = InstallOutcomeDto {
                    id: result.tool_id().to_owned(),
                    status: "updated",
                    commit_sha: result.commit_sha().to_owned(),
                    install_path: result.install_path().map(|p| p.display().to_string()),
                };
                if json {
                    write_json_success(env.stdout, "update", &dto).map_err(io_err)?;
                } else {
                    writeln!(
                        env.stdout,
                        "Updated {} ({})",
                        dto.id,
                        short_sha(&dto.commit_sha)
                    )
                    .map_err(io_err)?;
                }
                Ok(())
            }
        },
        ToolStatus::UpToDate { commit_sha } => {
            let dto = InstallOutcomeDto {
                id: spec.id().to_owned(),
                status: "up_to_date",
                commit_sha,
                install_path: workspace
                    .installed()
                    .get(tool_id)
                    .and_then(|r| r.install_path())
                    .map(|p| p.display().to_string()),
            };
            if json {
                write_json_success(env.stdout, "update", &dto).map_err(io_err)?;
            } else {
                writeln!(
                    env.stdout,
                    "{} is already up to date ({})",
                    dto.id,
                    short_sha(&dto.commit_sha)
                )
                .map_err(io_err)?;
            }
            Ok(())
        }
        ToolStatus::CheckFailed { reason, .. } => Err(CatalogError::RemoteLookupFailed {
            repo: spec.git_url(),
            message: reason,
        }
        .into()),
        ToolStatus::UpdateAvailable { .. } => {
            let clean_override = resolve_clean_override(workspace, args.no_clean_target);
            let paths = workspace.paths().clone();
            let cancel = AtomicBool::new(false);
            let result = {
                let installer = Installer::new(&paths, env.runner, env.prereqs.as_checker());
                installer.install_tool_cancellable(
                    &spec,
                    workspace.installed_mut(),
                    &cancel,
                    clean_override,
                    &mut |line| log_to_stderr(env.stderr, spec.id(), line),
                )?
            };
            workspace.save_installed()?;

            let dto = InstallOutcomeDto {
                id: result.tool_id().to_owned(),
                status: "updated",
                commit_sha: result.commit_sha().to_owned(),
                install_path: result.install_path().map(|p| p.display().to_string()),
            };
            if json {
                write_json_success(env.stdout, "update", &dto).map_err(io_err)?;
            } else {
                writeln!(
                    env.stdout,
                    "Updated {} ({})",
                    dto.id,
                    short_sha(&dto.commit_sha)
                )
                .map_err(io_err)?;
            }
            Ok(())
        }
    }
}

fn run_update_all(
    workspace: &mut LauncherWorkspace,
    no_clean_target: bool,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    let target_specs: Vec<_> = workspace
        .catalog()
        .tools()
        .iter()
        .filter(|spec| {
            workspace.installed().get(spec.id()).is_some()
                || workspace.detect_external_tool(spec).is_some()
        })
        .cloned()
        .collect();

    let clean_override = resolve_clean_override(workspace, no_clean_target);
    let mut items = Vec::new();
    let mut failed_count = 0usize;
    let mut missing_prereq_failures = 0usize;

    for spec in target_specs {
        let external = workspace.detect_external_tool(&spec);
        let status = evaluate_tool_status_with_external_and_local(
            &spec,
            workspace.installed(),
            external.as_ref(),
            env.lookup,
            &GitLocalCommitLookup,
        );
        match status {
            ToolStatus::External { path, version, .. } => match version {
                ExternalVersionState::Unknown => {
                    items.push(UpdateAllItemDto {
                        id: spec.id().to_owned(),
                        status: "external_skipped",
                        commit_sha: None,
                        error: Some(format!("externally managed ({})", path.display())),
                    });
                }
                ExternalVersionState::UpToDate { local_sha } => {
                    items.push(UpdateAllItemDto {
                        id: spec.id().to_owned(),
                        status: "up_to_date",
                        commit_sha: Some(local_sha),
                        error: None,
                    });
                }
                ExternalVersionState::CheckFailed { reason, .. } => {
                    failed_count += 1;
                    items.push(UpdateAllItemDto {
                        id: spec.id().to_owned(),
                        status: "check_failed",
                        commit_sha: None,
                        error: Some(reason),
                    });
                }
                ExternalVersionState::UpdateAvailable { .. } => {
                    let paths = workspace.paths().clone();
                    let cancel = AtomicBool::new(false);
                    let result = {
                        let installer =
                            Installer::new(&paths, env.runner, env.prereqs.as_checker());
                        installer.update_external_tool_cancellable(
                            &spec,
                            &path,
                            &cancel,
                            &mut |line| log_to_stderr(env.stderr, spec.id(), line),
                        )
                    };
                    match result {
                        Ok(done) => {
                            items.push(UpdateAllItemDto {
                                id: done.tool_id().to_owned(),
                                status: "updated",
                                commit_sha: Some(done.commit_sha().to_owned()),
                                error: None,
                            });
                        }
                        Err(err) => {
                            failed_count += 1;
                            if matches!(err, InstallError::MissingPrerequisite { .. }) {
                                missing_prereq_failures += 1;
                            }
                            items.push(UpdateAllItemDto {
                                id: spec.id().to_owned(),
                                status: "failed",
                                commit_sha: None,
                                error: Some(err.to_string()),
                            });
                        }
                    }
                }
            },
            ToolStatus::UpToDate { commit_sha } => {
                items.push(UpdateAllItemDto {
                    id: spec.id().to_owned(),
                    status: "up_to_date",
                    commit_sha: Some(commit_sha),
                    error: None,
                });
            }
            ToolStatus::CheckFailed { reason, .. } => {
                failed_count += 1;
                items.push(UpdateAllItemDto {
                    id: spec.id().to_owned(),
                    status: "check_failed",
                    commit_sha: None,
                    error: Some(reason),
                });
            }
            ToolStatus::UpdateAvailable { .. } | ToolStatus::NotInstalled => {
                let paths = workspace.paths().clone();
                let cancel = AtomicBool::new(false);
                let result = {
                    let installer = Installer::new(&paths, env.runner, env.prereqs.as_checker());
                    installer.install_tool_cancellable(
                        &spec,
                        workspace.installed_mut(),
                        &cancel,
                        clean_override,
                        &mut |line| log_to_stderr(env.stderr, spec.id(), line),
                    )
                };
                match result {
                    Ok(done) => {
                        workspace.save_installed()?;
                        items.push(UpdateAllItemDto {
                            id: done.tool_id().to_owned(),
                            status: "updated",
                            commit_sha: Some(done.commit_sha().to_owned()),
                            error: None,
                        });
                    }
                    Err(err) => {
                        failed_count += 1;
                        if matches!(err, InstallError::MissingPrerequisite { .. }) {
                            missing_prereq_failures += 1;
                        }
                        items.push(UpdateAllItemDto {
                            id: spec.id().to_owned(),
                            status: "failed",
                            commit_sha: None,
                            error: Some(err.to_string()),
                        });
                    }
                }
            }
        }
    }

    if failed_count > 0 {
        let details = serde_json::to_value(&items).unwrap_or(serde_json::Value::Null);
        return Err(CliError::PartialUpdateFailure {
            summary: format!("{failed_count} tool update(s) failed"),
            all_missing_prereq: missing_prereq_failures == failed_count,
            details,
        });
    }

    if json {
        write_json_success(env.stdout, "update", &items).map_err(io_err)?;
    } else if items.is_empty() {
        writeln!(env.stdout, "No installed tools to update.").map_err(io_err)?;
    } else {
        for item in &items {
            let sha = item
                .commit_sha
                .as_deref()
                .map(short_sha)
                .unwrap_or_else(|| "-".to_owned());
            writeln!(env.stdout, "{:<24} {:<12} {sha}", item.id, item.status).map_err(io_err)?;
        }
    }
    Ok(())
}

pub(crate) fn run_uninstall(
    workspace: &mut LauncherWorkspace,
    args: &UninstallArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    let spec = workspace
        .catalog()
        .find(&args.id)
        .cloned()
        .ok_or_else(|| CatalogError::ToolNotFound(args.id.clone()))?;

    let paths = workspace.paths().clone();
    {
        let installer = Installer::new(&paths, env.runner, env.prereqs.as_checker());
        installer.uninstall_tool(
            &spec,
            workspace.installed_mut(),
            args.remove_source,
            &mut |line| log_to_stderr(env.stderr, spec.id(), line),
        )?;
    }
    workspace.save_installed()?;

    let dto = UninstallOutcomeDto {
        id: spec.id().to_owned(),
        removed_source: args.remove_source,
    };
    if json {
        write_json_success(env.stdout, "uninstall", &dto).map_err(io_err)?;
    } else {
        writeln!(env.stdout, "Uninstalled {}", dto.id).map_err(io_err)?;
    }
    Ok(())
}

fn resolve_clean_override(workspace: &LauncherWorkspace, no_clean_target: bool) -> Option<bool> {
    if no_clean_target || !workspace.settings().clean_target_after_build() {
        Some(false)
    } else {
        None
    }
}

fn io_err(source: std::io::Error) -> CliError {
    CliError::Platform(launcher_platform::PlatformError::Io {
        path: std::path::PathBuf::from("stdout"),
        source,
    })
}

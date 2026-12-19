use launcher_catalog::{
    CORE_PREREQUISITES, CatalogError, ExternalSource, ExternalVersionState, GitLocalCommitLookup,
    ToolOrigin, ToolSpec, ToolStatus, collect_prerequisite_names,
    evaluate_tool_status_with_external_and_local, redact_url_credentials, short_sha,
};
use launcher_installer::LauncherWorkspace;
use serde::Serialize;

use crate::cli::{CliFilter, ListArgs, ShowArgs, StatusArgs};
use crate::env::{CliEnv, PrereqInfo};
use crate::error::CliError;
use crate::output::write_json_success;

#[derive(Debug, Serialize)]
pub(crate) struct ToolSummaryDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub repo: String,
    pub git_url: String,
    pub branch: String,
    pub kind: String,
    pub origin: String,
    pub installed: bool,
    pub installed_sha: Option<String>,
    pub remote_sha: Option<String>,
    pub update_available: Option<bool>,
    pub auto_update: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_source: Option<ExternalSource>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ToolDetailDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub repo: String,
    pub git_url: String,
    pub branch: String,
    pub kind: String,
    pub origin: String,
    pub monogram: String,
    pub icon_file: Option<String>,
    pub crate_path: Option<String>,
    pub binary: Option<String>,
    pub post_install: Vec<String>,
    pub clean_target: bool,
    pub link_subpath: Option<String>,
    pub requires: Vec<String>,
    pub effective_prerequisites: Vec<String>,
    pub install_command: Option<String>,
    pub working_dir: Option<String>,
    pub installed: bool,
    pub installed_sha: Option<String>,
    pub installed_at_unix: Option<u64>,
    pub install_path: Option<String>,
    pub auto_update: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_source: Option<ExternalSource>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ToolStatusDto {
    pub id: String,
    pub status: &'static str,
    pub installed_sha: Option<String>,
    pub remote_sha: Option<String>,
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_source: Option<ExternalSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_version: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub(crate) struct PathsDto {
    pub config_dir: String,
    pub sources_dir: String,
    pub settings_file: String,
    pub installed_file: String,
    pub user_catalog_file: String,
    pub icons_dir: String,
    pub bin_dir: String,
    pub knowledge_bank_dir: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct DoctorDto {
    pub healthy: bool,
    pub paths: PathsDto,
    pub load_warnings: Vec<String>,
    pub prerequisites: Vec<PrereqInfo>,
}

pub(crate) fn run_list(
    workspace: &LauncherWorkspace,
    args: &ListArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    let query = args
        .search
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();

    let mut items = Vec::new();
    for spec in workspace.catalog().tools() {
        if !matches_search(spec, &query) {
            continue;
        }
        let rec = workspace.installed().get(spec.id());
        let external = if rec.is_none() {
            workspace.detect_external_tool(spec)
        } else {
            None
        };
        let is_installed = rec.is_some() || external.is_some();
        let status = (args.filter == CliFilter::Updates).then(|| {
            evaluate_tool_status_with_external_and_local(
                spec,
                workspace.installed(),
                external.as_ref(),
                env.lookup,
                &GitLocalCommitLookup,
            )
        });

        let keep = match args.filter {
            CliFilter::All => true,
            CliFilter::Installed => is_installed,
            CliFilter::Missing => !is_installed,
            CliFilter::Updates => matches!(
                status.as_ref(),
                Some(ToolStatus::UpdateAvailable { .. })
                    | Some(ToolStatus::External {
                        version: ExternalVersionState::UpdateAvailable { .. },
                        ..
                    })
            ),
        };
        if !keep {
            continue;
        }

        let (external_local_sha, remote_sha, update_available) = match status.as_ref() {
            Some(ToolStatus::UpdateAvailable { remote_sha, .. }) => {
                (None, Some(remote_sha.clone()), Some(true))
            }
            Some(ToolStatus::External {
                version:
                    ExternalVersionState::UpdateAvailable {
                        local_sha,
                        remote_sha,
                    },
                ..
            }) => (
                Some(local_sha.clone()),
                Some(remote_sha.clone()),
                Some(true),
            ),
            Some(ToolStatus::UpToDate { commit_sha }) => {
                (None, Some(commit_sha.clone()), Some(false))
            }
            Some(ToolStatus::External {
                version: ExternalVersionState::UpToDate { local_sha },
                ..
            }) => (
                Some(local_sha.clone()),
                Some(local_sha.clone()),
                Some(false),
            ),
            _ => (None, None, None),
        };

        let origin = workspace
            .catalog()
            .origin(spec.id())
            .unwrap_or(ToolOrigin::Bundled);
        items.push(ToolSummaryDto {
            id: spec.id().to_owned(),
            name: spec.name().to_owned(),
            description: spec.description().to_owned(),
            repo: redact_url_credentials(spec.repo()),
            git_url: redact_url_credentials(&spec.git_url()),
            branch: spec.branch().to_owned(),
            kind: spec.kind().as_str().to_owned(),
            origin: origin.as_str().to_owned(),
            installed: is_installed,
            installed_sha: rec
                .map(|r| r.commit_sha().to_owned())
                .or(external_local_sha),
            remote_sha,
            update_available,
            auto_update: workspace.settings().is_auto_update(spec.id()),
            external_path: external.as_ref().map(|ext| ext.path.display().to_string()),
            external_source: external.as_ref().map(|ext| ext.source),
        });
    }

    if json {
        write_json_success(env.stdout, "list", &items).map_err(io_err)?;
    } else if items.is_empty() {
        writeln!(env.stdout, "No tools matched.").map_err(io_err)?;
    } else {
        for item in &items {
            let state = match (
                &item.installed_sha,
                item.update_available,
                item.external_source,
            ) {
                (Some(sha), Some(true), Some(source)) => {
                    format!("update ({}, {})", short_sha(sha), source.as_str())
                }
                (Some(sha), Some(true), None) => format!("update ({})", short_sha(sha)),
                (Some(sha), _, _) => format!("installed ({})", short_sha(sha)),
                (None, _, Some(source)) => format!("external ({})", source.as_str()),
                (None, _, None) => "missing".to_owned(),
            };
            writeln!(
                env.stdout,
                "{:<24} {:<16} {:<18} {}",
                item.id, item.kind, state, item.name
            )
            .map_err(io_err)?;
        }
    }
    Ok(())
}

pub(crate) fn run_show(
    workspace: &LauncherWorkspace,
    args: &ShowArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    let spec = workspace
        .catalog()
        .find(&args.id)
        .ok_or_else(|| CatalogError::ToolNotFound(args.id.clone()))?;
    let origin = workspace
        .catalog()
        .origin(spec.id())
        .unwrap_or(ToolOrigin::Bundled);
    let rec = workspace.installed().get(spec.id());
    let external = if rec.is_none() {
        workspace.detect_external_tool(spec)
    } else {
        None
    };

    let detail = ToolDetailDto {
        id: spec.id().to_owned(),
        name: spec.name().to_owned(),
        description: spec.description().to_owned(),
        repo: redact_url_credentials(spec.repo()),
        git_url: redact_url_credentials(&spec.git_url()),
        branch: spec.branch().to_owned(),
        kind: spec.kind().as_str().to_owned(),
        origin: origin.as_str().to_owned(),
        monogram: spec.effective_monogram(),
        icon_file: spec.icon_file_name().map(str::to_owned),
        crate_path: spec.crate_path().map(str::to_owned),
        binary: spec.binary().map(str::to_owned),
        post_install: spec.post_install().to_vec(),
        clean_target: spec.clean_target(),
        link_subpath: spec.link_subpath().map(str::to_owned),
        requires: spec.requires().to_vec(),
        effective_prerequisites: spec
            .effective_prerequisites()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        install_command: spec.install_command().map(str::to_owned),
        working_dir: spec.working_dir().map(str::to_owned),
        installed: rec.is_some() || external.is_some(),
        installed_sha: rec.map(|r| r.commit_sha().to_owned()),
        installed_at_unix: rec.map(|r| r.installed_at_unix()),
        install_path: rec
            .and_then(|r| r.install_path())
            .map(|p| p.display().to_string()),
        auto_update: workspace.settings().is_auto_update(spec.id()),
        external_path: external.as_ref().map(|ext| ext.path.display().to_string()),
        external_source: external.as_ref().map(|ext| ext.source),
    };

    if json {
        write_json_success(env.stdout, "show", &detail).map_err(io_err)?;
    } else {
        writeln!(env.stdout, "{} ({})", detail.name, detail.id).map_err(io_err)?;
        writeln!(env.stdout, "  origin: {}", detail.origin).map_err(io_err)?;
        writeln!(env.stdout, "  kind:   {}", detail.kind).map_err(io_err)?;
        writeln!(
            env.stdout,
            "  repo:   {} ({})",
            detail.git_url, detail.branch
        )
        .map_err(io_err)?;
        if !detail.description.is_empty() {
            writeln!(env.stdout, "  desc:   {}", detail.description).map_err(io_err)?;
        }
        if let Some(cmd) = &detail.install_command {
            writeln!(env.stdout, "  cmd:    {cmd}").map_err(io_err)?;
        }
        if let Some(sha) = &detail.installed_sha {
            writeln!(env.stdout, "  commit: {}", short_sha(sha)).map_err(io_err)?;
        } else if let (Some(path), Some(source)) = (&detail.external_path, detail.external_source) {
            writeln!(env.stdout, "  commit: external ({})", source.as_str()).map_err(io_err)?;
            writeln!(env.stdout, "  path:   {path}").map_err(io_err)?;
        } else {
            writeln!(env.stdout, "  commit: not installed").map_err(io_err)?;
        }
    }
    Ok(())
}

pub(crate) fn run_status(
    workspace: &LauncherWorkspace,
    args: &StatusArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    let entries = if let Some(id) = &args.id {
        let spec = workspace
            .catalog()
            .find(id)
            .ok_or_else(|| CatalogError::ToolNotFound(id.clone()))?;
        let external = workspace.detect_external_tool(spec);
        let status = evaluate_tool_status_with_external_and_local(
            spec,
            workspace.installed(),
            external.as_ref(),
            env.lookup,
            &GitLocalCommitLookup,
        );
        vec![status_to_dto(spec.id(), status)]
    } else {
        workspace
            .catalog()
            .tools()
            .iter()
            .map(|spec| {
                let external = workspace.detect_external_tool(spec);
                let status = evaluate_tool_status_with_external_and_local(
                    spec,
                    workspace.installed(),
                    external.as_ref(),
                    env.lookup,
                    &GitLocalCommitLookup,
                );
                status_to_dto(spec.id(), status)
            })
            .collect()
    };

    if json {
        write_json_success(env.stdout, "status", &entries).map_err(io_err)?;
    } else {
        for entry in &entries {
            let detail = format_status_detail(entry);
            writeln!(env.stdout, "{:<24} {:<18} {detail}", entry.id, entry.status)
                .map_err(io_err)?;
        }
    }
    Ok(())
}

pub(crate) fn run_doctor(
    workspace: &LauncherWorkspace,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    let names = collect_prerequisite_names(workspace.catalog().tools(), CORE_PREREQUISITES);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let prerequisites = env.prereqs.probe(&refs);
    let healthy = prerequisites.iter().all(|p| p.available) && workspace.load_warnings().is_empty();

    let paths = PathsDto {
        config_dir: workspace.paths().config_dir().display().to_string(),
        sources_dir: workspace.paths().sources_dir().display().to_string(),
        settings_file: workspace.paths().settings_file().display().to_string(),
        installed_file: workspace.paths().installed_file().display().to_string(),
        user_catalog_file: workspace.paths().user_catalog_file().display().to_string(),
        icons_dir: workspace.paths().icons_dir().display().to_string(),
        bin_dir: workspace.paths().bin_dir().display().to_string(),
        knowledge_bank_dir: workspace.paths().knowledge_bank_dir().display().to_string(),
    };

    let dto = DoctorDto {
        healthy,
        paths,
        load_warnings: workspace.load_warnings().to_vec(),
        prerequisites,
    };

    if json {
        write_json_success(env.stdout, "doctor", &dto).map_err(io_err)?;
    } else {
        writeln!(
            env.stdout,
            "Status: {}",
            if dto.healthy {
                "healthy"
            } else {
                "issues found"
            }
        )
        .map_err(io_err)?;
        writeln!(env.stdout, "  config_dir:  {}", dto.paths.config_dir).map_err(io_err)?;
        writeln!(env.stdout, "  sources_dir: {}", dto.paths.sources_dir).map_err(io_err)?;
        for warning in &dto.load_warnings {
            writeln!(env.stdout, "  warning: {warning}").map_err(io_err)?;
        }
        for p in &dto.prerequisites {
            let mark = if p.available { "ok" } else { "missing" };
            let ver = p.version.as_deref().unwrap_or("-");
            writeln!(env.stdout, "  {:<12} {:<8} {ver}", p.name, mark).map_err(io_err)?;
        }
    }
    Ok(())
}

fn format_status_detail(entry: &ToolStatusDto) -> String {
    if let (Some(path), Some(source)) = (&entry.external_path, entry.external_source) {
        return match (
            &entry.installed_sha,
            &entry.remote_sha,
            &entry.reason,
            entry.external_version,
        ) {
            (Some(local), Some(remote), _, _) if local != remote => {
                format!(
                    "{} -> {} (update_available, {}) {path}",
                    short_sha(local),
                    short_sha(remote),
                    source.as_str()
                )
            }
            (Some(local), _, Some(reason), _) => {
                format!(
                    "{} (check_failed: {reason}, {}) {path}",
                    short_sha(local),
                    source.as_str()
                )
            }
            (Some(local), _, None, Some(ver)) => {
                format!("{} ({ver}, {}) {path}", short_sha(local), source.as_str())
            }
            _ => format!("{path} ({})", source.as_str()),
        };
    }
    match (&entry.installed_sha, &entry.remote_sha, &entry.reason) {
        (Some(local), Some(remote), _) if local != remote => {
            format!("{} -> {}", short_sha(local), short_sha(remote))
        }
        (Some(local), _, Some(reason)) => format!("{} ({reason})", short_sha(local)),
        (Some(local), _, None) => short_sha(local),
        (None, _, Some(reason)) => reason.clone(),
        _ => "-".to_owned(),
    }
}

fn status_to_dto(id: &str, status: ToolStatus) -> ToolStatusDto {
    match status {
        ToolStatus::NotInstalled => ToolStatusDto {
            id: id.to_owned(),
            status: "not_installed",
            installed_sha: None,
            remote_sha: None,
            reason: None,
            external_path: None,
            external_source: None,
            external_version: None,
        },
        ToolStatus::External {
            path,
            source,
            version,
        } => {
            let external_version = Some(version.as_str());
            let (installed_sha, remote_sha, reason) = match version {
                ExternalVersionState::Unknown => (None, None, None),
                ExternalVersionState::UpToDate { local_sha } => (Some(local_sha), None, None),
                ExternalVersionState::UpdateAvailable {
                    local_sha,
                    remote_sha,
                } => (Some(local_sha), Some(remote_sha), None),
                ExternalVersionState::CheckFailed { local_sha, reason } => {
                    (local_sha, None, Some(redact_url_credentials(&reason)))
                }
            };
            ToolStatusDto {
                id: id.to_owned(),
                status: "external",
                installed_sha,
                remote_sha,
                reason,
                external_path: Some(path.display().to_string()),
                external_source: Some(source),
                external_version,
            }
        }
        ToolStatus::UpToDate { commit_sha } => ToolStatusDto {
            id: id.to_owned(),
            status: "up_to_date",
            installed_sha: Some(commit_sha),
            remote_sha: None,
            reason: None,
            external_path: None,
            external_source: None,
            external_version: None,
        },
        ToolStatus::UpdateAvailable {
            installed_sha,
            remote_sha,
        } => ToolStatusDto {
            id: id.to_owned(),
            status: "update_available",
            installed_sha: Some(installed_sha),
            remote_sha: Some(remote_sha),
            reason: None,
            external_path: None,
            external_source: None,
            external_version: None,
        },
        ToolStatus::CheckFailed {
            installed_sha,
            reason,
        } => ToolStatusDto {
            id: id.to_owned(),
            status: "check_failed",
            installed_sha,
            remote_sha: None,
            reason: Some(redact_url_credentials(&reason)),
            external_path: None,
            external_source: None,
            external_version: None,
        },
    }
}

fn matches_search(spec: &ToolSpec, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    spec.id().to_ascii_lowercase().contains(query)
        || spec.name().to_ascii_lowercase().contains(query)
        || spec.repo().to_ascii_lowercase().contains(query)
        || spec.description().to_ascii_lowercase().contains(query)
        || spec.kind().as_str().contains(query)
}

fn io_err(source: std::io::Error) -> CliError {
    CliError::Platform(launcher_platform::PlatformError::Io {
        path: std::path::PathBuf::from("stdout"),
        source,
    })
}

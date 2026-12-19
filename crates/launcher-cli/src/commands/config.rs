use std::collections::BTreeMap;

use launcher_catalog::{CatalogError, ThemePreference, ViewMode};
use launcher_installer::LauncherWorkspace;
use serde::Serialize;

use crate::cli::ConfigSetArgs;
use crate::env::CliEnv;
use crate::error::CliError;
use crate::output::write_json_success;

#[derive(Debug, Serialize)]
pub(crate) struct ConfigDto {
    pub config_dir: String,
    pub effective_sources_dir: String,
    pub sources_dir_override: Option<String>,
    pub check_interval_minutes: u32,
    pub clean_target_after_build: bool,
    pub theme: &'static str,
    pub view_mode: &'static str,
    pub accent: String,
    pub auto_update: BTreeMap<String, bool>,
    pub auto_discovery: bool,
    pub discovery_dirs: Vec<String>,
    pub tool_local_paths: BTreeMap<String, String>,
}

pub(crate) fn run_config_get(
    workspace: &LauncherWorkspace,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    let dto = build_config_dto(workspace);
    if json {
        write_json_success(env.stdout, "config get", &dto).map_err(io_err)?;
    } else {
        writeln!(env.stdout, "config_dir:            {}", dto.config_dir).map_err(io_err)?;
        writeln!(
            env.stdout,
            "effective_sources_dir: {}",
            dto.effective_sources_dir
        )
        .map_err(io_err)?;
        writeln!(
            env.stdout,
            "sources_dir_override:  {}",
            dto.sources_dir_override.as_deref().unwrap_or("(default)")
        )
        .map_err(io_err)?;
        writeln!(
            env.stdout,
            "check_interval_min:    {}",
            dto.check_interval_minutes
        )
        .map_err(io_err)?;
        writeln!(
            env.stdout,
            "clean_target:          {}",
            dto.clean_target_after_build
        )
        .map_err(io_err)?;
        writeln!(env.stdout, "theme:                 {}", dto.theme).map_err(io_err)?;
        writeln!(env.stdout, "view_mode:             {}", dto.view_mode).map_err(io_err)?;
        writeln!(env.stdout, "accent:                {}", dto.accent).map_err(io_err)?;
        writeln!(env.stdout, "auto_discovery:        {}", dto.auto_discovery).map_err(io_err)?;
        for dir in &dto.discovery_dirs {
            writeln!(env.stdout, "discovery_dir:         {dir}").map_err(io_err)?;
        }
        for (id, path) in &dto.tool_local_paths {
            writeln!(env.stdout, "tool_local_path.{id}: {path}").map_err(io_err)?;
        }
        for (id, enabled) in &dto.auto_update {
            writeln!(env.stdout, "auto_update.{id}: {enabled}").map_err(io_err)?;
        }
    }
    Ok(())
}

pub(crate) fn run_config_set(
    workspace: &mut LauncherWorkspace,
    args: &ConfigSetArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    if let Some(dir) = &args.sources_dir
        && (dir.as_os_str().is_empty() || dir.to_string_lossy().trim().is_empty())
    {
        return Err(CliError::InvalidArgument {
            message: "--sources-dir cannot be empty".to_owned(),
            hint: Some("Use --reset-sources-dir to restore the default path.".to_owned()),
        });
    }
    for dir in &args.add_discovery_dir {
        if dir.as_os_str().is_empty() || dir.to_string_lossy().trim().is_empty() {
            return Err(CliError::InvalidArgument {
                message: "--add-discovery-dir cannot be empty".to_owned(),
                hint: Some("Provide a valid directory path to scan.".to_owned()),
            });
        }
    }
    for (id, _) in &args.auto_update {
        ensure_tool_exists(workspace, id)?;
    }
    for (id, _) in &args.tool_local_path {
        ensure_tool_exists(workspace, id)?;
    }
    for id in &args.clear_tool_local_path {
        ensure_tool_exists(workspace, id)?;
    }

    for (id, enabled) in &args.auto_update {
        workspace.settings_mut().set_auto_update(id, *enabled);
    }
    if let Some(minutes) = args.check_interval {
        workspace.settings_mut().set_check_interval_minutes(minutes);
    }
    if let Some(clean_target) = args.clean_target {
        workspace
            .settings_mut()
            .set_clean_target_after_build(clean_target);
    }
    if let Some(enabled) = args.auto_discovery {
        workspace.settings_mut().set_auto_discovery(enabled);
    }
    for dir in &args.add_discovery_dir {
        workspace.settings_mut().add_discovery_dir(dir.clone());
    }
    for dir in &args.remove_discovery_dir {
        workspace.settings_mut().remove_discovery_dir(dir);
    }
    for (id, path) in &args.tool_local_path {
        workspace
            .settings_mut()
            .set_tool_local_path(id, Some(path.clone()));
    }
    for id in &args.clear_tool_local_path {
        workspace.settings_mut().remove_tool_local_path(id);
    }

    if args.reset_sources_dir {
        workspace.set_sources_dir_override(None)?;
    } else if let Some(dir) = &args.sources_dir {
        workspace.set_sources_dir_override(Some(dir.clone()))?;
    } else {
        workspace.save_settings()?;
    }

    let dto = build_config_dto(workspace);
    if json {
        write_json_success(env.stdout, "config set", &dto).map_err(io_err)?;
    } else {
        writeln!(env.stdout, "Settings saved.").map_err(io_err)?;
    }
    Ok(())
}

fn ensure_tool_exists(workspace: &LauncherWorkspace, id: &str) -> Result<(), CliError> {
    if workspace.catalog().find(id).is_none() {
        return Err(CatalogError::ToolNotFound(id.to_owned()).into());
    }
    Ok(())
}

fn build_config_dto(workspace: &LauncherWorkspace) -> ConfigDto {
    let settings = workspace.settings();
    let theme = match settings.theme() {
        ThemePreference::System => "system",
        ThemePreference::Dark => "dark",
        ThemePreference::Light => "light",
    };
    let view_mode = match settings.view_mode() {
        ViewMode::Grid => "grid",
        ViewMode::Table => "table",
    };
    ConfigDto {
        config_dir: workspace.paths().config_dir().display().to_string(),
        effective_sources_dir: workspace.paths().sources_dir().display().to_string(),
        sources_dir_override: settings
            .sources_dir_override()
            .map(|p| p.display().to_string()),
        check_interval_minutes: settings.check_interval_minutes(),
        clean_target_after_build: settings.clean_target_after_build(),
        theme,
        view_mode,
        accent: settings.accent().to_owned(),
        auto_update: settings.auto_update_entries().clone(),
        auto_discovery: settings.auto_discovery(),
        discovery_dirs: settings
            .discovery_dirs()
            .iter()
            .map(|p| p.display().to_string())
            .collect(),
        tool_local_paths: settings
            .tool_local_paths()
            .iter()
            .map(|(id, path)| (id.clone(), path.display().to_string()))
            .collect(),
    }
}

fn io_err(source: std::io::Error) -> CliError {
    CliError::Platform(launcher_platform::PlatformError::Io {
        path: std::path::PathBuf::from("stdout"),
        source,
    })
}

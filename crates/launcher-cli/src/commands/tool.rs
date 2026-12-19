use launcher_catalog::{
    CatalogError, ToolIcon, ToolKind, ToolSpecDraft, parse_requires_list, redact_url_credentials,
};
use launcher_installer::{Installer, LauncherWorkspace};
use serde::Serialize;

use crate::cli::{ToolAddArgs, ToolEditArgs, ToolRemoveArgs, ToolResetArgs};
use crate::env::CliEnv;
use crate::error::CliError;
use crate::output::{log_to_stderr, write_json_success};

#[derive(Debug, Serialize)]
pub(crate) struct ToolMutationDto {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub origin: String,
    pub repo: String,
    pub branch: String,
    pub icon_file: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ToolResetDto {
    pub id: String,
    pub was_overridden: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct ToolRemoveDto {
    pub id: String,
    pub removed_source: bool,
}

pub(crate) fn run_tool_add(
    workspace: &mut LauncherWorkspace,
    args: &ToolAddArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    let kind: ToolKind = args.kind.into();
    let requires = expand_requires(&args.requires);
    let icon = args
        .monogram
        .as_ref()
        .map(|text| ToolIcon::Monogram { text: text.clone() });

    let draft = ToolSpecDraft {
        id: args.id.clone(),
        name: args.name.clone(),
        description: args.description.clone(),
        repo: args.repo.clone(),
        branch: args.branch.clone(),
        kind,
        crate_path: args.crate_path.clone(),
        binary: args.binary.clone(),
        post_install: args.post_install.clone(),
        clean_target: args.clean_target.unwrap_or(kind == ToolKind::CargoBin),
        link_subpath: args.link_subpath.clone(),
        requires,
        install_command: args.install_command.clone(),
        working_dir: args.working_dir.clone(),
        icon,
    };

    let outcome = workspace.add_custom_tool(draft, args.icon.as_deref())?;
    let dto = ToolMutationDto {
        id: outcome.spec.id().to_owned(),
        name: outcome.spec.name().to_owned(),
        kind: outcome.spec.kind().as_str().to_owned(),
        origin: outcome.origin.as_str().to_owned(),
        repo: redact_url_credentials(outcome.spec.repo()),
        branch: outcome.spec.branch().to_owned(),
        icon_file: outcome.spec.icon_file_name().map(str::to_owned),
    };

    if json {
        write_json_success(env.stdout, "tool add", &dto).map_err(io_err)?;
    } else {
        writeln!(env.stdout, "Added tool '{}' ({})", dto.id, dto.kind).map_err(io_err)?;
    }
    Ok(())
}

pub(crate) fn run_tool_edit(
    workspace: &mut LauncherWorkspace,
    args: &ToolEditArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    let existing = workspace
        .catalog()
        .find(&args.id)
        .ok_or_else(|| CatalogError::ToolNotFound(args.id.clone()))?;
    let mut draft = existing.to_draft();

    if let Some(name) = &args.name {
        draft.name = name.clone();
    }
    if let Some(description) = &args.description {
        draft.description = description.clone();
    }
    if let Some(repo) = &args.repo {
        draft.repo = repo.clone();
    }
    if let Some(branch) = &args.branch {
        draft.branch = branch.clone();
    }
    if let Some(kind) = args.kind {
        draft.kind = kind.into();
    }
    if args.clear_crate_path {
        draft.crate_path = None;
    } else if let Some(crate_path) = &args.crate_path {
        draft.crate_path = Some(crate_path.clone());
    }
    if args.clear_binary {
        draft.binary = None;
    } else if let Some(binary) = &args.binary {
        draft.binary = Some(binary.clone());
    }
    if args.clear_post_install {
        draft.post_install.clear();
    } else if !args.post_install.is_empty() {
        draft.post_install = args.post_install.clone();
    }
    if let Some(clean_target) = args.clean_target {
        draft.clean_target = clean_target;
    }
    if args.clear_link_subpath {
        draft.link_subpath = None;
    } else if let Some(link_subpath) = &args.link_subpath {
        draft.link_subpath = Some(link_subpath.clone());
    }
    if args.clear_requires {
        draft.requires.clear();
    } else if !args.requires.is_empty() {
        draft.requires = expand_requires(&args.requires);
    }
    if args.clear_install_command {
        draft.install_command = None;
    } else if let Some(cmd) = &args.install_command {
        draft.install_command = Some(cmd.clone());
    }
    if args.clear_working_dir {
        draft.working_dir = None;
    } else if let Some(dir) = &args.working_dir {
        draft.working_dir = Some(dir.clone());
    }
    if args.clear_icon {
        draft.icon = None;
    } else if let Some(text) = &args.monogram {
        draft.icon = Some(ToolIcon::Monogram { text: text.clone() });
    }

    let outcome = workspace.update_tool(draft, args.icon.as_deref())?;
    if let Some(old_file) = outcome.stale_icon_file {
        workspace.remove_unused_icon_file(&old_file);
    }

    let dto = ToolMutationDto {
        id: outcome.spec.id().to_owned(),
        name: outcome.spec.name().to_owned(),
        kind: outcome.spec.kind().as_str().to_owned(),
        origin: outcome.origin.as_str().to_owned(),
        repo: redact_url_credentials(outcome.spec.repo()),
        branch: outcome.spec.branch().to_owned(),
        icon_file: outcome.spec.icon_file_name().map(str::to_owned),
    };

    if json {
        write_json_success(env.stdout, "tool edit", &dto).map_err(io_err)?;
    } else {
        writeln!(env.stdout, "Updated tool '{}' ({})", dto.id, dto.origin).map_err(io_err)?;
    }
    Ok(())
}

pub(crate) fn run_tool_reset(
    workspace: &mut LauncherWorkspace,
    args: &ToolResetArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    if workspace.catalog().find(&args.id).is_none() {
        return Err(CatalogError::ToolNotFound(args.id.clone()).into());
    }
    if !workspace.catalog().is_bundled(&args.id) {
        return Err(CliError::CannotResetCustomTool(args.id.clone()));
    }

    let outcome = workspace.reset_bundled_tool(&args.id)?;
    if let Some(old_file) = outcome.stale_icon_file {
        workspace.remove_unused_icon_file(&old_file);
    }

    let dto = ToolResetDto {
        id: outcome.spec.id().to_owned(),
        was_overridden: outcome.was_overridden,
    };
    if json {
        write_json_success(env.stdout, "tool reset", &dto).map_err(io_err)?;
    } else {
        writeln!(env.stdout, "Reset tool '{}' to bundled defaults", dto.id).map_err(io_err)?;
    }
    Ok(())
}

pub(crate) fn run_tool_remove(
    workspace: &mut LauncherWorkspace,
    args: &ToolRemoveArgs,
    json: bool,
    env: &mut CliEnv<'_>,
) -> Result<(), CliError> {
    if workspace.catalog().find(&args.id).is_none() {
        return Err(CatalogError::ToolNotFound(args.id.clone()).into());
    }
    if workspace.catalog().is_bundled(&args.id) {
        return Err(CatalogError::CannotDeleteBundledTool(args.id.clone()).into());
    }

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

    let outcome = workspace.delete_custom_tool(&args.id)?;
    if let Some(old_file) = outcome.stale_icon_file {
        workspace.remove_unused_icon_file(&old_file);
    }

    let dto = ToolRemoveDto {
        id: outcome.removed.id().to_owned(),
        removed_source: args.remove_source,
    };
    if json {
        write_json_success(env.stdout, "tool remove", &dto).map_err(io_err)?;
    } else {
        writeln!(env.stdout, "Removed custom tool '{}'", dto.id).map_err(io_err)?;
    }
    Ok(())
}

fn expand_requires(raw_items: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw_items {
        out.extend(parse_requires_list(item));
    }
    out
}

fn io_err(source: std::io::Error) -> CliError {
    CliError::Platform(launcher_platform::PlatformError::Io {
        path: std::path::PathBuf::from("stdout"),
        source,
    })
}

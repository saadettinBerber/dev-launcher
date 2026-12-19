use std::ffi::OsString;
use std::path::PathBuf;

use clap::{ArgAction, ArgGroup, Args, Parser, Subcommand, ValueEnum};
use launcher_catalog::ToolKind;

#[derive(Debug, Parser)]
#[command(
    name = "dev-launcher-cli",
    version = env!("DEV_LAUNCHER_CLI_VERSION"),
    about = "Agent-friendly CLI for dev-launcher"
)]
pub(crate) struct Cli {
    /// Emit machine-readable JSON envelope on stdout (logs stay on stderr)
    #[arg(long, global = true)]
    pub json: bool,

    /// Override configuration directory (settings.json, installed.json, user_catalog.json, icons/)
    #[arg(long, global = true, value_name = "PATH")]
    pub config_dir: Option<PathBuf>,

    /// Runtime override for cloned tool sources directory
    #[arg(long, value_name = "PATH")]
    pub sources_dir: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Default, Args)]
pub(crate) struct RuntimeSourcesArg {
    /// Runtime override for cloned tool sources directory
    #[arg(long, value_name = "PATH")]
    pub sources_dir: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// List tools in the effective catalog
    List(ListArgs),
    /// Show details for a single tool
    Show(ShowArgs),
    /// Check remote commit status for one or all tools
    Status(StatusArgs),
    /// Check system prerequisites and directory health
    Doctor(RuntimeSourcesArg),
    /// Install a tool
    Install(InstallArgs),
    /// Update one installed tool or all outdated installed tools
    Update(UpdateArgs),
    /// Uninstall a tool (and optionally delete its cloned source directory)
    Uninstall(UninstallArgs),
    /// Manage catalog tool definitions
    Tool(Box<ToolArgs>),
    /// Read or modify launcher settings
    Config(ConfigArgs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CliFilter {
    All,
    Installed,
    Missing,
    Updates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CliToolKind {
    #[value(name = "cargo_bin", alias = "cargo-bin")]
    CargoBin,
    #[value(name = "knowledge_repo", alias = "knowledge-repo")]
    KnowledgeRepo,
    #[value(name = "script_tool", alias = "script-tool")]
    ScriptTool,
    #[value(name = "custom_command", alias = "custom-command")]
    CustomCommand,
}

impl From<CliToolKind> for ToolKind {
    fn from(value: CliToolKind) -> Self {
        match value {
            CliToolKind::CargoBin => Self::CargoBin,
            CliToolKind::KnowledgeRepo => Self::KnowledgeRepo,
            CliToolKind::ScriptTool => Self::ScriptTool,
            CliToolKind::CustomCommand => Self::CustomCommand,
        }
    }
}

#[derive(Debug, Args)]
pub(crate) struct ListArgs {
    #[arg(long, value_enum, default_value_t = CliFilter::All)]
    pub filter: CliFilter,

    #[arg(long)]
    pub search: Option<String>,

    #[command(flatten)]
    pub runtime: RuntimeSourcesArg,
}

#[derive(Debug, Args)]
pub(crate) struct ShowArgs {
    pub id: String,

    #[command(flatten)]
    pub runtime: RuntimeSourcesArg,
}

#[derive(Debug, Args)]
pub(crate) struct StatusArgs {
    pub id: Option<String>,

    #[command(flatten)]
    pub runtime: RuntimeSourcesArg,
}

#[derive(Debug, Args)]
pub(crate) struct InstallArgs {
    pub id: String,

    /// Keep target/ build artifacts after cargo install
    #[arg(long)]
    pub no_clean_target: bool,

    #[command(flatten)]
    pub runtime: RuntimeSourcesArg,
}

#[derive(Debug, Args)]
pub(crate) struct UpdateArgs {
    #[arg(conflicts_with = "all", required_unless_present = "all")]
    pub id: Option<String>,

    /// Update all installed tools that have remote updates available
    #[arg(long, conflicts_with = "id")]
    pub all: bool,

    /// Keep target/ build artifacts after cargo install
    #[arg(long)]
    pub no_clean_target: bool,

    #[command(flatten)]
    pub runtime: RuntimeSourcesArg,
}

#[derive(Debug, Args)]
pub(crate) struct UninstallArgs {
    pub id: String,

    /// Also remove the cloned repository directory under sources/
    #[arg(long)]
    pub remove_source: bool,

    #[command(flatten)]
    pub runtime: RuntimeSourcesArg,
}

#[derive(Debug, Args)]
pub(crate) struct ToolArgs {
    #[command(subcommand)]
    pub command: ToolCommand,
}

#[derive(Debug, Subcommand)]
pub(crate) enum ToolCommand {
    /// Add a custom tool to user_catalog.json
    Add(ToolAddArgs),
    /// Edit a bundled (creates override) or custom tool
    Edit(ToolEditArgs),
    /// Reset a bundled tool override back to defaults
    Reset(ToolResetArgs),
    /// Remove a custom tool from the catalog
    Remove(ToolRemoveArgs),
}

#[derive(Debug, Args)]
pub(crate) struct ToolAddArgs {
    #[arg(long)]
    pub id: String,
    #[arg(long)]
    pub name: String,
    #[arg(long)]
    pub repo: String,
    #[arg(long, value_enum)]
    pub kind: CliToolKind,
    #[arg(long, default_value = "")]
    pub description: String,
    #[arg(long, default_value = "main")]
    pub branch: String,
    #[arg(long)]
    pub crate_path: Option<String>,
    #[arg(long)]
    pub binary: Option<String>,
    #[arg(long, action = ArgAction::Append)]
    pub post_install: Vec<String>,
    #[arg(long, action = ArgAction::Set)]
    pub clean_target: Option<bool>,
    #[arg(long)]
    pub link_subpath: Option<String>,
    #[arg(long, action = ArgAction::Append)]
    pub requires: Vec<String>,
    #[arg(long)]
    pub install_command: Option<String>,
    #[arg(long)]
    pub working_dir: Option<String>,
    #[arg(long, conflicts_with = "icon")]
    pub monogram: Option<String>,
    #[arg(long, value_name = "PATH", conflicts_with = "monogram")]
    pub icon: Option<PathBuf>,

    #[command(flatten)]
    pub runtime: RuntimeSourcesArg,
}

#[derive(Debug, Args)]
#[command(group(
    ArgGroup::new("edit_fields")
        .required(true)
        .multiple(true)
        .args([
            "name",
            "description",
            "repo",
            "branch",
            "kind",
            "crate_path",
            "clear_crate_path",
            "binary",
            "clear_binary",
            "post_install",
            "clear_post_install",
            "clean_target",
            "link_subpath",
            "clear_link_subpath",
            "requires",
            "clear_requires",
            "install_command",
            "clear_install_command",
            "working_dir",
            "clear_working_dir",
            "monogram",
            "icon",
            "clear_icon",
        ])
))]
pub(crate) struct ToolEditArgs {
    pub id: String,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long)]
    pub description: Option<String>,
    #[arg(long)]
    pub repo: Option<String>,
    #[arg(long)]
    pub branch: Option<String>,
    #[arg(long, value_enum)]
    pub kind: Option<CliToolKind>,
    #[arg(long, conflicts_with = "clear_crate_path")]
    pub crate_path: Option<String>,
    #[arg(long, conflicts_with = "crate_path")]
    pub clear_crate_path: bool,
    #[arg(long, conflicts_with = "clear_binary")]
    pub binary: Option<String>,
    #[arg(long, conflicts_with = "binary")]
    pub clear_binary: bool,
    #[arg(long, action = ArgAction::Append, conflicts_with = "clear_post_install")]
    pub post_install: Vec<String>,
    #[arg(long, conflicts_with = "post_install")]
    pub clear_post_install: bool,
    #[arg(long, action = ArgAction::Set)]
    pub clean_target: Option<bool>,
    #[arg(long, conflicts_with = "clear_link_subpath")]
    pub link_subpath: Option<String>,
    #[arg(long, conflicts_with = "link_subpath")]
    pub clear_link_subpath: bool,
    #[arg(long, action = ArgAction::Append, conflicts_with = "clear_requires")]
    pub requires: Vec<String>,
    #[arg(long, conflicts_with = "requires")]
    pub clear_requires: bool,
    #[arg(long, conflicts_with = "clear_install_command")]
    pub install_command: Option<String>,
    #[arg(long, conflicts_with = "install_command")]
    pub clear_install_command: bool,
    #[arg(long, conflicts_with = "clear_working_dir")]
    pub working_dir: Option<String>,
    #[arg(long, conflicts_with = "working_dir")]
    pub clear_working_dir: bool,
    #[arg(long, conflicts_with_all = ["icon", "clear_icon"])]
    pub monogram: Option<String>,
    #[arg(long, value_name = "PATH", conflicts_with_all = ["monogram", "clear_icon"])]
    pub icon: Option<PathBuf>,
    #[arg(long, conflicts_with_all = ["monogram", "icon"])]
    pub clear_icon: bool,

    #[command(flatten)]
    pub runtime: RuntimeSourcesArg,
}

#[derive(Debug, Args)]
pub(crate) struct ToolResetArgs {
    pub id: String,

    #[command(flatten)]
    pub runtime: RuntimeSourcesArg,
}

#[derive(Debug, Args)]
pub(crate) struct ToolRemoveArgs {
    pub id: String,

    #[arg(long)]
    pub remove_source: bool,

    #[command(flatten)]
    pub runtime: RuntimeSourcesArg,
}

#[derive(Debug, Args)]
pub(crate) struct ConfigArgs {
    #[command(subcommand)]
    pub command: ConfigCommand,
}

#[derive(Debug, Subcommand)]
pub(crate) enum ConfigCommand {
    /// Print effective paths and persisted settings
    Get(RuntimeSourcesArg),
    /// Persist one or more settings in settings.json
    Set(ConfigSetArgs),
}

#[derive(Debug, Args)]
#[command(group(
    ArgGroup::new("config_fields")
        .required(true)
        .multiple(true)
        .args([
            "sources_dir",
            "reset_sources_dir",
            "auto_update",
            "check_interval",
            "clean_target",
            "auto_discovery",
            "add_discovery_dir",
            "remove_discovery_dir",
            "tool_local_path",
            "clear_tool_local_path",
        ])
))]
pub(crate) struct ConfigSetArgs {
    #[arg(long, value_name = "PATH", conflicts_with = "reset_sources_dir")]
    pub sources_dir: Option<PathBuf>,

    #[arg(long, conflicts_with = "sources_dir")]
    pub reset_sources_dir: bool,

    /// Set per-tool auto-update preference (format: <id>=true|false)
    #[arg(long, action = ArgAction::Append, value_parser = parse_auto_update_assignment)]
    pub auto_update: Vec<(String, bool)>,

    /// Periodic check interval in minutes (0 disables automatic checks)
    #[arg(long, value_name = "MINUTES")]
    pub check_interval: Option<u32>,

    /// Automatically run cargo clean after cargo_bin builds
    #[arg(long, action = ArgAction::Set)]
    pub clean_target: Option<bool>,

    /// Enable or disable automatic discovery of externally installed tools
    #[arg(long, action = ArgAction::Set)]
    pub auto_discovery: Option<bool>,

    /// Add a directory to scan for externally installed tool repositories
    #[arg(long, action = ArgAction::Append, value_name = "PATH")]
    pub add_discovery_dir: Vec<PathBuf>,

    /// Remove a directory from the external tool discovery scan list
    #[arg(long, action = ArgAction::Append, value_name = "PATH")]
    pub remove_discovery_dir: Vec<PathBuf>,

    /// Set a manual local installation path override for a tool (format: <id>=<path>)
    #[arg(long, action = ArgAction::Append, value_name = "ID=PATH", value_parser = parse_tool_local_path_assignment)]
    pub tool_local_path: Vec<(String, PathBuf)>,

    /// Clear a manual local installation path override for a tool
    #[arg(long, action = ArgAction::Append, value_name = "ID")]
    pub clear_tool_local_path: Vec<String>,
}

pub(crate) fn parse_auto_update_assignment(raw: &str) -> Result<(String, bool), String> {
    let (id, val) = raw
        .split_once('=')
        .ok_or_else(|| "expected '<id>=true|false'".to_owned())?;
    let trimmed_id = id.trim();
    if trimmed_id.is_empty() {
        return Err("tool id cannot be empty".to_owned());
    }
    let enabled = match val.trim() {
        "true" => true,
        "false" => false,
        other => {
            return Err(format!(
                "invalid boolean '{other}' (expected 'true' or 'false')"
            ));
        }
    };
    Ok((trimmed_id.to_owned(), enabled))
}

pub(crate) fn parse_tool_local_path_assignment(raw: &str) -> Result<(String, PathBuf), String> {
    let (id, path) = raw
        .split_once('=')
        .ok_or_else(|| "expected '<id>=<path>'".to_owned())?;
    let trimmed_id = id.trim();
    if trimmed_id.is_empty() {
        return Err("tool id cannot be empty".to_owned());
    }
    let trimmed_path = path.trim();
    if trimmed_path.is_empty() {
        return Err("local path cannot be empty".to_owned());
    }
    Ok((trimmed_id.to_owned(), PathBuf::from(trimmed_path)))
}

pub(crate) fn wants_json(args: &[OsString]) -> bool {
    args.iter()
        .skip(1)
        .take_while(|arg| *arg != "--")
        .any(|arg| *arg == "--json")
}

//! Agent- and terminal-friendly CLI for dev-launcher.

mod cli;
mod commands;
mod env;
mod error;
mod output;

use std::ffi::OsString;
use std::path::PathBuf;

use clap::Parser;
use clap::error::ErrorKind;
use launcher_installer::{LauncherWorkspace, LoadMode};
use launcher_platform::TargetOs;

use crate::cli::{Cli, Command, ConfigCommand, ToolCommand, wants_json};
pub use crate::env::{CliEnv, PrereqInfo, PrerequisiteProbe, SystemPrerequisiteProbe};
use crate::error::CliError;
pub use crate::error::ExitStatusCode;
use crate::output::{emit_error, write_json_error};

pub fn run_cli<I, T>(args: I, env: &mut CliEnv<'_>) -> ExitStatusCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let raw_args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    let json_requested = wants_json(&raw_args);

    let parsed = match Cli::try_parse_from(&raw_args) {
        Ok(cli) => cli,
        Err(err) => {
            if matches!(
                err.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) {
                let _ = write!(env.stdout, "{}", err.render());
                let _ = env.stdout.flush();
                return ExitStatusCode::OK;
            }
            if json_requested {
                write_json_error(
                    env.stdout,
                    "invalid_arguments",
                    ExitStatusCode::USAGE_OR_VALIDATION,
                    err.to_string().trim(),
                    Some("Run with '--help' for usage.".to_owned()),
                    None,
                );
            } else {
                let _ = write!(env.stderr, "{}", err.render());
                let _ = env.stderr.flush();
            }
            return ExitStatusCode::USAGE_OR_VALIDATION;
        }
    };

    let json = parsed.json;
    match execute(&parsed, env) {
        Ok(()) => ExitStatusCode::OK,
        Err(err) => emit_error(json, env.stdout, env.stderr, &err),
    }
}

fn execute(cli: &Cli, env: &mut CliEnv<'_>) -> Result<(), CliError> {
    let runtime_sources = command_sources_override(cli);
    let load_mode = if matches!(cli.command, Command::Doctor(_)) {
        LoadMode::Tolerant
    } else {
        LoadMode::Strict
    };

    let mut workspace = match &env.base_dirs {
        Some(base) => LauncherWorkspace::open_for_base(
            TargetOs::current(),
            base,
            cli.config_dir.clone(),
            runtime_sources,
            load_mode,
        )?,
        None => {
            LauncherWorkspace::open_with_mode(cli.config_dir.clone(), runtime_sources, load_mode)?
        }
    };

    match &cli.command {
        Command::List(args) => commands::query::run_list(&workspace, args, cli.json, env),
        Command::Show(args) => commands::query::run_show(&workspace, args, cli.json, env),
        Command::Status(args) => commands::query::run_status(&workspace, args, cli.json, env),
        Command::Doctor(_) => commands::query::run_doctor(&workspace, cli.json, env),
        Command::Install(args) => {
            commands::lifecycle::run_install(&mut workspace, args, cli.json, env)
        }
        Command::Update(args) => {
            commands::lifecycle::run_update(&mut workspace, args, cli.json, env)
        }
        Command::Uninstall(args) => {
            commands::lifecycle::run_uninstall(&mut workspace, args, cli.json, env)
        }
        Command::Tool(tool) => match &tool.command {
            ToolCommand::Add(args) => {
                commands::tool::run_tool_add(&mut workspace, args, cli.json, env)
            }
            ToolCommand::Edit(args) => {
                commands::tool::run_tool_edit(&mut workspace, args, cli.json, env)
            }
            ToolCommand::Reset(args) => {
                commands::tool::run_tool_reset(&mut workspace, args, cli.json, env)
            }
            ToolCommand::Remove(args) => {
                commands::tool::run_tool_remove(&mut workspace, args, cli.json, env)
            }
        },
        Command::Config(cfg) => match &cfg.command {
            ConfigCommand::Get(_) => commands::config::run_config_get(&workspace, cli.json, env),
            ConfigCommand::Set(args) => {
                commands::config::run_config_set(&mut workspace, args, cli.json, env)
            }
        },
    }
}

fn command_sources_override(cli: &Cli) -> Option<PathBuf> {
    let sub = match &cli.command {
        Command::List(args) => args.runtime.sources_dir.clone(),
        Command::Show(args) => args.runtime.sources_dir.clone(),
        Command::Status(args) => args.runtime.sources_dir.clone(),
        Command::Doctor(args) => args.sources_dir.clone(),
        Command::Install(args) => args.runtime.sources_dir.clone(),
        Command::Update(args) => args.runtime.sources_dir.clone(),
        Command::Uninstall(args) => args.runtime.sources_dir.clone(),
        Command::Tool(tool) => match &tool.command {
            ToolCommand::Add(args) => args.runtime.sources_dir.clone(),
            ToolCommand::Edit(args) => args.runtime.sources_dir.clone(),
            ToolCommand::Reset(args) => args.runtime.sources_dir.clone(),
            ToolCommand::Remove(args) => args.runtime.sources_dir.clone(),
        },
        Command::Config(cfg) => match &cfg.command {
            ConfigCommand::Get(args) => args.sources_dir.clone(),
            ConfigCommand::Set(_) => None,
        },
    };
    sub.or_else(|| cli.sources_dir.clone())
}

#[cfg(test)]
mod tests {
    use super::{CliEnv, ExitStatusCode, PrereqInfo, PrerequisiteProbe, run_cli};
    use crate::cli::{Cli, wants_json};
    use clap::CommandFactory;
    use launcher_catalog::{CatalogError, RemoteCommitLookup};
    use launcher_installer::{
        CommandOutput, CommandRunner, CommandSpec, InstallError, PrerequisiteChecker,
    };
    use launcher_platform::SystemBaseDirs;
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SHA_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    static SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock after epoch")
                .as_nanos();
            let seq = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "dev-launcher-cli-unit-{label}-{}-{seq}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct StubRunner;

    impl CommandRunner for StubRunner {
        fn run(
            &self,
            spec: &CommandSpec,
            on_log: &mut dyn FnMut(&str),
        ) -> Result<CommandOutput, InstallError> {
            on_log(&format!("running {}", spec.program()));
            let stdout = if spec.program() == "git" && spec.get_args().contains(&"HEAD".to_owned())
            {
                format!("{SHA_A}\n")
            } else {
                String::new()
            };
            Ok(CommandOutput {
                stdout,
                stderr: String::new(),
                exit_code: Some(0),
                success: true,
            })
        }
    }

    struct StubLookup(&'static str);

    impl RemoteCommitLookup for StubLookup {
        fn latest_commit_sha(
            &self,
            _repo_url: &str,
            _branch: &str,
        ) -> Result<String, CatalogError> {
            Ok(self.0.to_owned())
        }
    }

    struct StubPrereqs {
        missing: &'static str,
    }

    impl PrerequisiteChecker for StubPrereqs {
        fn is_available(&self, name: &str) -> bool {
            name != self.missing
        }
    }

    impl PrerequisiteProbe for StubPrereqs {
        fn probe(&self, names: &[&str]) -> Vec<PrereqInfo> {
            names
                .iter()
                .map(|name| PrereqInfo {
                    name: (*name).to_owned(),
                    available: self.is_available(name),
                    path: self.is_available(name).then(|| format!("/usr/bin/{name}")),
                    version: self.is_available(name).then(|| "1.0.0".to_owned()),
                })
                .collect()
        }

        fn as_checker(&self) -> &dyn PrerequisiteChecker {
            self
        }
    }

    fn run_json(
        args: &[&str],
        root: &TempDir,
        lookup_sha: &'static str,
        missing_prereq: &'static str,
    ) -> (ExitStatusCode, serde_json::Value, String) {
        let base = SystemBaseDirs {
            home: root.0.join("home"),
            config: root.0.join("config"),
            data_local: root.0.join("data"),
        };
        let runner = StubRunner;
        let lookup = StubLookup(lookup_sha);
        let prereqs = StubPrereqs {
            missing: missing_prereq,
        };
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let mut env = CliEnv {
            base_dirs: Some(base),
            runner: &runner,
            lookup: &lookup,
            prereqs: &prereqs,
            stdout: &mut stdout,
            stderr: &mut stderr,
        };
        let code = run_cli(args.iter().copied(), &mut env);
        let out_str = String::from_utf8(stdout).expect("utf8 stdout");
        let err_str = String::from_utf8(stderr).expect("utf8 stderr");
        let json: serde_json::Value = serde_json::from_str(&out_str)
            .unwrap_or_else(|e| panic!("invalid json ({e}): {out_str}"));
        (code, json, err_str)
    }

    #[test]
    fn clap_command_tree_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn wants_json_stops_at_double_dash() {
        let before: Vec<OsString> = ["dev-launcher-cli", "list", "--json"]
            .iter()
            .map(OsString::from)
            .collect();
        let after: Vec<OsString> = ["dev-launcher-cli", "list", "--", "--json"]
            .iter()
            .map(OsString::from)
            .collect();
        assert!(wants_json(&before));
        assert!(!wants_json(&after));
    }

    #[test]
    fn parse_errors_emit_json_envelope_and_exit_2() {
        let root = TempDir::new("parse-err");
        let (code, json, stderr) = run_json(
            &[
                "dev-launcher-cli",
                "--json",
                "config",
                "set",
                "--sources-dir",
                "/a",
                "--reset-sources-dir",
            ],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::USAGE_OR_VALIDATION);
        assert_eq!(json["ok"], false);
        assert_eq!(json["error"]["code"], "invalid_arguments");
        assert_eq!(json["error"]["exit_code"], 2);
        assert!(stderr.is_empty());
    }

    #[test]
    fn query_and_error_exit_codes_match_contract() {
        let root = TempDir::new("query");
        let (code, list_json, _) =
            run_json(&["dev-launcher-cli", "--json", "list"], &root, SHA_A, "");
        assert_eq!(code, ExitStatusCode::OK);
        assert_eq!(list_json["ok"], true);
        assert_eq!(list_json["data"].as_array().expect("array").len(), 8);

        let (code, not_found, _) = run_json(
            &["dev-launcher-cli", "--json", "show", "missing-id"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::NOT_FOUND);
        assert_eq!(not_found["error"]["code"], "tool_not_found");

        let (code, doctor, _) = run_json(
            &["dev-launcher-cli", "--json", "doctor"],
            &root,
            SHA_A,
            "dsh",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert_eq!(doctor["data"]["healthy"], false);
    }

    #[test]
    fn lifecycle_and_missing_prerequisite_separate_stdout_and_stderr() {
        let root = TempDir::new("lifecycle");
        let (code, err_json, _) = run_json(
            &["dev-launcher-cli", "--json", "install", "kb"],
            &root,
            SHA_A,
            "cargo",
        );
        assert_eq!(code, ExitStatusCode::MISSING_PREREQ);
        assert_eq!(err_json["error"]["code"], "missing_prerequisite");

        let (code, inst_json, stderr) = run_json(
            &["dev-launcher-cli", "--json", "install", "kb"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert_eq!(inst_json["data"]["status"], "installed");
        assert!(stderr.contains("[kb]"));

        let (code, upd_json, _) = run_json(
            &["dev-launcher-cli", "--json", "update", "kb"],
            &root,
            SHA_B,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert_eq!(upd_json["data"]["status"], "updated");
    }

    #[test]
    fn tool_crud_and_config_respect_runtime_sources_isolation() {
        let root = TempDir::new("crud");
        let (code, _, _) = run_json(
            &[
                "dev-launcher-cli",
                "--json",
                "tool",
                "add",
                "--id",
                "my-tool",
                "--name",
                "My Tool",
                "--repo",
                "git@bitbucket.org:team/my-tool.git",
                "--kind",
                "custom_command",
                "--install-command",
                "echo ok",
                "--requires",
                "python3,make",
            ],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);

        let (code, edit_json, _) = run_json(
            &[
                "dev-launcher-cli",
                "--json",
                "tool",
                "edit",
                "kb",
                "--description",
                "Updated KB",
            ],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert_eq!(edit_json["data"]["origin"], "bundled_overridden");

        let (code, del_bundled, _) = run_json(
            &["dev-launcher-cli", "--json", "tool", "remove", "kb"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::USAGE_OR_VALIDATION);
        assert_eq!(del_bundled["error"]["code"], "cannot_delete_bundled_tool");

        let (code, _, _) = run_json(
            &["dev-launcher-cli", "--json", "tool", "reset", "kb"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);

        let (code, _, _) = run_json(
            &[
                "dev-launcher-cli",
                "--json",
                "--sources-dir",
                "/tmp/runtime-only",
                "config",
                "set",
                "--clean-target",
                "false",
                "--auto-update",
                "my-tool=true",
            ],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);

        let (code, cfg_json, _) = run_json(
            &["dev-launcher-cli", "--json", "config", "get"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert!(cfg_json["data"]["sources_dir_override"].is_null());
        assert_eq!(cfg_json["data"]["clean_target_after_build"], false);
        assert_eq!(cfg_json["data"]["auto_update"]["my-tool"], true);

        let (code, _, _) = run_json(
            &["dev-launcher-cli", "--json", "tool", "remove", "my-tool"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
    }

    #[test]
    fn config_supports_discovery_and_manual_local_paths() {
        let root = TempDir::new("config-discovery");
        let scan_dir = root.0.join("scan");
        let local_kb = root.0.join("local-kb");
        fs::create_dir_all(&scan_dir).expect("create scan dir");
        fs::create_dir_all(&local_kb).expect("create local kb dir");
        let scan_str = scan_dir.to_string_lossy().into_owned();
        let kb_assignment = format!("coding-principles={}", local_kb.display());

        let (code, _, _) = run_json(
            &[
                "dev-launcher-cli",
                "--json",
                "config",
                "set",
                "--auto-discovery",
                "false",
                "--add-discovery-dir",
                &scan_str,
                "--tool-local-path",
                &kb_assignment,
            ],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);

        let (code, cfg_json, _) = run_json(
            &["dev-launcher-cli", "--json", "config", "get"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert_eq!(cfg_json["data"]["auto_discovery"], false);
        assert_eq!(cfg_json["data"]["discovery_dirs"][0], scan_str);
        assert_eq!(
            cfg_json["data"]["tool_local_paths"]["coding-principles"],
            local_kb.display().to_string()
        );

        let (code, _, _) = run_json(
            &[
                "dev-launcher-cli",
                "--json",
                "config",
                "set",
                "--remove-discovery-dir",
                &scan_str,
                "--clear-tool-local-path",
                "coding-principles",
                "--auto-discovery",
                "true",
            ],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);

        let (code, cfg_after, _) = run_json(
            &["dev-launcher-cli", "--json", "config", "get"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert_eq!(cfg_after["data"]["auto_discovery"], true);
        assert!(
            cfg_after["data"]["discovery_dirs"]
                .as_array()
                .expect("array")
                .is_empty()
        );
        assert!(
            cfg_after["data"]["tool_local_paths"]
                .as_object()
                .expect("object")
                .is_empty()
        );

        let (code, bad_dir, _) = run_json(
            &[
                "dev-launcher-cli",
                "--json",
                "config",
                "set",
                "--add-discovery-dir",
                "   ",
            ],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::USAGE_OR_VALIDATION);
        assert_eq!(bad_dir["error"]["code"], "invalid_arguments");

        let (code, unknown_clear, _) = run_json(
            &[
                "dev-launcher-cli",
                "--json",
                "config",
                "set",
                "--clear-tool-local-path",
                "does-not-exist",
            ],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::NOT_FOUND);
        assert_eq!(unknown_clear["error"]["code"], "tool_not_found");
    }

    #[test]
    fn list_show_status_and_update_handle_external_tools() {
        let root = TempDir::new("external-query");
        let local_principles = root.0.join("coding-principles");
        fs::create_dir_all(&local_principles).expect("create local dir");
        let local_str = local_principles.display().to_string();
        let assignment = format!("coding-principles={local_str}");

        let (code, _, _) = run_json(
            &[
                "dev-launcher-cli",
                "--json",
                "config",
                "set",
                "--auto-discovery",
                "false",
                "--tool-local-path",
                &assignment,
            ],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);

        let (code, installed_list, _) = run_json(
            &[
                "dev-launcher-cli",
                "--json",
                "list",
                "--filter",
                "installed",
            ],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        let installed_items = installed_list["data"].as_array().expect("array");
        assert_eq!(installed_items.len(), 1);
        assert_eq!(installed_items[0]["id"], "coding-principles");
        assert_eq!(installed_items[0]["installed"], true);
        assert!(installed_items[0]["installed_sha"].is_null());
        assert_eq!(installed_items[0]["external_source"], "manual_path");
        assert_eq!(installed_items[0]["external_path"], local_str);

        let (code, missing_list, _) = run_json(
            &["dev-launcher-cli", "--json", "list", "--filter", "missing"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert!(
            missing_list["data"]
                .as_array()
                .expect("array")
                .iter()
                .all(|item| item["id"] != "coding-principles")
        );

        let (code, show_json, _) = run_json(
            &["dev-launcher-cli", "--json", "show", "coding-principles"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert_eq!(show_json["data"]["installed"], true);
        assert!(show_json["data"]["installed_sha"].is_null());
        assert_eq!(show_json["data"]["external_path"], local_str);
        assert_eq!(show_json["data"]["external_source"], "manual_path");

        let (code, status_json, _) = run_json(
            &["dev-launcher-cli", "--json", "status", "coding-principles"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert_eq!(status_json["data"][0]["status"], "external");
        assert_eq!(status_json["data"][0]["external_path"], local_str);
        assert_eq!(status_json["data"][0]["external_source"], "manual_path");

        let (code, update_json, _) = run_json(
            &["dev-launcher-cli", "--json", "update", "coding-principles"],
            &root,
            SHA_A,
            "",
        );
        assert_eq!(code, ExitStatusCode::OK);
        assert_eq!(update_json["data"]["status"], "external_skipped");
        assert_eq!(update_json["data"]["install_path"], local_str);
    }

    #[test]
    fn version_flag_reports_package_version_and_embedded_sha() {
        let dir = TempDir::new("version");
        let root = &dir.0;
        let runner = StubRunner;
        let lookup = StubLookup(SHA_A);
        let prereqs = StubPrereqs { missing: "" };
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let mut env = CliEnv {
            base_dirs: Some(SystemBaseDirs {
                home: root.join("home"),
                config: root.join("config"),
                data_local: root.join("data"),
            }),
            runner: &runner,
            lookup: &lookup,
            prereqs: &prereqs,
            stdout: &mut stdout,
            stderr: &mut stderr,
        };

        let code = run_cli(["dev-launcher-cli", "--version"], &mut env);
        assert_eq!(code, ExitStatusCode::OK);
        let output = String::from_utf8(stdout).expect("utf-8 version output");
        assert!(
            output.starts_with(&format!("dev-launcher-cli {}", env!("CARGO_PKG_VERSION"))),
            "unexpected version output: {output}"
        );
        if let Some(sha) = option_env!("DEV_LAUNCHER_BUILD_SHA") {
            assert!(
                output.contains(sha),
                "expected embedded SHA {sha} in output: {output}"
            );
        }
        assert!(stderr.is_empty());
    }
}

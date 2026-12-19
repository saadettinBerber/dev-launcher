use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use launcher_platform::augmented_path_env;

use crate::error::InstallError;

const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(25);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    program: String,
    args: Vec<String>,
    cwd: Option<PathBuf>,
    envs: Vec<(String, String)>,
}

impl CommandSpec {
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            cwd: None,
            envs: Vec::new(),
        }
    }

    pub fn shell(command: impl Into<String>) -> Self {
        let cmd = command.into();
        if cfg!(target_os = "windows") {
            Self::new("cmd").args(["/C", &cmd])
        } else {
            Self::new("sh").args(["-c", &cmd])
        }
    }

    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    pub fn cwd(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cwd = Some(dir.into());
        self
    }

    pub fn env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.envs.push((key.into(), value.into()));
        self
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn get_args(&self) -> &[String] {
        &self.args
    }

    pub fn get_cwd(&self) -> Option<&Path> {
        self.cwd.as_deref()
    }

    pub fn get_envs(&self) -> &[(String, String)] {
        &self.envs
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub success: bool,
}

impl CommandOutput {
    pub fn failure_details(&self) -> String {
        let stderr = self.stderr.trim();
        if !stderr.is_empty() {
            return stderr.to_owned();
        }
        let stdout = self.stdout.trim();
        if !stdout.is_empty() {
            return stdout.to_owned();
        }
        "no output".to_owned()
    }
}

pub trait CommandRunner {
    fn run(
        &self,
        spec: &CommandSpec,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<CommandOutput, InstallError>;

    fn run_cancellable(
        &self,
        spec: &CommandSpec,
        cancel: &AtomicBool,
        tool_id: &str,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<CommandOutput, InstallError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(InstallError::Cancelled {
                tool_id: tool_id.to_owned(),
            });
        }
        self.run(spec, on_log)
    }
}

pub struct SystemCommandRunner;

impl SystemCommandRunner {
    fn execute(
        spec: &CommandSpec,
        cancel: Option<&AtomicBool>,
        tool_id: &str,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<CommandOutput, InstallError> {
        let mut command = Command::new(spec.program());
        command.args(spec.get_args());
        if let Some(dir) = spec.get_cwd() {
            command.current_dir(dir);
        }
        let has_custom_path = spec.get_envs().iter().any(|(key, _)| key == "PATH");
        if !has_custom_path && let Some(path_env) = augmented_path_env() {
            command.env("PATH", path_env);
        }
        for (key, value) in spec.get_envs() {
            command.env(key, value);
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }

        let mut child = command.spawn().map_err(|err| InstallError::CommandFailed {
            program: spec.program().to_owned(),
            exit_code: None,
            details: err.to_string(),
        })?;

        let (tx, rx) = mpsc::channel::<(bool, String)>();
        let stdout_pipe = child.stdout.take();
        let tx_out = tx.clone();
        let stdout_thread = std::thread::spawn(move || {
            if let Some(pipe) = stdout_pipe {
                for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                    if tx_out.send((false, line)).is_err() {
                        break;
                    }
                }
            }
        });

        let stderr_pipe = child.stderr.take();
        let tx_err = tx;
        let stderr_thread = std::thread::spawn(move || {
            if let Some(pipe) = stderr_pipe {
                for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                    if tx_err.send((true, line)).is_err() {
                        break;
                    }
                }
            }
        });

        let mut stdout_lines = Vec::new();
        let mut stderr_lines = Vec::new();

        let status = loop {
            drain_log_channel(&rx, &mut stdout_lines, &mut stderr_lines, on_log);

            if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                kill_process_tree(&mut child);
                let _ = child.wait();
                return Err(InstallError::Cancelled {
                    tool_id: tool_id.to_owned(),
                });
            }

            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(CANCEL_POLL_INTERVAL),
                Err(err) => {
                    return Err(InstallError::CommandFailed {
                        program: spec.program().to_owned(),
                        exit_code: None,
                        details: err.to_string(),
                    });
                }
            }
        };

        let _ = stdout_thread.join();
        let _ = stderr_thread.join();
        drain_log_channel(&rx, &mut stdout_lines, &mut stderr_lines, on_log);

        Ok(CommandOutput {
            stdout: stdout_lines.join("\n"),
            stderr: stderr_lines.join("\n"),
            exit_code: status.code(),
            success: status.success(),
        })
    }
}

fn drain_log_channel(
    rx: &mpsc::Receiver<(bool, String)>,
    stdout_lines: &mut Vec<String>,
    stderr_lines: &mut Vec<String>,
    on_log: &mut dyn FnMut(&str),
) {
    while let Ok((is_stderr, line)) = rx.try_recv() {
        on_log(&line);
        if is_stderr {
            stderr_lines.push(line);
        } else {
            stdout_lines.push(line);
        }
    }
}

#[cfg(unix)]
fn kill_process_tree(child: &mut Child) {
    let pid = child.id();
    let _ = Command::new("kill")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .args(["-KILL", &format!("-{pid}")])
        .status();
    let _ = child.kill();
}

#[cfg(windows)]
fn kill_process_tree(child: &mut Child) {
    let pid = child.id().to_string();
    let _ = Command::new("taskkill")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .args(["/F", "/T", "/PID", &pid])
        .status();
    let _ = child.kill();
}

impl CommandRunner for SystemCommandRunner {
    fn run(
        &self,
        spec: &CommandSpec,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<CommandOutput, InstallError> {
        Self::execute(spec, None, "", on_log)
    }

    fn run_cancellable(
        &self,
        spec: &CommandSpec,
        cancel: &AtomicBool,
        tool_id: &str,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<CommandOutput, InstallError> {
        Self::execute(spec, Some(cancel), tool_id, on_log)
    }
}

pub struct RunContext<'a> {
    pub runner: &'a dyn CommandRunner,
    pub cancel: &'a AtomicBool,
    pub tool_id: &'a str,
    pub on_log: &'a mut dyn FnMut(&str),
}

pub fn run_command_checked(
    spec: &CommandSpec,
    ctx: &mut RunContext<'_>,
) -> Result<CommandOutput, InstallError> {
    run_checked_cancellable(ctx.runner, spec, ctx.cancel, ctx.tool_id, ctx.on_log)
}

pub(crate) fn run_checked_cancellable(
    runner: &dyn CommandRunner,
    spec: &CommandSpec,
    cancel: &AtomicBool,
    tool_id: &str,
    on_log: &mut dyn FnMut(&str),
) -> Result<CommandOutput, InstallError> {
    let output = runner.run_cancellable(spec, cancel, tool_id, on_log)?;
    if !output.success {
        return Err(InstallError::CommandFailed {
            program: spec.program().to_owned(),
            exit_code: output.exit_code,
            details: output.failure_details(),
        });
    }
    Ok(output)
}

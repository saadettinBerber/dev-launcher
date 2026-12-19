use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::InstallError;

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
}

pub struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn run(
        &self,
        spec: &CommandSpec,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<CommandOutput, InstallError> {
        let mut command = Command::new(spec.program());
        command.args(spec.get_args());
        if let Some(dir) = spec.get_cwd() {
            command.current_dir(dir);
        }
        for (key, value) in spec.get_envs() {
            command.env(key, value);
        }
        command.stdout(Stdio::piped()).stderr(Stdio::piped());

        let mut child = command.spawn().map_err(|err| InstallError::CommandFailed {
            program: spec.program().to_owned(),
            exit_code: None,
            details: err.to_string(),
        })?;

        let stderr_pipe = child.stderr.take();
        let stderr_thread = std::thread::spawn(move || {
            let mut lines = Vec::new();
            if let Some(pipe) = stderr_pipe {
                for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                    lines.push(line);
                }
            }
            lines
        });

        let mut stdout_lines = Vec::new();
        if let Some(pipe) = child.stdout.take() {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                on_log(&line);
                stdout_lines.push(line);
            }
        }

        let status = child.wait().map_err(|err| InstallError::CommandFailed {
            program: spec.program().to_owned(),
            exit_code: None,
            details: err.to_string(),
        })?;

        let stderr_lines = stderr_thread.join().unwrap_or_default();
        for line in &stderr_lines {
            on_log(line);
        }

        Ok(CommandOutput {
            stdout: stdout_lines.join("\n"),
            stderr: stderr_lines.join("\n"),
            exit_code: status.code(),
            success: status.success(),
        })
    }
}

pub(crate) fn run_checked(
    runner: &dyn CommandRunner,
    spec: &CommandSpec,
    on_log: &mut dyn FnMut(&str),
) -> Result<CommandOutput, InstallError> {
    let output = runner.run(spec, on_log)?;
    if !output.success {
        return Err(InstallError::CommandFailed {
            program: spec.program().to_owned(),
            exit_code: output.exit_code,
            details: output.failure_details(),
        });
    }
    Ok(output)
}

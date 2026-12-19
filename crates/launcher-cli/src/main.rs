use std::io;
use std::process::ExitCode;

use launcher_catalog::GitLsRemoteLookup;
use launcher_cli::{CliEnv, SystemPrerequisiteProbe, run_cli};
use launcher_installer::SystemCommandRunner;

fn main() -> ExitCode {
    let runner = SystemCommandRunner;
    let lookup = GitLsRemoteLookup;
    let prereqs = SystemPrerequisiteProbe;
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let mut env = CliEnv {
        base_dirs: None,
        runner: &runner,
        lookup: &lookup,
        prereqs: &prereqs,
        stdout: &mut stdout,
        stderr: &mut stderr,
    };

    run_cli(std::env::args_os(), &mut env).into()
}

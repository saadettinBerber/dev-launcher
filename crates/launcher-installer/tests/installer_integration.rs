use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use launcher_catalog::{Catalog, InstalledState};
use launcher_installer::{
    CommandOutput, CommandRunner, CommandSpec, InstallError, Installer, PrerequisiteChecker,
    SystemCommandRunner,
};
use launcher_platform::{LauncherPaths, SystemBaseDirs, TargetOs};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "dev-launcher-installer-{label}-{}-{seq}-{nanos}",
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

fn test_paths(root: &Path) -> LauncherPaths {
    let base = SystemBaseDirs {
        home: root.join("home"),
        config: root.join("config"),
        data_local: root.join("data"),
    };
    LauncherPaths::for_os(TargetOs::current(), &base, None)
}

fn run_git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "hooks.conventional=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .expect("git command should execute");
    assert!(
        output.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn create_bare_repo_with_file(
    root: &Path,
    name: &str,
    rel_path: &str,
    content: &str,
) -> (PathBuf, PathBuf, String) {
    let bare = root.join(format!("{name}.git"));
    let seed = root.join(format!("{name}-seed"));
    fs::create_dir_all(&bare).expect("create bare dir");
    fs::create_dir_all(&seed).expect("create seed dir");

    run_git(&bare, &["init", "--bare", "-b", "main"]);
    run_git(&seed, &["init", "-b", "main"]);
    run_git(
        &seed,
        &["remote", "add", "origin", bare.to_str().expect("utf8 path")],
    );

    let file_path = seed.join(rel_path);
    if let Some(parent) = file_path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(&file_path, content).expect("write seed file");
    run_git(&seed, &["add", "."]);
    run_git(
        &seed,
        &["commit", "--no-verify", "-m", "chore: initial commit"],
    );
    run_git(&seed, &["push", "-u", "origin", "main"]);
    let sha = run_git(&seed, &["rev-parse", "HEAD"]);

    (bare, seed, sha)
}

fn push_update_commit(seed: &Path, rel_path: &str, content: &str) -> String {
    let file_path = seed.join(rel_path);
    if let Some(parent) = file_path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(&file_path, content).expect("write update file");
    run_git(seed, &["add", "."]);
    run_git(
        seed,
        &["commit", "--no-verify", "-m", "chore: update commit"],
    );
    run_git(seed, &["push", "origin", "main"]);
    run_git(seed, &["rev-parse", "HEAD"])
}

struct AllAvailable;

impl PrerequisiteChecker for AllAvailable {
    fn is_available(&self, _name: &str) -> bool {
        true
    }
}

struct MissingTool(&'static str);

impl PrerequisiteChecker for MissingTool {
    fn is_available(&self, name: &str) -> bool {
        name != self.0
    }
}

struct HybridRunner {
    recorded: RefCell<Vec<(String, Vec<String>)>>,
}

impl HybridRunner {
    fn new() -> Self {
        Self {
            recorded: RefCell::new(Vec::new()),
        }
    }

    fn recorded_commands(&self) -> Vec<(String, Vec<String>)> {
        self.recorded.borrow().clone()
    }
}

impl CommandRunner for HybridRunner {
    fn run(
        &self,
        spec: &CommandSpec,
        on_log: &mut dyn FnMut(&str),
    ) -> Result<CommandOutput, InstallError> {
        if spec.program() == "git" {
            return SystemCommandRunner.run(spec, on_log);
        }
        self.recorded
            .borrow_mut()
            .push((spec.program().to_owned(), spec.get_args().to_vec()));
        on_log(&format!("mocked: {} {:?}", spec.program(), spec.get_args()));
        Ok(CommandOutput {
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(0),
            success: true,
        })
    }
}

#[test]
fn knowledge_repo_clones_links_and_fast_forwards_on_update() {
    let temp = TempDir::new("knowledge");
    let (bare, seed, sha_v1) =
        create_bare_repo_with_file(&temp.0, "principles", "principles/overview.md", "# v1\n");
    let paths = test_paths(&temp.0);
    let installer = Installer::new(&paths, &SystemCommandRunner, &AllAvailable);

    let catalog = Catalog::parse(
        r#"
[[tool]]
id = "coding-principles"
name = "Coding Principles"
repo = "owner/coding-principles"
branch = "main"
kind = "knowledge_repo"
link_subpath = "principles"
"#,
    )
    .expect("catalog should parse");
    let spec = catalog.find("coding-principles").expect("spec exists");
    let mut state = InstalledState::default();
    let mut logs = Vec::new();
    let repo_url = bare.to_string_lossy().into_owned();

    let first = installer
        .install_tool_from_url(spec, &repo_url, &mut state, &mut |line| {
            logs.push(line.to_owned())
        })
        .expect("initial install should succeed");

    assert_eq!(first.commit_sha(), sha_v1);
    let link_path = paths.knowledge_link_path("coding-principles");
    assert_eq!(first.install_path(), Some(link_path.as_path()));
    assert_eq!(
        fs::read_to_string(link_path.join("overview.md")).expect("read linked file"),
        "# v1\n"
    );
    assert_eq!(
        state
            .get("coding-principles")
            .expect("recorded")
            .commit_sha(),
        sha_v1
    );

    let sha_v2 = push_update_commit(&seed, "principles/overview.md", "# v2\n");
    let second = installer
        .install_tool_from_url(spec, &repo_url, &mut state, &mut |line| {
            logs.push(line.to_owned())
        })
        .expect("update should succeed");

    assert_eq!(second.commit_sha(), sha_v2);
    assert_eq!(
        fs::read_to_string(link_path.join("overview.md")).expect("read updated linked file"),
        "# v2\n"
    );
    assert_eq!(
        state
            .get("coding-principles")
            .expect("recorded")
            .commit_sha(),
        sha_v2
    );
}

#[test]
fn cargo_bin_runs_install_post_install_and_clean_target() {
    let temp = TempDir::new("cargo-bin");
    let (bare, _seed, sha) =
        create_bare_repo_with_file(&temp.0, "skillcraft", "Cargo.toml", "[package]\n");
    let paths = test_paths(&temp.0);
    let runner = HybridRunner::new();
    let installer = Installer::new(&paths, &runner, &AllAvailable);

    let catalog = Catalog::parse(
        r#"
[[tool]]
id = "clean-skillcraft"
name = "Clean Skillcraft"
repo = "owner/clean-skillcraft"
branch = "main"
kind = "cargo_bin"
crate_path = "crates/cli"
binary = "clean-skillcraft"
post_install = ["clean-skillcraft", "install"]
clean_target = true
"#,
    )
    .expect("catalog should parse");
    let spec = catalog.find("clean-skillcraft").expect("spec exists");
    let mut state = InstalledState::default();
    let mut logs = Vec::new();
    let repo_url = bare.to_string_lossy().into_owned();

    let result = installer
        .install_tool_from_url(spec, &repo_url, &mut state, &mut |line| {
            logs.push(line.to_owned())
        })
        .expect("cargo_bin install should succeed");

    assert_eq!(result.commit_sha(), sha);
    let expected_crate_path = paths
        .tool_source_dir("clean-skillcraft")
        .join("crates/cli")
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        runner.recorded_commands(),
        vec![
            (
                "cargo".to_owned(),
                vec![
                    "install".to_owned(),
                    "--path".to_owned(),
                    expected_crate_path,
                    "--locked".to_owned(),
                    "--force".to_owned(),
                ],
            ),
            ("clean-skillcraft".to_owned(), vec!["install".to_owned()]),
            ("cargo".to_owned(), vec!["clean".to_owned()]),
        ]
    );
    assert!(state.get("clean-skillcraft").is_some());
}

#[test]
fn script_tool_runs_reinstall_mjs_when_present() {
    let temp = TempDir::new("script-tool");
    let (bare, _seed, sha) = create_bare_repo_with_file(
        &temp.0,
        "dsh-bridge",
        "scripts/reinstall.mjs",
        "console.log('ok');\n",
    );
    let paths = test_paths(&temp.0);
    let runner = HybridRunner::new();
    let installer = Installer::new(&paths, &runner, &AllAvailable);

    let catalog = Catalog::parse(
        r#"
[[tool]]
id = "dsh-bridge"
name = "DSH Bridge"
repo = "owner/dsh-bridge"
branch = "main"
kind = "script_tool"
requires = ["node", "dsh"]
"#,
    )
    .expect("catalog should parse");
    let spec = catalog.find("dsh-bridge").expect("spec exists");
    let mut state = InstalledState::default();
    let repo_url = bare.to_string_lossy().into_owned();

    let result = installer
        .install_tool_from_url(spec, &repo_url, &mut state, &mut |_| {})
        .expect("script_tool install should succeed");

    assert_eq!(result.commit_sha(), sha);
    assert_eq!(
        runner.recorded_commands(),
        vec![("node".to_owned(), vec!["scripts/reinstall.mjs".to_owned()])]
    );
}

#[test]
fn fails_fast_when_required_prerequisite_is_missing() {
    let temp = TempDir::new("missing-prereq");
    let paths = test_paths(&temp.0);
    let runner = HybridRunner::new();
    let prereqs = MissingTool("dsh");
    let installer = Installer::new(&paths, &runner, &prereqs);

    let catalog = Catalog::bundled().expect("bundled catalog");
    let spec = catalog.find("dsh-bridge").expect("dsh-bridge exists");
    let mut state = InstalledState::default();

    let err = installer
        .install_tool(spec, &mut state, &mut |_| {})
        .expect_err("should fail on missing dsh");
    assert!(matches!(
        err,
        InstallError::MissingPrerequisite { tool_id, name }
        if tool_id == "dsh-bridge" && name == "dsh"
    ));
    assert!(!paths.tool_source_dir("dsh-bridge").exists());
    assert!(runner.recorded_commands().is_empty());
}

#[test]
fn cancellation_stops_install_before_cloning() {
    let temp = TempDir::new("cancelled");
    let paths = test_paths(&temp.0);
    let runner = HybridRunner::new();
    let installer = Installer::new(&paths, &runner, &AllAvailable);
    let catalog = Catalog::bundled().expect("bundled catalog");
    let spec = catalog.find("kb").expect("kb exists");
    let mut state = InstalledState::default();
    let cancel = std::sync::atomic::AtomicBool::new(true);

    let err = installer
        .install_tool_cancellable(spec, &mut state, &cancel, Some(true), &mut |_| {})
        .expect_err("should cancel");
    assert!(matches!(err, InstallError::Cancelled { tool_id } if tool_id == "kb"));
    assert!(state.get("kb").is_none());
}

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use launcher_catalog::{Catalog, InstalledState, ToolKind, ToolSpec, ToolSpecDraft};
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

#[test]
fn repo_url_change_switches_origin_even_with_unrelated_histories() {
    let temp = TempDir::new("url-switch");
    let (bare_a, _seed_a, sha_a) =
        create_bare_repo_with_file(&temp.0, "repo-a", "README.md", "from A\n");
    let (bare_b, _seed_b, sha_b) =
        create_bare_repo_with_file(&temp.0, "repo-b", "README.md", "from B\n");
    let paths = test_paths(&temp.0);
    let installer = Installer::new(&paths, &SystemCommandRunner, &AllAvailable);

    let spec = ToolSpec::from_draft(ToolSpecDraft {
        id: "switchable".to_owned(),
        name: "Switchable".to_owned(),
        description: String::new(),
        repo: format!("file://{}", bare_a.display()),
        branch: "main".to_owned(),
        kind: ToolKind::KnowledgeRepo,
        crate_path: None,
        binary: None,
        post_install: Vec::new(),
        clean_target: false,
        link_subpath: None,
        requires: Vec::new(),
        install_command: None,
        working_dir: None,
        icon: None,
    })
    .expect("valid spec");
    let mut state = InstalledState::default();

    let first = installer
        .install_tool(&spec, &mut state, &mut |_| {})
        .expect("install from repo A");
    assert_eq!(first.commit_sha(), sha_a);

    let mut updated_draft = spec.to_draft();
    updated_draft.repo = format!("file://{}", bare_b.display());
    let updated_spec = ToolSpec::from_draft(updated_draft).expect("valid updated spec");

    let second = installer
        .install_tool(&updated_spec, &mut state, &mut |_| {})
        .expect("switch to repo B");
    assert_eq!(second.commit_sha(), sha_b);
    assert_eq!(
        fs::read_to_string(paths.tool_source_dir("switchable").join("README.md"))
            .expect("read README"),
        "from B\n"
    );
    let origin = run_git(
        &paths.tool_source_dir("switchable"),
        &["remote", "get-url", "origin"],
    );
    assert_eq!(origin, format!("file://{}", bare_b.display()));
}

#[test]
fn branch_change_succeeds_on_existing_single_branch_clone() {
    let temp = TempDir::new("branch-switch");
    let (bare, seed, sha_main) =
        create_bare_repo_with_file(&temp.0, "multi-branch", "version.txt", "main\n");
    run_git(&seed, &["checkout", "-b", "develop"]);
    fs::write(seed.join("version.txt"), "develop\n").expect("write develop");
    run_git(&seed, &["add", "."]);
    run_git(&seed, &["commit", "--no-verify", "-m", "feat: develop"]);
    run_git(&seed, &["push", "-u", "origin", "develop"]);
    let sha_dev = run_git(&seed, &["rev-parse", "HEAD"]);

    let paths = test_paths(&temp.0);
    let installer = Installer::new(&paths, &SystemCommandRunner, &AllAvailable);
    let spec_main = ToolSpec::from_draft(ToolSpecDraft {
        id: "multi-branch".to_owned(),
        name: "Multi Branch".to_owned(),
        description: String::new(),
        repo: format!("file://{}", bare.display()),
        branch: "main".to_owned(),
        kind: ToolKind::KnowledgeRepo,
        crate_path: None,
        binary: None,
        post_install: Vec::new(),
        clean_target: false,
        link_subpath: None,
        requires: Vec::new(),
        install_command: None,
        working_dir: None,
        icon: None,
    })
    .expect("valid spec");
    let mut state = InstalledState::default();

    let first = installer
        .install_tool(&spec_main, &mut state, &mut |_| {})
        .expect("install main");
    assert_eq!(first.commit_sha(), sha_main);

    let mut dev_draft = spec_main.to_draft();
    dev_draft.branch = "develop".to_owned();
    let spec_dev = ToolSpec::from_draft(dev_draft).expect("valid dev spec");
    let second = installer
        .install_tool(&spec_dev, &mut state, &mut |_| {})
        .expect("switch to develop");
    assert_eq!(second.commit_sha(), sha_dev);
    assert_eq!(
        fs::read_to_string(paths.tool_source_dir("multi-branch").join("version.txt"))
            .expect("read version"),
        "develop\n"
    );
}

#[test]
fn force_pushed_remote_branch_updates_cleanly() {
    let temp = TempDir::new("force-push");
    let (bare, seed, _sha_v1) =
        create_bare_repo_with_file(&temp.0, "rewritten", "data.txt", "old\n");
    let paths = test_paths(&temp.0);
    let installer = Installer::new(&paths, &SystemCommandRunner, &AllAvailable);
    let spec = ToolSpec::from_draft(ToolSpecDraft {
        id: "rewritten".to_owned(),
        name: "Rewritten".to_owned(),
        description: String::new(),
        repo: format!("file://{}", bare.display()),
        branch: "main".to_owned(),
        kind: ToolKind::KnowledgeRepo,
        crate_path: None,
        binary: None,
        post_install: Vec::new(),
        clean_target: false,
        link_subpath: None,
        requires: Vec::new(),
        install_command: None,
        working_dir: None,
        icon: None,
    })
    .expect("valid spec");
    let mut state = InstalledState::default();

    installer
        .install_tool(&spec, &mut state, &mut |_| {})
        .expect("initial clone");

    fs::write(seed.join("data.txt"), "rewritten\n").expect("rewrite file");
    run_git(&seed, &["add", "."]);
    run_git(
        &seed,
        &["commit", "--amend", "--no-verify", "-m", "amended"],
    );
    run_git(&seed, &["push", "--force", "origin", "main"]);
    let sha_rewritten = run_git(&seed, &["rev-parse", "HEAD"]);

    let updated = installer
        .install_tool(&spec, &mut state, &mut |_| {})
        .expect("force-pushed update should succeed");
    assert_eq!(updated.commit_sha(), sha_rewritten);
    assert_eq!(
        fs::read_to_string(paths.tool_source_dir("rewritten").join("data.txt")).expect("read data"),
        "rewritten\n"
    );
}

#[test]
fn custom_command_executes_shell_in_working_dir_and_enforces_requires() {
    let temp = TempDir::new("custom-cmd");
    let (bare, _seed, sha) =
        create_bare_repo_with_file(&temp.0, "custom-app", "packages/cli/index.js", "// ok\n");
    let paths = test_paths(&temp.0);
    let runner = HybridRunner::new();
    let installer = Installer::new(&paths, &runner, &AllAvailable);

    let spec = ToolSpec::from_draft(ToolSpecDraft {
        id: "custom-app".to_owned(),
        name: "Custom App".to_owned(),
        description: "Private app".to_owned(),
        repo: format!("file://{}", bare.display()),
        branch: "main".to_owned(),
        kind: ToolKind::CustomCommand,
        crate_path: None,
        binary: None,
        post_install: Vec::new(),
        clean_target: false,
        link_subpath: None,
        requires: vec!["python3".to_owned()],
        install_command: Some("npm ci && npm run build".to_owned()),
        working_dir: Some("packages/cli".to_owned()),
        icon: None,
    })
    .expect("valid custom spec");
    let mut state = InstalledState::default();

    let missing_prereq_installer = Installer::new(&paths, &runner, &MissingTool("python3"));
    let err = missing_prereq_installer
        .install_tool(&spec, &mut state, &mut |_| {})
        .expect_err("missing python3 should fail");
    assert!(matches!(
        err,
        InstallError::MissingPrerequisite { tool_id, name }
        if tool_id == "custom-app" && name == "python3"
    ));

    let done = installer
        .install_tool(&spec, &mut state, &mut |_| {})
        .expect("custom command install should succeed");
    assert_eq!(done.commit_sha(), sha);
    let expected_shell = if cfg!(target_os = "windows") {
        (
            "cmd".to_owned(),
            vec!["/C".to_owned(), "npm ci && npm run build".to_owned()],
        )
    } else {
        (
            "sh".to_owned(),
            vec!["-c".to_owned(), "npm ci && npm run build".to_owned()],
        )
    };
    assert_eq!(runner.recorded_commands(), vec![expected_shell]);

    let mut missing_dir_draft = spec.to_draft();
    missing_dir_draft.working_dir = Some("does-not-exist".to_owned());
    let missing_dir_spec = ToolSpec::from_draft(missing_dir_draft).expect("valid draft");
    let dir_err = installer
        .install_tool(&missing_dir_spec, &mut state, &mut |_| {})
        .expect_err("missing working dir should fail");
    assert!(matches!(dir_err, InstallError::MissingWorkingDir { .. }));
}

#[cfg(unix)]
#[test]
fn system_runner_streams_logs_live_and_cancels_shell_process_tree() {
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_trigger = cancel.clone();
    let spec = CommandSpec::shell("echo first-line; sleep 5; echo should-not-run");
    let start = Instant::now();
    let mut seen_first = false;

    let err = SystemCommandRunner
        .run_cancellable(&spec, &cancel, "stream-test", &mut |line| {
            if line.contains("first-line") {
                seen_first = true;
                cancel_trigger.store(true, Ordering::Relaxed);
            }
        })
        .expect_err("should cancel after receiving first live log line");

    assert!(seen_first, "expected first-line before process exited");
    assert!(matches!(err, InstallError::Cancelled { tool_id } if tool_id == "stream-test"));
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "cancellation took too long: {:?}",
        start.elapsed()
    );
}

#[test]
fn uninstall_tool_removes_state_source_and_symlink_safely() {
    let temp = TempDir::new("uninstall");
    let (bare, _seed, _sha) =
        create_bare_repo_with_file(&temp.0, "notes", "notes/index.md", "# hi\n");
    let paths = test_paths(&temp.0);
    let installer = Installer::new(&paths, &SystemCommandRunner, &AllAvailable);
    let spec = ToolSpec::from_draft(ToolSpecDraft {
        id: "notes".to_owned(),
        name: "Notes".to_owned(),
        description: String::new(),
        repo: format!("file://{}", bare.display()),
        branch: "main".to_owned(),
        kind: ToolKind::KnowledgeRepo,
        crate_path: None,
        binary: None,
        post_install: Vec::new(),
        clean_target: false,
        link_subpath: Some("notes".to_owned()),
        requires: Vec::new(),
        install_command: None,
        working_dir: None,
        icon: None,
    })
    .expect("valid spec");
    let mut state = InstalledState::default();

    installer
        .install_tool(&spec, &mut state, &mut |_| {})
        .expect("install notes");
    assert!(paths.tool_source_dir("notes").exists());
    assert!(fs::symlink_metadata(paths.knowledge_link_path("notes")).is_ok());
    assert!(state.get("notes").is_some());

    installer
        .uninstall_tool(&spec, &mut state, true, &mut |_| {})
        .expect("uninstall notes");
    assert!(!paths.tool_source_dir("notes").exists());
    assert!(fs::symlink_metadata(paths.knowledge_link_path("notes")).is_err());
    assert!(state.get("notes").is_none());
}

#[cfg(unix)]
#[test]
fn uninstall_tool_refuses_to_remove_knowledge_symlink_pointing_outside_sources() {
    let temp = TempDir::new("uninstall-external-link");
    let paths = test_paths(&temp.0);
    let installer = Installer::new(&paths, &SystemCommandRunner, &AllAvailable);
    let external_dir = temp.0.join("user-dev").join("notes");
    fs::create_dir_all(&external_dir).expect("create external dir");
    fs::write(external_dir.join("keep.md"), "safe\n").expect("write marker file");

    let link_path = paths.knowledge_link_path("notes");
    fs::create_dir_all(link_path.parent().expect("link parent")).expect("create kb dir");
    std::os::unix::fs::symlink(&external_dir, &link_path).expect("create external symlink");

    let managed_source = paths.tool_source_dir("notes");
    fs::create_dir_all(&managed_source).expect("create managed source dir");

    let spec = ToolSpec::from_draft(ToolSpecDraft {
        id: "notes".to_owned(),
        name: "Notes".to_owned(),
        description: String::new(),
        repo: "owner/notes".to_owned(),
        branch: "main".to_owned(),
        kind: ToolKind::KnowledgeRepo,
        crate_path: None,
        binary: None,
        post_install: Vec::new(),
        clean_target: false,
        link_subpath: None,
        requires: Vec::new(),
        install_command: None,
        working_dir: None,
        icon: None,
    })
    .expect("valid spec");
    let mut state = InstalledState::default();
    state.record(
        "notes",
        launcher_catalog::InstalledRecord::new(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            1_700_000_000,
            Some(link_path.clone()),
        ),
    );
    let mut logs = Vec::new();

    installer
        .uninstall_tool(&spec, &mut state, true, &mut |line| {
            logs.push(line.to_owned())
        })
        .expect("uninstall should skip external link without failing");

    assert!(fs::symlink_metadata(&link_path).is_ok());
    assert_eq!(
        fs::read_to_string(external_dir.join("keep.md")).expect("external data preserved"),
        "safe\n"
    );
    assert!(!managed_source.exists());
    assert!(state.get("notes").is_none());
    assert!(logs.iter().any(|line| line.contains("Skipping removal")));
}

fn clone_external_repo(bare: &Path, root: &Path, name: &str) -> PathBuf {
    let dest = root.join("external").join(name);
    fs::create_dir_all(dest.parent().expect("parent")).expect("create external parent");
    run_git(
        root,
        &[
            "clone",
            "--branch",
            "main",
            bare.to_str().expect("utf8 bare"),
            dest.to_str().expect("utf8 dest"),
        ],
    );
    dest
}

#[test]
fn external_knowledge_subdir_fast_forwards_without_touching_managed_sources() {
    let temp = TempDir::new("ext-kb-ff");
    let (bare, seed, sha_v1) =
        create_bare_repo_with_file(&temp.0, "principles", "principles/overview.md", "# v1\n");
    let external_repo = clone_external_repo(&bare, &temp.0, "coding-principles");
    let external_sub = external_repo.join("principles");
    let sha_v2 = push_update_commit(&seed, "principles/overview.md", "# v2\n");

    let paths = test_paths(&temp.0);
    let installer = Installer::new(&paths, &SystemCommandRunner, &AllAvailable);
    let repo_url = format!("file://{}", bare.display());
    let spec = ToolSpec::from_draft(ToolSpecDraft {
        id: "coding-principles".to_owned(),
        name: "Coding Principles".to_owned(),
        description: String::new(),
        repo: repo_url.clone(),
        branch: "main".to_owned(),
        kind: ToolKind::KnowledgeRepo,
        crate_path: None,
        binary: None,
        post_install: Vec::new(),
        clean_target: false,
        link_subpath: Some("principles".to_owned()),
        requires: Vec::new(),
        install_command: None,
        working_dir: None,
        icon: None,
    })
    .expect("valid spec");

    assert_eq!(run_git(&external_repo, &["rev-parse", "HEAD"]), sha_v1);
    let cancel = AtomicBool::new(false);
    let mut logs = Vec::new();
    let result = installer
        .update_external_tool_from_url_cancellable(
            &spec,
            &repo_url,
            &external_sub,
            &cancel,
            &mut |line| logs.push(line.to_owned()),
        )
        .expect("external fast-forward should succeed");

    assert_eq!(result.commit_sha(), sha_v2);
    assert_eq!(result.install_path(), Some(external_sub.as_path()));
    assert_eq!(
        fs::read_to_string(external_sub.join("overview.md")).expect("read updated file"),
        "# v2\n"
    );
    assert!(!paths.tool_source_dir("coding-principles").exists());
    assert!(!paths.installed_file().exists());
}

#[test]
fn external_cargo_bin_and_custom_command_update_in_place_without_cargo_clean() {
    let temp = TempDir::new("ext-cargo-custom");
    let (bare, seed, _sha_v1) =
        create_bare_repo_with_file(&temp.0, "mytool", "Cargo.toml", "[package]\nname=\"t\"\n");
    let external_repo = clone_external_repo(&bare, &temp.0, "mytool");
    let sha_v2 = push_update_commit(&seed, "README.md", "updated\n");

    let paths = test_paths(&temp.0);
    let runner = HybridRunner::new();
    let installer = Installer::new(&paths, &runner, &AllAvailable);
    let repo_url = format!("file://{}", bare.display());
    let cargo_spec = ToolSpec::from_draft(ToolSpecDraft {
        id: "mytool".to_owned(),
        name: "My Tool".to_owned(),
        description: String::new(),
        repo: repo_url.clone(),
        branch: "main".to_owned(),
        kind: ToolKind::CargoBin,
        crate_path: None,
        binary: Some("mytool".to_owned()),
        post_install: vec!["mytool-post".to_owned(), "--sync".to_owned()],
        clean_target: true,
        link_subpath: None,
        requires: Vec::new(),
        install_command: None,
        working_dir: None,
        icon: None,
    })
    .expect("valid cargo spec");

    let cancel = AtomicBool::new(false);
    let result = installer
        .update_external_tool_from_url_cancellable(
            &cargo_spec,
            &repo_url,
            &external_repo,
            &cancel,
            &mut |_| {},
        )
        .expect("external cargo_bin update should succeed");
    assert_eq!(result.commit_sha(), sha_v2);

    let recorded = runner.recorded_commands();
    assert_eq!(recorded.len(), 2, "expected install + post_install only");
    assert_eq!(recorded[0].0, "cargo");
    assert!(recorded[0].1.iter().any(|arg| arg == "install"));
    assert_eq!(recorded[1].0, "mytool-post");
    assert!(
        !recorded
            .iter()
            .any(|(prog, args)| prog == "cargo" && args.iter().any(|arg| arg == "clean")),
        "external cargo_bin update must never run cargo clean"
    );

    let sha_v3 = push_update_commit(&seed, "README.md", "v3\n");
    let custom_runner = HybridRunner::new();
    let custom_installer = Installer::new(&paths, &custom_runner, &AllAvailable);
    let custom_spec = ToolSpec::from_draft(ToolSpecDraft {
        id: "mycustom".to_owned(),
        name: "My Custom".to_owned(),
        description: String::new(),
        repo: repo_url.clone(),
        branch: "main".to_owned(),
        kind: ToolKind::CustomCommand,
        crate_path: None,
        binary: None,
        post_install: Vec::new(),
        clean_target: false,
        link_subpath: None,
        requires: Vec::new(),
        install_command: Some("make install".to_owned()),
        working_dir: None,
        icon: None,
    })
    .expect("valid custom spec");

    let custom_result = custom_installer
        .update_external_tool_from_url_cancellable(
            &custom_spec,
            &repo_url,
            &external_repo,
            &cancel,
            &mut |_| {},
        )
        .expect("external custom_command update should succeed");
    assert_eq!(custom_result.commit_sha(), sha_v3);
    assert_eq!(custom_runner.recorded_commands().len(), 1);
}

#[test]
fn external_update_blocks_unsafe_repository_states_without_modifying_files() {
    let temp = TempDir::new("ext-safety");
    let (bare, seed, sha_v1) = create_bare_repo_with_file(&temp.0, "safe", "file.txt", "initial\n");
    let (other_bare, _other_seed, _other_sha) =
        create_bare_repo_with_file(&temp.0, "other", "file.txt", "other\n");
    let paths = test_paths(&temp.0);
    let installer = Installer::new(&paths, &SystemCommandRunner, &AllAvailable);
    let repo_url = format!("file://{}", bare.display());
    let spec = ToolSpec::from_draft(ToolSpecDraft {
        id: "safe".to_owned(),
        name: "Safe".to_owned(),
        description: String::new(),
        repo: repo_url.clone(),
        branch: "main".to_owned(),
        kind: ToolKind::KnowledgeRepo,
        crate_path: None,
        binary: None,
        post_install: Vec::new(),
        clean_target: false,
        link_subpath: None,
        requires: Vec::new(),
        install_command: None,
        working_dir: None,
        icon: None,
    })
    .expect("valid spec");
    let cancel = AtomicBool::new(false);

    // 1. Non-git directory
    let non_git = temp.0.join("non-git");
    fs::create_dir_all(&non_git).expect("create non-git");
    let err = installer
        .update_external_tool_from_url_cancellable(&spec, &repo_url, &non_git, &cancel, &mut |_| {})
        .expect_err("non-git dir must be blocked");
    assert!(matches!(err, InstallError::ExternalUpdateBlocked { .. }));

    // Push a remote update for the remaining cases
    let _sha_v2 = push_update_commit(&seed, "file.txt", "remote-v2\n");

    // 2. Dirty working tree
    let dirty_repo = clone_external_repo(&bare, &temp.0, "dirty");
    run_git(&dirty_repo, &["reset", "--hard", &sha_v1]);
    fs::write(dirty_repo.join("file.txt"), "local-edit\n").expect("dirty file");
    let err = installer
        .update_external_tool_from_url_cancellable(
            &spec,
            &repo_url,
            &dirty_repo,
            &cancel,
            &mut |_| {},
        )
        .expect_err("dirty repo must be blocked");
    assert!(matches!(err, InstallError::ExternalUpdateBlocked { .. }));
    assert_eq!(
        fs::read_to_string(dirty_repo.join("file.txt")).expect("read preserved edit"),
        "local-edit\n"
    );

    // 3. Wrong branch
    let branch_repo = clone_external_repo(&bare, &temp.0, "branch");
    run_git(&branch_repo, &["checkout", "-b", "feature/wip", &sha_v1]);
    let err = installer
        .update_external_tool_from_url_cancellable(
            &spec,
            &repo_url,
            &branch_repo,
            &cancel,
            &mut |_| {},
        )
        .expect_err("wrong branch must be blocked");
    assert!(matches!(err, InstallError::ExternalUpdateBlocked { .. }));
    assert_eq!(
        run_git(&branch_repo, &["symbolic-ref", "--short", "HEAD"]),
        "feature/wip"
    );

    // 4. Detached HEAD
    let detached_repo = clone_external_repo(&bare, &temp.0, "detached");
    run_git(&detached_repo, &["checkout", "--detach", &sha_v1]);
    let err = installer
        .update_external_tool_from_url_cancellable(
            &spec,
            &repo_url,
            &detached_repo,
            &cancel,
            &mut |_| {},
        )
        .expect_err("detached HEAD must be blocked");
    assert!(matches!(err, InstallError::ExternalUpdateBlocked { .. }));

    // 5. Diverged local commit (non-fast-forward)
    let diverged_repo = clone_external_repo(&bare, &temp.0, "diverged");
    run_git(&diverged_repo, &["reset", "--hard", &sha_v1]);
    fs::write(diverged_repo.join("local.txt"), "local-commit\n").expect("write local file");
    run_git(&diverged_repo, &["add", "."]);
    run_git(
        &diverged_repo,
        &["commit", "--no-verify", "-m", "chore: local diverge"],
    );
    let local_head = run_git(&diverged_repo, &["rev-parse", "HEAD"]);
    let err = installer
        .update_external_tool_from_url_cancellable(
            &spec,
            &repo_url,
            &diverged_repo,
            &cancel,
            &mut |_| {},
        )
        .expect_err("diverged repo must be blocked");
    assert!(matches!(err, InstallError::ExternalUpdateBlocked { .. }));
    assert_eq!(run_git(&diverged_repo, &["rev-parse", "HEAD"]), local_head);

    // 6. Mismatched origin URL
    let mismatched_repo = clone_external_repo(&other_bare, &temp.0, "mismatched");
    let err = installer
        .update_external_tool_from_url_cancellable(
            &spec,
            &repo_url,
            &mismatched_repo,
            &cancel,
            &mut |_| {},
        )
        .expect_err("mismatched origin must be blocked");
    assert!(matches!(err, InstallError::ExternalUpdateBlocked { .. }));
}

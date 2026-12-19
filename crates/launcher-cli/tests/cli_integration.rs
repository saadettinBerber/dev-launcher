use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const CLI_BIN: &str = env!("CARGO_BIN_EXE_dev-launcher-cli");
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
            "dev-launcher-cli-int-{label}-{}-{seq}-{unique}",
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
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn create_bare_repo(
    root: &Path,
    name: &str,
    file: &str,
    content: &str,
) -> (PathBuf, PathBuf, String) {
    let bare = root.join(format!("{name}.git"));
    let seed = root.join(format!("{name}-seed"));
    fs::create_dir_all(&bare).expect("bare dir");
    fs::create_dir_all(&seed).expect("seed dir");
    run_git(&bare, &["init", "--bare", "-b", "main"]);
    run_git(&seed, &["init", "-b", "main"]);
    run_git(
        &seed,
        &["remote", "add", "origin", bare.to_str().expect("utf8")],
    );
    let path = seed.join(file);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent dir");
    }
    fs::write(&path, content).expect("write file");
    run_git(&seed, &["add", "."]);
    run_git(&seed, &["commit", "--no-verify", "-m", "chore: init"]);
    run_git(&seed, &["push", "-u", "origin", "main"]);
    let sha = run_git(&seed, &["rev-parse", "HEAD"]);
    (bare, seed, sha)
}

fn push_commit(seed: &Path, file: &str, content: &str) -> String {
    fs::write(seed.join(file), content).expect("write file");
    run_git(seed, &["add", "."]);
    run_git(seed, &["commit", "--no-verify", "-m", "feat: update"]);
    run_git(seed, &["push", "origin", "main"]);
    run_git(seed, &["rev-parse", "HEAD"])
}

fn run_cli_bin(
    root: &Path,
    cfg: &Path,
    src: &Path,
    args: &[&str],
) -> (i32, serde_json::Value, String) {
    let output = Command::new(CLI_BIN)
        .env("HOME", root.join("home"))
        .args(["--json", "--config-dir"])
        .arg(cfg)
        .arg("--sources-dir")
        .arg(src)
        .args(args)
        .output()
        .expect("run dev-launcher-cli");
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let json: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("invalid json ({e}): {stdout}\nstderr: {stderr}"));
    (code, json, stderr)
}

#[test]
fn end_to_end_custom_command_lifecycle_over_real_binary() {
    let temp = TempDir::new("e2e-custom");
    let cfg = temp.0.join("cfg");
    let src = temp.0.join("src");
    fs::create_dir_all(temp.0.join("home")).expect("create home");
    let (bare, seed, sha_v1) = create_bare_repo(&temp.0, "demo-app", "marker.txt", "v1\n");
    let repo_url = format!("file://{}", bare.display());
    let install_cmd = if cfg!(target_os = "windows") {
        "echo installed> built.txt"
    } else {
        "echo installed > built.txt"
    };

    let (code, add_json, _) = run_cli_bin(
        &temp.0,
        &cfg,
        &src,
        &[
            "tool",
            "add",
            "--id",
            "demo-app",
            "--name",
            "Demo App",
            "--repo",
            &repo_url,
            "--kind",
            "custom_command",
            "--install-command",
            install_cmd,
        ],
    );
    assert_eq!(code, 0);
    assert_eq!(add_json["data"]["origin"], "custom");

    let (code, show_json, _) = run_cli_bin(&temp.0, &cfg, &src, &["show", "demo-app"]);
    assert_eq!(code, 0);
    assert_eq!(show_json["data"]["installed"], false);

    let (code, inst_json, stderr) = run_cli_bin(&temp.0, &cfg, &src, &["install", "demo-app"]);
    assert_eq!(code, 0);
    assert_eq!(inst_json["data"]["commit_sha"], sha_v1);
    assert!(stderr.contains("[demo-app]"));
    assert!(src.join("demo-app").join("built.txt").is_file());

    let (code, status_v1, _) = run_cli_bin(&temp.0, &cfg, &src, &["status", "demo-app"]);
    assert_eq!(code, 0);
    assert_eq!(status_v1["data"][0]["status"], "up_to_date");

    let sha_v2 = push_commit(&seed, "marker.txt", "v2\n");
    let (code, updates_list, _) =
        run_cli_bin(&temp.0, &cfg, &src, &["list", "--filter", "updates"]);
    assert_eq!(code, 0);
    assert_eq!(updates_list["data"].as_array().expect("array").len(), 1);
    assert_eq!(updates_list["data"][0]["id"], "demo-app");

    let (code, upd_all, _) = run_cli_bin(&temp.0, &cfg, &src, &["update", "--all"]);
    assert_eq!(code, 0);
    assert_eq!(upd_all["data"][0]["status"], "updated");
    assert_eq!(upd_all["data"][0]["commit_sha"], sha_v2);

    let (code, _, _) = run_cli_bin(
        &temp.0,
        &cfg,
        &src,
        &["uninstall", "demo-app", "--remove-source"],
    );
    assert_eq!(code, 0);
    assert!(!src.join("demo-app").exists());

    let (code, _, _) = run_cli_bin(&temp.0, &cfg, &src, &["tool", "remove", "demo-app"]);
    assert_eq!(code, 0);
}

#[test]
fn config_persists_across_invocations_and_error_codes_are_deterministic() {
    let temp = TempDir::new("config-errors");
    let cfg = temp.0.join("cfg");
    let src = temp.0.join("src");
    fs::create_dir_all(temp.0.join("home")).expect("create home");

    let (code, _, _) = run_cli_bin(
        &temp.0,
        &cfg,
        &src,
        &[
            "config",
            "set",
            "--check-interval",
            "45",
            "--clean-target",
            "false",
            "--auto-update",
            "kb=true",
        ],
    );
    assert_eq!(code, 0);

    let (code, cfg_json, _) = run_cli_bin(&temp.0, &cfg, &src, &["config", "get"]);
    assert_eq!(code, 0);
    assert_eq!(cfg_json["data"]["check_interval_minutes"], 45);
    assert_eq!(cfg_json["data"]["clean_target_after_build"], false);
    assert_eq!(cfg_json["data"]["auto_update"]["kb"], true);

    let (code, nf, _) = run_cli_bin(&temp.0, &cfg, &src, &["show", "does-not-exist"]);
    assert_eq!(code, 4);
    assert_eq!(nf["error"]["code"], "tool_not_found");

    let (code, bundled, _) = run_cli_bin(&temp.0, &cfg, &src, &["tool", "remove", "kb"]);
    assert_eq!(code, 2);
    assert_eq!(bundled["error"]["code"], "cannot_delete_bundled_tool");

    let (code, bad_flag, _) = run_cli_bin(&temp.0, &cfg, &src, &["--no-such-flag"]);
    assert_eq!(code, 2);
    assert_eq!(bad_flag["error"]["code"], "invalid_arguments");
}

mod archive;
mod linux;
mod macos;
mod metadata;
mod windows;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use metadata::{APP_BINARY, BUNDLE_NAME, CLI_BINARY, ICON_PNG_512_REL_PATH};

#[derive(Debug, PartialEq, Eq)]
enum Task {
    Help,
    VerifyTag {
        tag: String,
    },
    Package {
        target: Option<String>,
        dist: PathBuf,
        build: bool,
        require_installers: bool,
    },
    InstallApp {
        build: bool,
        dest: Option<PathBuf>,
    },
    Checksums {
        dir: PathBuf,
    },
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match parse_args(&args).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(task: Task) -> Result<(), String> {
    match task {
        Task::Help => {
            print_usage();
            Ok(())
        }
        Task::VerifyTag { tag } => {
            let root = metadata::repo_root()?;
            metadata::verify_release_tag(&root, &tag)?;
            println!("Verified release tag '{tag}' matches workspace version.");
            Ok(())
        }
        Task::Package {
            target,
            dist,
            build,
            require_installers,
        } => run_package(target.as_deref(), &dist, build, require_installers),
        Task::InstallApp { build, dest } => run_install_app(build, dest.as_deref()),
        Task::Checksums { dir } => run_checksums(&dir),
    }
}

fn run_package(
    explicit_target: Option<&str>,
    dist_dir: &Path,
    force_build: bool,
    require_installers: bool,
) -> Result<(), String> {
    let root = metadata::repo_root()?;
    let target = match explicit_target {
        Some(triple) => triple.to_owned(),
        None => metadata::host_target_triple()?.to_owned(),
    };
    let release_dir = metadata::release_dir_for(&root, explicit_target);
    let app_bin_name = metadata::binary_filename(APP_BINARY, &target);
    let cli_bin_name = metadata::binary_filename(CLI_BINARY, &target);
    let app_bin_path = release_dir.join(&app_bin_name);
    let cli_bin_path = release_dir.join(&cli_bin_name);

    if force_build || !app_bin_path.is_file() || !cli_bin_path.is_file() {
        build_release_packages(&root, explicit_target, &[APP_BINARY, "launcher-cli"])?;
    }

    if !app_bin_path.is_file() {
        return Err(format!("Missing binary: {}", app_bin_path.display()));
    }
    if !cli_bin_path.is_file() {
        return Err(format!("Missing binary: {}", cli_bin_path.display()));
    }

    let created = if metadata::is_windows_target(&target) {
        let version = metadata::read_workspace_version(&root)?;
        windows::package_windows_archives(&windows::WindowsPackageRequest {
            repo_root: &root,
            release_dir: &release_dir,
            target: &target,
            version: &version,
            dist_dir,
            require_installers,
        })?
    } else {
        package_unix_archives(&UnixPackageRequest {
            root: &root,
            target: &target,
            app_bin_path: &app_bin_path,
            cli_bin_path: &cli_bin_path,
            dist_dir,
            require_installers,
        })?
    };

    for path in created {
        println!("Packaged: {}", path.display());
    }
    Ok(())
}

struct UnixPackageRequest<'a> {
    root: &'a Path,
    target: &'a str,
    app_bin_path: &'a Path,
    cli_bin_path: &'a Path,
    dist_dir: &'a Path,
    require_installers: bool,
}

fn package_unix_archives(req: &UnixPackageRequest<'_>) -> Result<Vec<PathBuf>, String> {
    let mut created = Vec::new();

    let app_archive = req
        .dist_dir
        .join(format!("{APP_BINARY}-{}.tar.gz", req.target));
    archive::write_tar_gz_single_file(req.app_bin_path, APP_BINARY, 0o755, &app_archive)?;
    created.push(app_archive);

    let cli_archive = req
        .dist_dir
        .join(format!("{CLI_BINARY}-{}.tar.gz", req.target));
    archive::write_tar_gz_single_file(req.cli_bin_path, CLI_BINARY, 0o755, &cli_archive)?;
    created.push(cli_archive);

    let icon_source = req.root.join(ICON_PNG_512_REL_PATH);
    let version = metadata::read_workspace_version(req.root)?;

    if metadata::is_macos_target(req.target) && cfg!(target_os = "macos") {
        let temp_root = TempDirGuard::create("dev-launcher-pkg")?;
        let bundle_dir = temp_root.path().join(BUNDLE_NAME);
        macos::build_app_bundle(req.app_bin_path, &icon_source, &version, &bundle_dir)?;
        let bundle_archive = req
            .dist_dir
            .join(format!("dev-launcher-app-{}.tar.gz", req.target));
        archive::write_tar_gz_dir(&bundle_dir, BUNDLE_NAME, &bundle_archive)?;
        created.push(bundle_archive);

        let dmg_path = req.dist_dir.join(macos::dmg_filename(&version, req.target));
        let built_dmg = macos::build_dmg_installer(&bundle_dir, &dmg_path)?;
        created.push(built_dmg);
    }

    if metadata::is_linux_target(req.target) {
        let desktop_archive = req
            .dist_dir
            .join(format!("dev-launcher-desktop-{}.tar.gz", req.target));
        linux::package_linux_desktop_bundle(
            req.app_bin_path,
            req.root,
            &version,
            &desktop_archive,
        )?;
        created.push(desktop_archive);

        let linux_input = linux::LinuxPackageInput {
            binary_path: req.app_bin_path,
            repo_root: req.root,
            target: req.target,
            version: &version,
        };
        let require_tools = req.require_installers && cfg!(target_os = "linux");

        let deb_path = req
            .dist_dir
            .join(linux::deb_filename(&version, req.target)?);
        if let Some(built_deb) = linux::build_deb_package(&linux_input, &deb_path, require_tools)? {
            created.push(built_deb);
        }

        let appimage_path = req
            .dist_dir
            .join(linux::appimage_filename(&version, req.target)?);
        if let Some(built_appimage) =
            linux::build_appimage_package(&linux_input, &appimage_path, require_tools)?
        {
            created.push(built_appimage);
        }
    }

    Ok(created)
}

fn run_install_app(force_build: bool, dest_dir: Option<&Path>) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("'install-app' is only supported on macOS".to_owned());
    }

    let root = metadata::repo_root()?;
    let release_dir = metadata::release_dir_for(&root, None);
    let app_bin_path = release_dir.join(APP_BINARY);
    if force_build || !app_bin_path.is_file() {
        build_release_packages(&root, None, &[APP_BINARY])?;
    }

    let icon_source = root.join(ICON_PNG_512_REL_PATH);
    let version = metadata::read_workspace_version(&root)?;
    let temp_root = TempDirGuard::create("dev-launcher-install")?;
    let bundle_dir = temp_root.path().join(BUNDLE_NAME);
    macos::build_app_bundle(&app_bin_path, &icon_source, &version, &bundle_dir)?;
    let installed_path = macos::install_app_bundle(&bundle_dir, dest_dir)?;
    println!(
        "Installed: {} (version {version})",
        installed_path.display()
    );
    Ok(())
}

fn run_checksums(dist_dir: &Path) -> Result<(), String> {
    let output_file = dist_dir.join("SHA256SUMS.txt");
    let contents = archive::generate_checksums(dist_dir, &output_file)?;
    print!("{contents}");
    Ok(())
}

fn build_release_packages(
    root: &Path,
    target: Option<&str>,
    packages: &[&str],
) -> Result<(), String> {
    let mut command = Command::new("cargo");
    command
        .arg("build")
        .arg("--release")
        .arg("--locked")
        .arg("--manifest-path")
        .arg(root.join("Cargo.toml"));
    for package in packages {
        command.arg("-p").arg(package);
    }
    if let Some(triple) = target {
        command.arg("--target").arg(triple);
    }

    if env::var_os("DEV_LAUNCHER_BUILD_SHA").is_none()
        && let Some(sha) = git_head_sha(root)
    {
        command.env("DEV_LAUNCHER_BUILD_SHA", sha);
    }

    let status = command
        .status()
        .map_err(|err| format!("Failed to invoke cargo build: {err}"))?;
    if !status.success() {
        return Err(format!("cargo build failed with status {status}"));
    }
    Ok(())
}

fn git_head_sha(root: &Path) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let sha = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!sha.is_empty()).then_some(sha)
}

fn parse_args(args: &[String]) -> Result<Task, String> {
    let Some(command) = args.first().map(String::as_str) else {
        return Ok(Task::Help);
    };
    match command {
        "-h" | "--help" | "help" => Ok(Task::Help),
        "verify-tag" => parse_verify_tag(&args[1..]),
        "package" => parse_package(&args[1..]),
        "install-app" => parse_install_app(&args[1..]),
        "checksums" => parse_checksums(&args[1..]),
        other => Err(format!(
            "Unknown command '{other}'. Run 'cargo xtask --help' for usage."
        )),
    }
}

fn parse_verify_tag(args: &[String]) -> Result<Task, String> {
    if args.len() == 1 && matches!(args[0].as_str(), "-h" | "--help") {
        return Ok(Task::Help);
    }
    let Some(tag) = args.first().filter(|value| !value.trim().is_empty()) else {
        return Err("Usage: cargo xtask verify-tag <tag>".to_owned());
    };
    if args.len() > 1 {
        return Err(format!("Unexpected argument '{}'", args[1]));
    }
    Ok(Task::VerifyTag {
        tag: tag.to_owned(),
    })
}

fn parse_package(args: &[String]) -> Result<Task, String> {
    let mut target = None;
    let mut dist = PathBuf::from("dist");
    let mut build = false;
    let mut require_installers = false;

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => return Ok(Task::Help),
            "--build" => build = true,
            "--require-installers" => require_installers = true,
            "--target" => target = Some(next_value(args, &mut index, "--target")?),
            "--dist" => dist = PathBuf::from(next_value(args, &mut index, "--dist")?),
            flag => return Err(format!("Unknown option '{flag}' for 'package'")),
        }
        index += 1;
    }

    Ok(Task::Package {
        target,
        dist,
        build,
        require_installers,
    })
}

fn parse_install_app(args: &[String]) -> Result<Task, String> {
    let mut build = false;
    let mut dest = None;

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => return Ok(Task::Help),
            "--build" => build = true,
            "--dest" => dest = Some(PathBuf::from(next_value(args, &mut index, "--dest")?)),
            flag => return Err(format!("Unknown option '{flag}' for 'install-app'")),
        }
        index += 1;
    }

    Ok(Task::InstallApp { build, dest })
}

fn parse_checksums(args: &[String]) -> Result<Task, String> {
    let mut dir = PathBuf::from("dist");

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => return Ok(Task::Help),
            "--dir" => dir = PathBuf::from(next_value(args, &mut index, "--dir")?),
            flag => return Err(format!("Unknown option '{flag}' for 'checksums'")),
        }
        index += 1;
    }

    Ok(Task::Checksums { dir })
}

fn next_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .ok_or_else(|| format!("{flag} requires a non-empty value"))
}

fn print_usage() {
    println!(
        "{}",
        concat!(
            "Usage: cargo xtask <command> [options]\n",
            "\n",
            "Commands:\n",
            "  verify-tag <tag>                                      Verify tag matches [workspace.package] version\n",
            "  package [--target <triple>] [--dist <dir>] [--build] [--require-installers]  Package release archives and native desktop installers\n",
            "  install-app [--build] [--dest <dir>]                  Build and install Dev Launcher.app (macOS only)\n",
            "  checksums [--dir <dist>]                              Generate SHA256SUMS.txt (default: dist)",
        )
    );
}

pub(crate) struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    pub(crate) fn create(prefix: &str) -> Result<Self, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path)
            .map_err(|err| format!("Failed to create temp dir {}: {err}", path.display()))?;
        Ok(Self { path })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.path).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn parses_all_supported_commands_and_flags() {
        assert_eq!(parse_args(&[]), Ok(Task::Help));
        assert_eq!(parse_args(&strings(&["--help"])), Ok(Task::Help));
        assert_eq!(
            parse_args(&strings(&["verify-tag", "v0.1.0"])),
            Ok(Task::VerifyTag {
                tag: "v0.1.0".to_owned(),
            })
        );
        assert_eq!(
            parse_args(&strings(&["package"])),
            Ok(Task::Package {
                target: None,
                dist: PathBuf::from("dist"),
                build: false,
                require_installers: false,
            })
        );
        assert_eq!(
            parse_args(&strings(&[
                "package",
                "--target",
                "aarch64-apple-darwin",
                "--dist",
                "out/dist",
                "--build",
                "--require-installers",
            ])),
            Ok(Task::Package {
                target: Some("aarch64-apple-darwin".to_owned()),
                dist: PathBuf::from("out/dist"),
                build: true,
                require_installers: true,
            })
        );
        assert_eq!(
            parse_args(&strings(&["install-app", "--build", "--dest", "/tmp/apps"])),
            Ok(Task::InstallApp {
                build: true,
                dest: Some(PathBuf::from("/tmp/apps")),
            })
        );
        assert_eq!(
            parse_args(&strings(&["checksums", "--dir", "release-dist"])),
            Ok(Task::Checksums {
                dir: PathBuf::from("release-dist"),
            })
        );
    }

    #[test]
    fn rejects_invalid_commands_and_missing_flag_values() {
        assert!(parse_args(&strings(&["unknown"])).is_err());
        assert!(parse_args(&strings(&["verify-tag"])).is_err());
        assert!(parse_args(&strings(&["verify-tag", "v0.1.0", "extra"])).is_err());
        assert!(parse_args(&strings(&["package", "--target"])).is_err());
        assert!(parse_args(&strings(&["package", "--dist", "  "])).is_err());
        assert!(parse_args(&strings(&["install-app", "--dest"])).is_err());
        assert!(parse_args(&strings(&["checksums", "--dir"])).is_err());
    }
}

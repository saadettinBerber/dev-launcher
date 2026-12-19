use std::path::Path;
use std::process::{Command, Stdio};

use semver::Version;

use crate::error::SelfUpdateError;

pub const DEFAULT_GITHUB_REPO: &str = "saadettinBerber/dev-launcher";
pub const DEFAULT_GIT_URL: &str = "https://github.com/saadettinBerber/dev-launcher.git";
pub const DEFAULT_BRANCH: &str = "main";
pub const BINARY_BASENAME: &str = "launcher-app";
pub const CLI_BINARY_BASENAME: &str = "dev-launcher-cli";
pub const CLI_CRATE_NAME: &str = "launcher-cli";
pub const CHECKSUMS_ASSET_NAME: &str = "SHA256SUMS.txt";
pub const SELF_TOOL_ID: &str = "dev-launcher";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UpdateComponent {
    #[default]
    DesktopApp,
    Cli,
}

impl UpdateComponent {
    pub fn cargo_package(self) -> &'static str {
        match self {
            Self::DesktopApp => BINARY_BASENAME,
            Self::Cli => CLI_CRATE_NAME,
        }
    }

    pub fn binary_basename(self) -> &'static str {
        match self {
            Self::DesktopApp => BINARY_BASENAME,
            Self::Cli => CLI_BINARY_BASENAME,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::DesktopApp => SELF_TOOL_ID,
            Self::Cli => CLI_BINARY_BASENAME,
        }
    }

    pub fn asset_name(self, target: PlatformTarget) -> String {
        let ext = if target.is_zip() { "zip" } else { "tar.gz" };
        format!(
            "{}-{}.{ext}",
            self.binary_basename(),
            target.target_triple()
        )
    }

    pub fn binary_filename(self, target: PlatformTarget) -> &'static str {
        self.binary_filename_for_zip(target.is_zip())
    }

    pub fn binary_filename_for_zip(self, is_zip: bool) -> &'static str {
        match (self, is_zip) {
            (Self::DesktopApp, true) => "launcher-app.exe",
            (Self::DesktopApp, false) => BINARY_BASENAME,
            (Self::Cli, true) => "dev-launcher-cli.exe",
            (Self::Cli, false) => CLI_BINARY_BASENAME,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildInfo {
    pub version: Version,
    pub commit_sha: Option<String>,
    pub is_debug_build: bool,
}

impl BuildInfo {
    pub fn from_compile_env(
        version_str: &str,
        sha: Option<&str>,
        is_debug: bool,
    ) -> Result<Self, SelfUpdateError> {
        let version =
            Version::parse(version_str).map_err(|err| SelfUpdateError::InvalidVersion {
                raw: version_str.to_owned(),
                reason: err.to_string(),
            })?;
        let commit_sha = sha.and_then(normalize_commit_sha);
        Ok(Self {
            version,
            commit_sha,
            is_debug_build: is_debug,
        })
    }
}

pub fn normalize_commit_sha(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let valid_len = (7..=40).contains(&trimmed.len());
    let all_hex = trimmed.bytes().all(|byte| byte.is_ascii_hexdigit());
    (valid_len && all_hex).then(|| trimmed.to_ascii_lowercase())
}

pub fn commit_shas_match(local: Option<&str>, remote: &str) -> bool {
    let Some(local_norm) = local.and_then(normalize_commit_sha) else {
        return false;
    };
    let Some(remote_norm) = normalize_commit_sha(remote) else {
        return false;
    };
    if local_norm == remote_norm {
        return true;
    }
    let (shorter, longer) = if local_norm.len() <= remote_norm.len() {
        (&local_norm, &remote_norm)
    } else {
        (&remote_norm, &local_norm)
    };
    shorter.len() >= 7 && longer.starts_with(shorter.as_str())
}

pub fn parse_cli_version_output(raw: &str) -> Option<BuildInfo> {
    let line = raw.lines().find(|entry| !entry.trim().is_empty())?.trim();
    let mut parts = line.split_whitespace();
    let _bin_name = parts.next()?;
    let version_token = parts.next()?;
    let version_str = version_token.strip_prefix('v').unwrap_or(version_token);
    let version = Version::parse(version_str).ok()?;
    let commit_sha = parts
        .next()
        .map(|token| token.trim_matches(|ch: char| matches!(ch, '(' | ')' | ',')))
        .and_then(normalize_commit_sha);
    Some(BuildInfo {
        version,
        commit_sha,
        is_debug_build: false,
    })
}

pub fn probe_cli_build_info(binary_path: &Path) -> Option<BuildInfo> {
    let output = Command::new(binary_path)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if let Some(info) = parse_cli_version_output(&stdout) {
        return Some(info);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_cli_version_output(&stderr)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformTarget {
    MacOsAarch64,
    MacOsX86_64,
    LinuxX86_64,
    LinuxAarch64,
    WindowsX86_64,
}

impl PlatformTarget {
    pub fn current() -> Option<Self> {
        Self::from_os_arch(std::env::consts::OS, std::env::consts::ARCH)
    }

    pub fn from_os_arch(os: &str, arch: &str) -> Option<Self> {
        match (os, arch) {
            ("macos", "aarch64") => Some(Self::MacOsAarch64),
            ("macos", "x86_64") => Some(Self::MacOsX86_64),
            ("linux", "x86_64") => Some(Self::LinuxX86_64),
            ("linux", "aarch64") => Some(Self::LinuxAarch64),
            ("windows", "x86_64") => Some(Self::WindowsX86_64),
            _ => None,
        }
    }

    pub fn target_triple(self) -> &'static str {
        match self {
            Self::MacOsAarch64 => "aarch64-apple-darwin",
            Self::MacOsX86_64 => "x86_64-apple-darwin",
            Self::LinuxX86_64 => "x86_64-unknown-linux-gnu",
            Self::LinuxAarch64 => "aarch64-unknown-linux-gnu",
            Self::WindowsX86_64 => "x86_64-pc-windows-msvc",
        }
    }

    pub fn asset_name(self) -> String {
        UpdateComponent::DesktopApp.asset_name(self)
    }

    pub fn binary_filename(self) -> &'static str {
        UpdateComponent::DesktopApp.binary_filename(self)
    }

    pub fn is_zip(self) -> bool {
        matches!(self, Self::WindowsX86_64)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UpdateCheckStrategy {
    #[default]
    ReleaseWithSourceFallback,
    SourceBranchOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfUpdateConfig {
    pub github_repo: String,
    pub git_url: String,
    pub branch: String,
    pub clean_target: bool,
    pub target: Option<PlatformTarget>,
    pub strategy: UpdateCheckStrategy,
    pub component: UpdateComponent,
}

impl Default for SelfUpdateConfig {
    fn default() -> Self {
        Self {
            github_repo: DEFAULT_GITHUB_REPO.to_owned(),
            git_url: DEFAULT_GIT_URL.to_owned(),
            branch: DEFAULT_BRANCH.to_owned(),
            clean_target: true,
            target: PlatformTarget::current(),
            strategy: UpdateCheckStrategy::default(),
            component: UpdateComponent::default(),
        }
    }
}

impl SelfUpdateConfig {
    pub fn latest_release_api_url(&self) -> String {
        format!(
            "https://api.github.com/repos/{}/releases/latest",
            self.github_repo
        )
    }

    pub fn with_clean_target(mut self, clean_target: bool) -> Self {
        self.clean_target = clean_target;
        self
    }

    pub fn with_strategy(mut self, strategy: UpdateCheckStrategy) -> Self {
        self.strategy = strategy;
        self
    }

    pub fn with_component(mut self, component: UpdateComponent) -> Self {
        self.component = component;
        self
    }
}

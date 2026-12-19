use semver::Version;

use crate::error::SelfUpdateError;

pub const DEFAULT_GITHUB_REPO: &str = "saadettinBerber/dev-launcher";
pub const DEFAULT_GIT_URL: &str = "https://github.com/saadettinBerber/dev-launcher.git";
pub const DEFAULT_BRANCH: &str = "main";
pub const BINARY_BASENAME: &str = "launcher-app";
pub const CHECKSUMS_ASSET_NAME: &str = "SHA256SUMS.txt";
pub const SELF_TOOL_ID: &str = "dev-launcher";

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
        let ext = if self.is_zip() { "zip" } else { "tar.gz" };
        format!("{BINARY_BASENAME}-{}.{ext}", self.target_triple())
    }

    pub fn binary_filename(self) -> &'static str {
        if self.is_zip() {
            "launcher-app.exe"
        } else {
            BINARY_BASENAME
        }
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
}

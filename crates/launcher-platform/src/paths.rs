use std::path::{Path, PathBuf};

use crate::error::PlatformError;

const APP_DIR_NAME: &str = "dev-launcher";
const SOURCES_DIR_NAME: &str = "sources";
const INSTALLED_FILE_NAME: &str = "installed.json";
const SETTINGS_FILE_NAME: &str = "settings.json";
const USER_CATALOG_FILE_NAME: &str = "user_catalog.json";
const ICONS_DIR_NAME: &str = "icons";
const KNOWLEDGE_BANK_DIR_NAME: &str = "knowledge-bank";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetOs {
    MacOs,
    Linux,
    Windows,
}

impl TargetOs {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemBaseDirs {
    pub home: PathBuf,
    pub config: PathBuf,
    pub data_local: PathBuf,
}

impl SystemBaseDirs {
    pub fn detect() -> Result<Self, PlatformError> {
        let home = dirs::home_dir().ok_or(PlatformError::MissingHomeDir)?;
        let config = dirs::config_dir().ok_or(PlatformError::MissingConfigDir)?;
        let data_local = dirs::data_local_dir().ok_or(PlatformError::MissingDataDir)?;
        Ok(Self {
            home,
            config,
            data_local,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherPaths {
    sources_dir: PathBuf,
    config_dir: PathBuf,
    installed_file: PathBuf,
    settings_file: PathBuf,
    user_catalog_file: PathBuf,
    icons_dir: PathBuf,
    bin_dir: PathBuf,
    knowledge_bank_dir: PathBuf,
}

impl LauncherPaths {
    pub fn for_os_with_overrides(
        os: TargetOs,
        base: &SystemBaseDirs,
        config_override: Option<PathBuf>,
        sources_override: Option<PathBuf>,
    ) -> Self {
        let config_dir = config_override
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| base.config.join(APP_DIR_NAME));
        let sources_dir = sources_override
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| base.data_local.join(APP_DIR_NAME).join(SOURCES_DIR_NAME));
        let installed_file = config_dir.join(INSTALLED_FILE_NAME);
        let settings_file = config_dir.join(SETTINGS_FILE_NAME);
        let user_catalog_file = config_dir.join(USER_CATALOG_FILE_NAME);
        let icons_dir = config_dir.join(ICONS_DIR_NAME);
        let bin_dir = base.home.join(".cargo").join("bin");
        let knowledge_bank_dir = match os {
            TargetOs::MacOs | TargetOs::Linux => base
                .home
                .join(".local")
                .join("share")
                .join(KNOWLEDGE_BANK_DIR_NAME),
            TargetOs::Windows => base.data_local.join(KNOWLEDGE_BANK_DIR_NAME),
        };

        Self {
            sources_dir,
            config_dir,
            installed_file,
            settings_file,
            user_catalog_file,
            icons_dir,
            bin_dir,
            knowledge_bank_dir,
        }
    }

    pub fn for_os(os: TargetOs, base: &SystemBaseDirs, sources_override: Option<PathBuf>) -> Self {
        Self::for_os_with_overrides(os, base, None, sources_override)
    }

    pub fn detect_with_overrides(
        config_override: Option<PathBuf>,
        sources_override: Option<PathBuf>,
    ) -> Result<Self, PlatformError> {
        let base = SystemBaseDirs::detect()?;
        Ok(Self::for_os_with_overrides(
            TargetOs::current(),
            &base,
            config_override,
            sources_override,
        ))
    }

    pub fn detect(sources_override: Option<PathBuf>) -> Result<Self, PlatformError> {
        Self::detect_with_overrides(None, sources_override)
    }

    pub fn sources_dir(&self) -> &Path {
        &self.sources_dir
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn installed_file(&self) -> &Path {
        &self.installed_file
    }

    pub fn settings_file(&self) -> &Path {
        &self.settings_file
    }

    pub fn user_catalog_file(&self) -> &Path {
        &self.user_catalog_file
    }

    pub fn icons_dir(&self) -> &Path {
        &self.icons_dir
    }

    pub fn tool_icon_path(&self, file_name: &str) -> PathBuf {
        self.icons_dir.join(file_name)
    }

    pub fn bin_dir(&self) -> &Path {
        &self.bin_dir
    }

    pub fn knowledge_bank_dir(&self) -> &Path {
        &self.knowledge_bank_dir
    }

    pub fn tool_source_dir(&self, tool_id: &str) -> PathBuf {
        self.sources_dir.join(tool_id)
    }

    pub fn knowledge_link_path(&self, tool_id: &str) -> PathBuf {
        self.knowledge_bank_dir.join(tool_id)
    }
}

#[cfg(test)]
mod tests {
    use super::{LauncherPaths, SystemBaseDirs, TargetOs};
    use std::path::{Path, PathBuf};

    fn sample_base(root: &str) -> SystemBaseDirs {
        SystemBaseDirs {
            home: PathBuf::from(format!("{root}/home")),
            config: PathBuf::from(format!("{root}/config")),
            data_local: PathBuf::from(format!("{root}/data")),
        }
    }

    #[test]
    fn resolves_macos_default_paths() {
        let base = sample_base("/Users/dev");
        let paths = LauncherPaths::for_os(TargetOs::MacOs, &base, None);

        assert_eq!(
            paths.sources_dir(),
            Path::new("/Users/dev/data/dev-launcher/sources")
        );
        assert_eq!(
            paths.config_dir(),
            Path::new("/Users/dev/config/dev-launcher")
        );
        assert_eq!(
            paths.installed_file(),
            Path::new("/Users/dev/config/dev-launcher/installed.json")
        );
        assert_eq!(
            paths.settings_file(),
            Path::new("/Users/dev/config/dev-launcher/settings.json")
        );
        assert_eq!(
            paths.user_catalog_file(),
            Path::new("/Users/dev/config/dev-launcher/user_catalog.json")
        );
        assert_eq!(
            paths.icons_dir(),
            Path::new("/Users/dev/config/dev-launcher/icons")
        );
        assert_eq!(
            paths.tool_icon_path("kb-123.png"),
            Path::new("/Users/dev/config/dev-launcher/icons/kb-123.png")
        );
        assert_eq!(paths.bin_dir(), Path::new("/Users/dev/home/.cargo/bin"));
        assert_eq!(
            paths.knowledge_bank_dir(),
            Path::new("/Users/dev/home/.local/share/knowledge-bank")
        );
        assert_eq!(
            paths.tool_source_dir("kb"),
            Path::new("/Users/dev/data/dev-launcher/sources/kb")
        );
        assert_eq!(
            paths.knowledge_link_path("coding-principles"),
            Path::new("/Users/dev/home/.local/share/knowledge-bank/coding-principles")
        );
    }

    #[test]
    fn resolves_linux_default_paths() {
        let base = sample_base("/home/dev");
        let paths = LauncherPaths::for_os(TargetOs::Linux, &base, None);

        assert_eq!(
            paths.sources_dir(),
            Path::new("/home/dev/data/dev-launcher/sources")
        );
        assert_eq!(
            paths.knowledge_bank_dir(),
            Path::new("/home/dev/home/.local/share/knowledge-bank")
        );
        assert_eq!(
            paths.user_catalog_file(),
            Path::new("/home/dev/config/dev-launcher/user_catalog.json")
        );
        assert_eq!(
            paths.icons_dir(),
            Path::new("/home/dev/config/dev-launcher/icons")
        );
    }

    #[test]
    fn resolves_windows_default_paths() {
        let base = sample_base("C:/Users/dev");
        let paths = LauncherPaths::for_os(TargetOs::Windows, &base, None);

        assert_eq!(
            paths.sources_dir(),
            Path::new("C:/Users/dev/data/dev-launcher/sources")
        );
        assert_eq!(
            paths.knowledge_bank_dir(),
            Path::new("C:/Users/dev/data/knowledge-bank")
        );
        assert_eq!(
            paths.user_catalog_file(),
            Path::new("C:/Users/dev/config/dev-launcher/user_catalog.json")
        );
        assert_eq!(
            paths.icons_dir(),
            Path::new("C:/Users/dev/config/dev-launcher/icons")
        );
    }

    #[test]
    fn honors_sources_dir_override() {
        let base = sample_base("/Users/dev");
        let custom = PathBuf::from("/opt/custom-sources");
        let paths = LauncherPaths::for_os(TargetOs::MacOs, &base, Some(custom.clone()));

        assert_eq!(paths.sources_dir(), custom.as_path());
        assert_eq!(
            paths.tool_source_dir("law-of-demeter"),
            Path::new("/opt/custom-sources/law-of-demeter")
        );
    }

    #[test]
    fn ignores_empty_sources_dir_override() {
        let base = sample_base("/Users/dev");
        let paths = LauncherPaths::for_os(TargetOs::MacOs, &base, Some(PathBuf::new()));

        assert_eq!(
            paths.sources_dir(),
            Path::new("/Users/dev/data/dev-launcher/sources")
        );
    }

    #[test]
    fn honors_config_dir_override_and_ignores_empty() {
        let base = sample_base("/Users/dev");
        let custom_cfg = PathBuf::from("/tmp/isolated-cfg");
        let paths =
            LauncherPaths::for_os_with_overrides(TargetOs::MacOs, &base, Some(custom_cfg), None);

        assert_eq!(paths.config_dir(), Path::new("/tmp/isolated-cfg"));
        assert_eq!(
            paths.settings_file(),
            Path::new("/tmp/isolated-cfg/settings.json")
        );
        assert_eq!(
            paths.installed_file(),
            Path::new("/tmp/isolated-cfg/installed.json")
        );
        assert_eq!(
            paths.user_catalog_file(),
            Path::new("/tmp/isolated-cfg/user_catalog.json")
        );
        assert_eq!(paths.icons_dir(), Path::new("/tmp/isolated-cfg/icons"));

        let empty_override = LauncherPaths::for_os_with_overrides(
            TargetOs::MacOs,
            &base,
            Some(PathBuf::new()),
            None,
        );
        assert_eq!(
            empty_override.config_dir(),
            Path::new("/Users/dev/config/dev-launcher")
        );
    }
}

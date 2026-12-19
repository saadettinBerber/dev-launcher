use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::CatalogError;

static TMP_WRITE_COUNTER: AtomicU64 = AtomicU64::new(0);

pub const DEFAULT_ACCENT: &str = "blue";
pub const DEFAULT_CHECK_INTERVAL_MINUTES: u32 = 30;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    System,
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    #[default]
    Grid,
    Table,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelfUpdateChannelPreference {
    #[default]
    Release,
    Main,
}

fn default_accent() -> String {
    DEFAULT_ACCENT.to_owned()
}

fn default_check_interval_minutes() -> u32 {
    DEFAULT_CHECK_INTERVAL_MINUTES
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledRecord {
    commit_sha: String,
    installed_at_unix: u64,
    install_path: Option<PathBuf>,
}

impl InstalledRecord {
    pub fn new(
        commit_sha: impl Into<String>,
        installed_at_unix: u64,
        install_path: Option<PathBuf>,
    ) -> Self {
        Self {
            commit_sha: commit_sha.into(),
            installed_at_unix,
            install_path,
        }
    }

    pub fn commit_sha(&self) -> &str {
        &self.commit_sha
    }

    pub fn installed_at_unix(&self) -> u64 {
        self.installed_at_unix
    }

    pub fn install_path(&self) -> Option<&Path> {
        self.install_path.as_deref()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledState {
    #[serde(default)]
    tools: BTreeMap<String, InstalledRecord>,
}

impl InstalledState {
    pub fn load_or_default(path: &Path) -> Result<Self, CatalogError> {
        load_json_or_default(path)
    }

    pub fn save(&self, path: &Path) -> Result<(), CatalogError> {
        save_json_atomic(path, self)
    }

    pub fn get(&self, tool_id: &str) -> Option<&InstalledRecord> {
        self.tools.get(tool_id)
    }

    pub fn record(&mut self, tool_id: impl Into<String>, record: InstalledRecord) {
        self.tools.insert(tool_id.into(), record);
    }

    pub fn remove(&mut self, tool_id: &str) -> Option<InstalledRecord> {
        self.tools.remove(tool_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherSettings {
    sources_dir_override: Option<PathBuf>,
    #[serde(default)]
    auto_update: BTreeMap<String, bool>,
    #[serde(default)]
    theme: ThemePreference,
    #[serde(default)]
    view_mode: ViewMode,
    #[serde(default = "default_accent")]
    accent: String,
    #[serde(default = "default_check_interval_minutes")]
    check_interval_minutes: u32,
    #[serde(default = "default_true")]
    clean_target_after_build: bool,
    #[serde(default = "default_true")]
    auto_discovery: bool,
    #[serde(default)]
    self_update_channel: SelfUpdateChannelPreference,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    discovery_dirs: Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    tool_local_paths: BTreeMap<String, PathBuf>,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            sources_dir_override: None,
            auto_update: BTreeMap::new(),
            theme: ThemePreference::default(),
            view_mode: ViewMode::default(),
            accent: default_accent(),
            check_interval_minutes: default_check_interval_minutes(),
            clean_target_after_build: default_true(),
            auto_discovery: default_true(),
            self_update_channel: SelfUpdateChannelPreference::default(),
            discovery_dirs: Vec::new(),
            tool_local_paths: BTreeMap::new(),
        }
    }
}

impl LauncherSettings {
    pub fn load_or_default(path: &Path) -> Result<Self, CatalogError> {
        load_json_or_default(path)
    }

    pub fn save(&self, path: &Path) -> Result<(), CatalogError> {
        save_json_atomic(path, self)
    }

    pub fn is_auto_update(&self, tool_id: &str) -> bool {
        self.auto_update.get(tool_id).copied().unwrap_or(false)
    }

    pub fn set_auto_update(&mut self, tool_id: impl Into<String>, enabled: bool) {
        self.auto_update.insert(tool_id.into(), enabled);
    }

    pub fn remove_auto_update(&mut self, tool_id: &str) -> Option<bool> {
        self.auto_update.remove(tool_id)
    }

    pub fn auto_update_entries(&self) -> &BTreeMap<String, bool> {
        &self.auto_update
    }

    pub fn sources_dir_override(&self) -> Option<&Path> {
        self.sources_dir_override.as_deref()
    }

    pub fn set_sources_dir_override(&mut self, dir: Option<PathBuf>) {
        self.sources_dir_override = dir;
    }

    pub fn theme(&self) -> ThemePreference {
        self.theme
    }

    pub fn set_theme(&mut self, theme: ThemePreference) {
        self.theme = theme;
    }

    pub fn view_mode(&self) -> ViewMode {
        self.view_mode
    }

    pub fn set_view_mode(&mut self, view_mode: ViewMode) {
        self.view_mode = view_mode;
    }

    pub fn accent(&self) -> &str {
        &self.accent
    }

    pub fn set_accent(&mut self, accent: impl Into<String>) {
        self.accent = accent.into();
    }

    pub fn check_interval_minutes(&self) -> u32 {
        self.check_interval_minutes
    }

    pub fn set_check_interval_minutes(&mut self, minutes: u32) {
        self.check_interval_minutes = minutes;
    }

    pub fn clean_target_after_build(&self) -> bool {
        self.clean_target_after_build
    }

    pub fn set_clean_target_after_build(&mut self, enabled: bool) {
        self.clean_target_after_build = enabled;
    }

    pub fn auto_discovery(&self) -> bool {
        self.auto_discovery
    }

    pub fn set_auto_discovery(&mut self, enabled: bool) {
        self.auto_discovery = enabled;
    }

    pub fn self_update_channel(&self) -> SelfUpdateChannelPreference {
        self.self_update_channel
    }

    pub fn set_self_update_channel(&mut self, channel: SelfUpdateChannelPreference) {
        self.self_update_channel = channel;
    }

    pub fn discovery_dirs(&self) -> &[PathBuf] {
        &self.discovery_dirs
    }

    pub fn add_discovery_dir(&mut self, dir: PathBuf) -> bool {
        if is_blank_path(&dir) || self.discovery_dirs.contains(&dir) {
            return false;
        }
        self.discovery_dirs.push(dir);
        true
    }

    pub fn remove_discovery_dir(&mut self, dir: &Path) -> bool {
        let initial_len = self.discovery_dirs.len();
        self.discovery_dirs.retain(|existing| existing != dir);
        self.discovery_dirs.len() != initial_len
    }

    pub fn set_discovery_dirs(&mut self, dirs: Vec<PathBuf>) {
        let mut deduped = Vec::with_capacity(dirs.len());
        for dir in dirs {
            if !is_blank_path(&dir) && !deduped.contains(&dir) {
                deduped.push(dir);
            }
        }
        self.discovery_dirs = deduped;
    }

    pub fn tool_local_path(&self, tool_id: &str) -> Option<&Path> {
        self.tool_local_paths.get(tool_id).map(PathBuf::as_path)
    }

    pub fn set_tool_local_path(&mut self, tool_id: impl Into<String>, path: Option<PathBuf>) {
        let key = tool_id.into();
        match path {
            Some(local_path) if !is_blank_path(&local_path) => {
                self.tool_local_paths.insert(key, local_path);
            }
            _ => {
                self.tool_local_paths.remove(&key);
            }
        }
    }

    pub fn remove_tool_local_path(&mut self, tool_id: &str) -> Option<PathBuf> {
        self.tool_local_paths.remove(tool_id)
    }

    pub fn tool_local_paths(&self) -> &BTreeMap<String, PathBuf> {
        &self.tool_local_paths
    }
}

fn is_blank_path(path: &Path) -> bool {
    path.as_os_str().is_empty() || path.to_str().is_some_and(|text| text.trim().is_empty())
}

pub(crate) fn load_json_or_default<T: DeserializeOwned + Default>(
    path: &Path,
) -> Result<T, CatalogError> {
    let contents = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        Err(source) => {
            return Err(CatalogError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };

    serde_json::from_str(&contents).map_err(|source| CatalogError::ParseState {
        path: path.to_path_buf(),
        source,
    })
}

pub(crate) fn save_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), CatalogError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| CatalogError::Io {
        path: parent.to_path_buf(),
        source,
    })?;

    let payload = serde_json::to_string_pretty(value)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("state.json");
    let seq = TMP_WRITE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));

    fs::write(&tmp_path, payload).map_err(|source| CatalogError::Io {
        path: tmp_path.clone(),
        source,
    })?;

    #[cfg(windows)]
    if path.exists() {
        let _ = fs::remove_file(path);
    }

    if let Err(source) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CatalogError::Io {
            path: path.to_path_buf(),
            source,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_ACCENT, DEFAULT_CHECK_INTERVAL_MINUTES, InstalledRecord, InstalledState,
        LauncherSettings, ThemePreference, ViewMode,
    };
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock should be after epoch")
                .as_nanos();
            let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "dev-launcher-state-{label}-{}-{seq}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("should create temp dir");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn installed_state_defaults_when_missing_and_round_trips() {
        let dir = TempDir::new("installed");
        let path = dir.0.join("nested").join("installed.json");

        let empty = InstalledState::load_or_default(&path).expect("missing file defaults");
        assert!(empty.get("kb").is_none());

        let mut state = empty;
        state.record(
            "kb",
            InstalledRecord::new(
                "0123456789abcdef0123456789abcdef01234567",
                1_700_000_000,
                Some(PathBuf::from("/Users/dev/.cargo/bin/kb")),
            ),
        );
        state.save(&path).expect("save should succeed");

        let loaded = InstalledState::load_or_default(&path).expect("load should succeed");
        let kb = loaded.get("kb").expect("kb record should exist");
        assert_eq!(kb.commit_sha(), "0123456789abcdef0123456789abcdef01234567");
        assert_eq!(kb.installed_at_unix(), 1_700_000_000);
        assert_eq!(
            kb.install_path(),
            Some(PathBuf::from("/Users/dev/.cargo/bin/kb").as_path())
        );

        let mut updated = loaded;
        updated.remove("kb");
        assert!(updated.get("kb").is_none());
    }

    #[test]
    fn launcher_settings_defaults_when_missing_and_round_trips() {
        let dir = TempDir::new("settings");
        let path = dir.0.join("settings.json");

        let mut settings = LauncherSettings::load_or_default(&path).expect("defaults cleanly");
        assert!(!settings.is_auto_update("kb"));
        assert!(settings.sources_dir_override().is_none());
        assert_eq!(settings.theme(), ThemePreference::Dark);
        assert_eq!(settings.view_mode(), ViewMode::Grid);
        assert_eq!(settings.accent(), DEFAULT_ACCENT);
        assert_eq!(
            settings.check_interval_minutes(),
            DEFAULT_CHECK_INTERVAL_MINUTES
        );
        assert!(settings.clean_target_after_build());

        settings.set_auto_update("kb", true);
        settings.set_auto_update("dsh-bridge", false);
        settings.set_sources_dir_override(Some(PathBuf::from("/opt/sources")));
        settings.set_theme(ThemePreference::Light);
        settings.set_view_mode(ViewMode::Table);
        settings.set_accent("emerald");
        settings.set_check_interval_minutes(60);
        settings.set_clean_target_after_build(false);
        settings.save(&path).expect("save should succeed");

        let loaded = LauncherSettings::load_or_default(&path).expect("load should succeed");
        assert!(loaded.is_auto_update("kb"));
        assert!(!loaded.is_auto_update("dsh-bridge"));
        assert!(!loaded.is_auto_update("notion-page"));
        assert_eq!(
            loaded.sources_dir_override(),
            Some(PathBuf::from("/opt/sources").as_path())
        );
        assert_eq!(loaded.theme(), ThemePreference::Light);
        assert_eq!(loaded.view_mode(), ViewMode::Table);
        assert_eq!(loaded.accent(), "emerald");
        assert_eq!(loaded.check_interval_minutes(), 60);
        assert!(!loaded.clean_target_after_build());
    }

    #[test]
    fn legacy_settings_json_deserializes_with_ui_defaults() {
        let dir = TempDir::new("legacy-settings");
        let path = dir.0.join("settings.json");
        fs::write(
            &path,
            r#"{"sources_dir_override":null,"auto_update":{"kb":true}}"#,
        )
        .expect("write legacy json");

        let loaded = LauncherSettings::load_or_default(&path).expect("legacy json loads");
        assert!(loaded.is_auto_update("kb"));
        assert_eq!(loaded.theme(), ThemePreference::Dark);
        assert_eq!(loaded.view_mode(), ViewMode::Grid);
        assert_eq!(loaded.accent(), DEFAULT_ACCENT);
        assert_eq!(
            loaded.check_interval_minutes(),
            DEFAULT_CHECK_INTERVAL_MINUTES
        );
        assert!(loaded.clean_target_after_build());
        assert!(loaded.auto_discovery());
        assert!(loaded.discovery_dirs().is_empty());
        assert!(loaded.tool_local_paths().is_empty());
    }

    #[test]
    fn discovery_settings_round_trip_and_helpers_enforce_invariants() {
        let dir = TempDir::new("discovery-settings");
        let path = dir.0.join("settings.json");

        let mut settings = LauncherSettings::default();
        assert!(settings.auto_discovery());

        settings.set_auto_discovery(false);
        assert!(settings.add_discovery_dir(PathBuf::from("/Users/dev/projects")));
        assert!(!settings.add_discovery_dir(PathBuf::from("/Users/dev/projects")));
        assert!(!settings.add_discovery_dir(PathBuf::from("/Users/dev/projects/")));
        assert!(!settings.add_discovery_dir(PathBuf::new()));
        assert!(!settings.add_discovery_dir(PathBuf::from("   ")));
        assert!(settings.add_discovery_dir(PathBuf::from("/opt/repos")));

        settings.set_tool_local_path("kb", Some(PathBuf::from("/Users/dev/kb")));
        settings.set_tool_local_path("dsh-bridge", Some(PathBuf::from("/Users/dev/dsh")));
        settings.set_tool_local_path("empty-tool", Some(PathBuf::new()));
        settings.save(&path).expect("save discovery settings");

        let mut loaded = LauncherSettings::load_or_default(&path).expect("load discovery settings");
        assert!(!loaded.auto_discovery());
        assert_eq!(
            loaded.discovery_dirs(),
            &[
                PathBuf::from("/Users/dev/projects"),
                PathBuf::from("/opt/repos")
            ]
        );
        assert_eq!(
            loaded.tool_local_path("kb"),
            Some(PathBuf::from("/Users/dev/kb").as_path())
        );
        assert_eq!(
            loaded.tool_local_path("dsh-bridge"),
            Some(PathBuf::from("/Users/dev/dsh").as_path())
        );
        assert!(loaded.tool_local_path("empty-tool").is_none());

        assert!(loaded.remove_discovery_dir(PathBuf::from("/opt/repos").as_path()));
        assert!(!loaded.remove_discovery_dir(PathBuf::from("/missing").as_path()));
        assert_eq!(
            loaded.discovery_dirs(),
            &[PathBuf::from("/Users/dev/projects")]
        );

        loaded.set_discovery_dirs(vec![
            PathBuf::new(),
            PathBuf::from("/a"),
            PathBuf::from("/a"),
            PathBuf::from("/b"),
        ]);
        assert_eq!(
            loaded.discovery_dirs(),
            &[PathBuf::from("/a"), PathBuf::from("/b")]
        );

        loaded.set_tool_local_path("kb", None);
        assert!(loaded.tool_local_path("kb").is_none());
        loaded.set_tool_local_path("dsh-bridge", Some(PathBuf::new()));
        assert!(loaded.tool_local_path("dsh-bridge").is_none());

        loaded.set_tool_local_path("kb", Some(PathBuf::from("/other/kb")));
        assert_eq!(
            loaded.remove_tool_local_path("kb"),
            Some(PathBuf::from("/other/kb"))
        );
        assert!(loaded.tool_local_paths().is_empty());
    }

    #[test]
    fn self_update_channel_defaults_to_release_and_round_trips_main() {
        let dir = TempDir::new("self-update-channel");
        let path = dir.0.join("settings.json");

        let legacy_json = r#"{"sources_dir_override":null,"auto_update":{}}"#;
        fs::write(&path, legacy_json).expect("write legacy settings");
        let legacy = LauncherSettings::load_or_default(&path).expect("load legacy settings");
        assert_eq!(
            legacy.self_update_channel(),
            super::SelfUpdateChannelPreference::Release
        );

        let mut settings = LauncherSettings::default();
        assert_eq!(
            settings.self_update_channel(),
            super::SelfUpdateChannelPreference::Release
        );
        settings.set_self_update_channel(super::SelfUpdateChannelPreference::Main);
        settings.save(&path).expect("save settings");

        let raw = fs::read_to_string(&path).expect("read saved settings");
        assert!(raw.contains(r#""self_update_channel": "main""#));
        let reloaded = LauncherSettings::load_or_default(&path).expect("reload settings");
        assert_eq!(
            reloaded.self_update_channel(),
            super::SelfUpdateChannelPreference::Main
        );
    }
}

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::CatalogError;

static TMP_WRITE_COUNTER: AtomicU64 = AtomicU64::new(0);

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

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherSettings {
    sources_dir_override: Option<PathBuf>,
    #[serde(default)]
    auto_update: BTreeMap<String, bool>,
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

    pub fn sources_dir_override(&self) -> Option<&Path> {
        self.sources_dir_override.as_deref()
    }

    pub fn set_sources_dir_override(&mut self, dir: Option<PathBuf>) {
        self.sources_dir_override = dir;
    }
}

fn load_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> Result<T, CatalogError> {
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

fn save_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), CatalogError> {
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
    use super::{InstalledRecord, InstalledState, LauncherSettings};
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

        settings.set_auto_update("kb", true);
        settings.set_auto_update("dsh-bridge", false);
        settings.set_sources_dir_override(Some(PathBuf::from("/opt/sources")));
        settings.save(&path).expect("save should succeed");

        let loaded = LauncherSettings::load_or_default(&path).expect("load should succeed");
        assert!(loaded.is_auto_update("kb"));
        assert!(!loaded.is_auto_update("dsh-bridge"));
        assert!(!loaded.is_auto_update("notion-page"));
        assert_eq!(
            loaded.sources_dir_override(),
            Some(PathBuf::from("/opt/sources").as_path())
        );
    }
}

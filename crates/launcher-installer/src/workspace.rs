use std::fs;
use std::path::{Path, PathBuf};

use launcher_catalog::{
    CORE_PREREQUISITES, Catalog, InstalledState, LauncherSettings, ToolIcon, ToolOrigin, ToolSpec,
    ToolSpecDraft, UserCatalog, collect_prerequisite_names, import_icon_file,
};
use launcher_platform::{
    LauncherPaths, PrerequisiteStatus, SystemBaseDirs, TargetOs, check_prerequisites,
};

use crate::error::InstallError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadMode {
    Strict,
    Tolerant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveToolOutcome {
    pub spec: ToolSpec,
    pub origin: ToolOrigin,
    pub repo_or_branch_changed: bool,
    pub stale_icon_file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetToolOutcome {
    pub spec: ToolSpec,
    pub was_overridden: bool,
    pub stale_icon_file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteToolOutcome {
    pub removed: ToolSpec,
    pub stale_icon_file: Option<String>,
}

pub struct LauncherWorkspace {
    config_override: Option<PathBuf>,
    sources_override: Option<PathBuf>,
    os: TargetOs,
    base_dirs: SystemBaseDirs,
    paths: LauncherPaths,
    bundled_catalog: Catalog,
    user_catalog: UserCatalog,
    catalog: Catalog,
    installed: InstalledState,
    settings: LauncherSettings,
    user_catalog_error: Option<String>,
    load_warnings: Vec<String>,
}

impl LauncherWorkspace {
    pub fn open(
        config_override: Option<PathBuf>,
        sources_override: Option<PathBuf>,
    ) -> Result<Self, InstallError> {
        Self::open_with_mode(config_override, sources_override, LoadMode::Strict)
    }

    pub fn open_tolerant(
        config_override: Option<PathBuf>,
        sources_override: Option<PathBuf>,
    ) -> Result<Self, InstallError> {
        Self::open_with_mode(config_override, sources_override, LoadMode::Tolerant)
    }

    pub fn open_with_mode(
        config_override: Option<PathBuf>,
        sources_override: Option<PathBuf>,
        mode: LoadMode,
    ) -> Result<Self, InstallError> {
        let base_dirs = SystemBaseDirs::detect()?;
        Self::open_for_base(
            TargetOs::current(),
            &base_dirs,
            config_override,
            sources_override,
            mode,
        )
    }

    pub fn open_for_base(
        os: TargetOs,
        base: &SystemBaseDirs,
        config_override: Option<PathBuf>,
        sources_override: Option<PathBuf>,
        mode: LoadMode,
    ) -> Result<Self, InstallError> {
        let cfg_override = normalize_override(config_override);
        let src_override = normalize_override(sources_override);
        let initial_paths =
            LauncherPaths::for_os_with_overrides(os, base, cfg_override.clone(), None);
        let mut load_warnings = Vec::new();

        let settings = match LauncherSettings::load_or_default(initial_paths.settings_file()) {
            Ok(loaded) => loaded,
            Err(err) if mode == LoadMode::Tolerant => {
                load_warnings.push(format!("settings.json okunamadı: {err}"));
                LauncherSettings::default()
            }
            Err(err) => return Err(err.into()),
        };

        let effective_sources_override = src_override
            .clone()
            .or_else(|| settings.sources_dir_override().map(Path::to_path_buf));
        let paths = LauncherPaths::for_os_with_overrides(
            os,
            base,
            cfg_override.clone(),
            effective_sources_override,
        );

        let bundled_catalog = Catalog::bundled()?;
        let (user_catalog, catalog, user_catalog_error) =
            match UserCatalog::load_or_default(paths.user_catalog_file()) {
                Ok(user) => match Catalog::resolve(&bundled_catalog, &user) {
                    Ok(resolved) => (user, resolved, None),
                    Err(err) if mode == LoadMode::Tolerant => {
                        let message = format!("Kullanıcı kataloğu birleştirilemedi: {err}");
                        load_warnings.push(message.clone());
                        (
                            UserCatalog::default(),
                            bundled_catalog.clone(),
                            Some(message),
                        )
                    }
                    Err(err) => return Err(err.into()),
                },
                Err(err) if mode == LoadMode::Tolerant => {
                    let message = format!("user_catalog.json okunamadı: {err}");
                    load_warnings.push(message.clone());
                    (
                        UserCatalog::default(),
                        bundled_catalog.clone(),
                        Some(message),
                    )
                }
                Err(err) => return Err(err.into()),
            };

        let installed = match InstalledState::load_or_default(paths.installed_file()) {
            Ok(loaded) => loaded,
            Err(err) if mode == LoadMode::Tolerant => {
                load_warnings.push(format!("installed.json okunamadı: {err}"));
                InstalledState::default()
            }
            Err(err) => return Err(err.into()),
        };

        Ok(Self {
            config_override: cfg_override,
            sources_override: src_override,
            os,
            base_dirs: base.clone(),
            paths,
            bundled_catalog,
            user_catalog,
            catalog,
            installed,
            settings,
            user_catalog_error,
            load_warnings,
        })
    }

    pub fn paths(&self) -> &LauncherPaths {
        &self.paths
    }

    pub fn bundled_catalog(&self) -> &Catalog {
        &self.bundled_catalog
    }

    pub fn user_catalog(&self) -> &UserCatalog {
        &self.user_catalog
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    pub fn installed(&self) -> &InstalledState {
        &self.installed
    }

    pub fn installed_mut(&mut self) -> &mut InstalledState {
        &mut self.installed
    }

    pub fn settings(&self) -> &LauncherSettings {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut LauncherSettings {
        &mut self.settings
    }

    pub fn user_catalog_error(&self) -> Option<&str> {
        self.user_catalog_error.as_deref()
    }

    pub fn load_warnings(&self) -> &[String] {
        &self.load_warnings
    }

    pub fn icon_path_for(&self, spec: &ToolSpec) -> Option<PathBuf> {
        spec.icon_file_name()
            .map(|file_name| self.paths.tool_icon_path(file_name))
    }

    pub fn check_prerequisites(&self) -> Vec<PrerequisiteStatus> {
        let names = collect_prerequisite_names(self.catalog.tools(), CORE_PREREQUISITES);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        check_prerequisites(&refs)
    }

    pub fn save_settings(&self) -> Result<(), InstallError> {
        Ok(self.settings.save(self.paths.settings_file())?)
    }

    pub fn save_installed(&self) -> Result<(), InstallError> {
        Ok(self.installed.save(self.paths.installed_file())?)
    }

    pub fn set_sources_dir_override(&mut self, dir: Option<PathBuf>) -> Result<(), InstallError> {
        let normalized = normalize_override(dir);
        let previous = self.settings.sources_dir_override().map(Path::to_path_buf);
        self.settings.set_sources_dir_override(normalized.clone());
        if let Err(err) = self.save_settings() {
            self.settings.set_sources_dir_override(previous);
            return Err(err);
        }

        let effective = self.sources_override.clone().or(normalized);
        self.paths = LauncherPaths::for_os_with_overrides(
            self.os,
            &self.base_dirs,
            self.config_override.clone(),
            effective,
        );
        Ok(())
    }

    pub fn add_custom_tool(
        &mut self,
        draft: ToolSpecDraft,
        icon_source: Option<&Path>,
    ) -> Result<SaveToolOutcome, InstallError> {
        let (spec, newly_imported) = self.build_spec_with_icon(draft, icon_source)?;
        let mut next_user = self.user_catalog.clone();
        if let Err(err) = next_user.add_custom_tool(&self.bundled_catalog, spec.clone()) {
            self.rollback_imported_icon(newly_imported.as_deref());
            return Err(err.into());
        }
        let next_catalog = match Catalog::resolve(&self.bundled_catalog, &next_user) {
            Ok(resolved) => resolved,
            Err(err) => {
                self.rollback_imported_icon(newly_imported.as_deref());
                return Err(err.into());
            }
        };
        if let Err(err) = next_user.save(self.paths.user_catalog_file()) {
            self.rollback_imported_icon(newly_imported.as_deref());
            return Err(err.into());
        }

        let saved_id = spec.id().to_owned();
        let origin = next_catalog.origin(&saved_id).unwrap_or(ToolOrigin::Custom);
        self.user_catalog = next_user;
        self.catalog = next_catalog;
        self.user_catalog_error = None;

        Ok(SaveToolOutcome {
            spec,
            origin,
            repo_or_branch_changed: true,
            stale_icon_file: None,
        })
    }

    pub fn update_tool(
        &mut self,
        draft: ToolSpecDraft,
        icon_source: Option<&Path>,
    ) -> Result<SaveToolOutcome, InstallError> {
        let prev_spec = self.catalog.find(draft.id.trim()).cloned();
        let prev_icon = prev_spec
            .as_ref()
            .and_then(|spec| spec.icon_file_name().map(str::to_owned));
        let is_builtin = prev_spec
            .as_ref()
            .is_some_and(|spec| self.catalog.is_bundled(spec.id()));

        let (spec, newly_imported) = self.build_spec_with_icon(draft, icon_source)?;
        let mut next_user = self.user_catalog.clone();
        let update_res = if is_builtin {
            next_user.set_bundled_override(&self.bundled_catalog, spec.clone())
        } else {
            next_user.update_custom_tool(spec.clone()).map(Some)
        };
        if let Err(err) = update_res {
            self.rollback_imported_icon(newly_imported.as_deref());
            return Err(err.into());
        }
        let next_catalog = match Catalog::resolve(&self.bundled_catalog, &next_user) {
            Ok(resolved) => resolved,
            Err(err) => {
                self.rollback_imported_icon(newly_imported.as_deref());
                return Err(err.into());
            }
        };
        if let Err(err) = next_user.save(self.paths.user_catalog_file()) {
            self.rollback_imported_icon(newly_imported.as_deref());
            return Err(err.into());
        }

        let repo_or_branch_changed = prev_spec
            .as_ref()
            .is_none_or(|old| old.git_url() != spec.git_url() || old.branch() != spec.branch());
        let saved_id = spec.id().to_owned();
        let origin = next_catalog.origin(&saved_id).unwrap_or(ToolOrigin::Custom);
        self.user_catalog = next_user;
        self.catalog = next_catalog;
        self.user_catalog_error = None;

        let stale_icon_file = prev_icon.filter(|old_file| {
            old_file != spec.icon_file_name().unwrap_or("")
                && !self.user_catalog.referenced_icon_files().contains(old_file)
        });

        Ok(SaveToolOutcome {
            spec,
            origin,
            repo_or_branch_changed,
            stale_icon_file,
        })
    }

    pub fn reset_bundled_tool(&mut self, tool_id: &str) -> Result<ResetToolOutcome, InstallError> {
        let Some(default_spec) = self.bundled_catalog.find(tool_id).cloned() else {
            return Err(launcher_catalog::CatalogError::ToolNotFound(tool_id.to_owned()).into());
        };

        let mut next_user = self.user_catalog.clone();
        let previous = next_user.reset_bundled_override(tool_id);
        let was_overridden = previous.is_some();
        let next_catalog = Catalog::resolve(&self.bundled_catalog, &next_user)?;
        next_user.save(self.paths.user_catalog_file())?;

        self.user_catalog = next_user;
        self.catalog = next_catalog;
        self.user_catalog_error = None;

        let stale_icon_file = previous
            .as_ref()
            .and_then(|spec| spec.icon_file_name().map(str::to_owned))
            .filter(|old_file| !self.user_catalog.referenced_icon_files().contains(old_file));

        Ok(ResetToolOutcome {
            spec: default_spec,
            was_overridden,
            stale_icon_file,
        })
    }

    pub fn delete_custom_tool(&mut self, tool_id: &str) -> Result<DeleteToolOutcome, InstallError> {
        let mut next_user = self.user_catalog.clone();
        let removed = next_user.remove_custom_tool(&self.bundled_catalog, tool_id)?;
        let next_catalog = Catalog::resolve(&self.bundled_catalog, &next_user)?;
        next_user.save(self.paths.user_catalog_file())?;

        self.user_catalog = next_user;
        self.catalog = next_catalog;
        self.user_catalog_error = None;

        self.installed.remove(tool_id);
        self.save_installed()?;
        self.settings.remove_auto_update(tool_id);
        self.save_settings()?;

        let stale_icon_file = removed
            .icon_file_name()
            .map(str::to_owned)
            .filter(|old_file| !self.user_catalog.referenced_icon_files().contains(old_file));

        Ok(DeleteToolOutcome {
            removed,
            stale_icon_file,
        })
    }

    pub fn remove_unused_icon_file(&self, file_name: &str) -> bool {
        if self
            .user_catalog
            .referenced_icon_files()
            .contains(file_name)
        {
            return false;
        }
        let path = self.paths.tool_icon_path(file_name);
        fs::remove_file(path).is_ok()
    }

    fn build_spec_with_icon(
        &self,
        mut draft: ToolSpecDraft,
        icon_source: Option<&Path>,
    ) -> Result<(ToolSpec, Option<String>), InstallError> {
        let newly_imported = if let Some(src) = icon_source {
            let file_name = import_icon_file(src, self.paths.icons_dir(), &draft.id)?;
            draft.icon = Some(ToolIcon::Image {
                file_name: file_name.clone(),
            });
            Some(file_name)
        } else {
            None
        };

        match ToolSpec::from_draft(draft) {
            Ok(spec) => Ok((spec, newly_imported)),
            Err(err) => {
                self.rollback_imported_icon(newly_imported.as_deref());
                Err(err.into())
            }
        }
    }

    fn rollback_imported_icon(&self, file_name: Option<&str>) {
        if let Some(name) = file_name {
            let _ = fs::remove_file(self.paths.tool_icon_path(name));
        }
    }
}

fn normalize_override(path: Option<PathBuf>) -> Option<PathBuf> {
    path.filter(|value| !value.as_os_str().is_empty())
}

#[cfg(test)]
mod tests {
    use super::{LauncherWorkspace, LoadMode};
    use launcher_catalog::{ToolKind, ToolOrigin, ToolSpecDraft};
    use launcher_platform::{SystemBaseDirs, TargetOs};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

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
                "dev-launcher-workspace-{label}-{}-{seq}-{unique}",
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

    fn sample_base(root: &TempDir) -> SystemBaseDirs {
        SystemBaseDirs {
            home: root.0.join("home"),
            config: root.0.join("config"),
            data_local: root.0.join("data"),
        }
    }

    fn custom_draft(id: &str) -> ToolSpecDraft {
        ToolSpecDraft {
            id: id.to_owned(),
            name: "Private CLI".to_owned(),
            description: "My internal helper".to_owned(),
            repo: "git@bitbucket.org:team/private-cli.git".to_owned(),
            branch: "main".to_owned(),
            kind: ToolKind::CustomCommand,
            crate_path: None,
            binary: None,
            post_install: Vec::new(),
            clean_target: false,
            link_subpath: None,
            requires: vec!["python3".to_owned()],
            install_command: Some("make install".to_owned()),
            working_dir: None,
            icon: None,
        }
    }

    #[test]
    fn strict_fails_and_tolerant_recovers_on_corrupt_user_catalog() {
        let root = TempDir::new("corrupt");
        let base = sample_base(&root);
        let cfg = root.0.join("custom-cfg");
        fs::create_dir_all(&cfg).expect("create cfg dir");
        fs::write(cfg.join("user_catalog.json"), "{ invalid json").expect("write corrupt file");

        assert!(
            LauncherWorkspace::open_for_base(
                TargetOs::current(),
                &base,
                Some(cfg.clone()),
                None,
                LoadMode::Strict
            )
            .is_err()
        );

        let tolerant = LauncherWorkspace::open_for_base(
            TargetOs::current(),
            &base,
            Some(cfg),
            None,
            LoadMode::Tolerant,
        )
        .expect("tolerant mode should recover");
        assert!(tolerant.user_catalog_error().is_some());
        assert_eq!(tolerant.catalog().tools().len(), 7);
    }

    #[test]
    fn manages_tool_lifecycle_icons_and_sources_override_precedence() {
        let root = TempDir::new("lifecycle");
        let base = sample_base(&root);
        let cfg = root.0.join("cfg");
        let icon_one = root.0.join("one.svg");
        let icon_two = root.0.join("two.svg");
        fs::write(&icon_one, b"<svg>1</svg>").expect("write icon one");
        fs::write(&icon_two, b"<svg>2</svg>").expect("write icon two");

        let mut ws = LauncherWorkspace::open_for_base(
            TargetOs::current(),
            &base,
            Some(cfg.clone()),
            None,
            LoadMode::Strict,
        )
        .expect("open workspace");

        let added = ws
            .add_custom_tool(custom_draft("my-cli"), Some(&icon_one))
            .expect("add custom tool");
        assert_eq!(added.origin, ToolOrigin::Custom);
        let first_icon = added.spec.icon_file_name().expect("icon saved").to_owned();
        assert!(ws.paths().tool_icon_path(&first_icon).is_file());

        let updated = ws
            .update_tool(custom_draft("my-cli"), Some(&icon_two))
            .expect("update with second icon");
        assert_eq!(
            updated.stale_icon_file.as_deref(),
            Some(first_icon.as_str())
        );
        assert!(ws.remove_unused_icon_file(&first_icon));
        assert!(!ws.paths().tool_icon_path(&first_icon).exists());

        ws.settings_mut().set_auto_update("my-cli", true);
        ws.save_settings().expect("save settings");

        let deleted = ws.delete_custom_tool("my-cli").expect("delete custom tool");
        assert!(!ws.settings().is_auto_update("my-cli"));
        if let Some(old_icon) = deleted.stale_icon_file {
            assert!(ws.remove_unused_icon_file(&old_icon));
        }

        let persisted_sources = root.0.join("persisted-sources");
        ws.set_sources_dir_override(Some(persisted_sources.clone()))
            .expect("persist sources override");
        assert_eq!(ws.paths().sources_dir(), persisted_sources.as_path());

        let cli_sources = root.0.join("runtime-sources");
        let reopened = LauncherWorkspace::open_for_base(
            TargetOs::current(),
            &base,
            Some(cfg),
            Some(cli_sources.clone()),
            LoadMode::Strict,
        )
        .expect("reopen with runtime sources");
        assert_eq!(reopened.paths().sources_dir(), cli_sources.as_path());
        assert_eq!(
            reopened.settings().sources_dir_override(),
            Some(persisted_sources.as_path())
        );
    }
}

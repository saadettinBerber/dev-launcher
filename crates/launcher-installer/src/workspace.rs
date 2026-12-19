use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use launcher_catalog::{
    CORE_PREREQUISITES, Catalog, ExternalInstallation, ExternalSource, InstalledState,
    LauncherSettings, ToolIcon, ToolKind, ToolOrigin, ToolSpec, ToolSpecDraft, UserCatalog,
    collect_prerequisite_names, import_icon_file,
};
use launcher_platform::{
    LauncherPaths, PrerequisiteStatus, SystemBaseDirs, TargetOs, check_prerequisites,
    find_binary_on_system, find_repo_in_scan_dirs, inspect_knowledge_link,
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

    pub fn detect_external_tool(&self, spec: &ToolSpec) -> Option<ExternalInstallation> {
        if self.installed.get(spec.id()).is_some() {
            return None;
        }
        if let Some(manual) = self.settings.tool_local_path(spec.id()) {
            return manual.exists().then(|| ExternalInstallation {
                path: manual.to_path_buf(),
                source: ExternalSource::ManualPath,
            });
        }
        if !self.settings.auto_discovery() {
            return None;
        }
        self.detect_auto_discovered_tool(spec)
    }

    fn detect_auto_discovered_tool(&self, spec: &ToolSpec) -> Option<ExternalInstallation> {
        match spec.kind() {
            ToolKind::KnowledgeRepo => inspect_knowledge_link(
                &self.paths.knowledge_link_path(spec.id()),
                self.paths.sources_dir(),
            )
            .map(|path| ExternalInstallation {
                path,
                source: ExternalSource::KnowledgeLink,
            })
            .or_else(|| self.find_in_discovery_dirs(spec)),
            ToolKind::CargoBin | ToolKind::CustomCommand => self
                .find_in_discovery_dirs(spec)
                .or_else(|| self.find_system_binary(spec)),
            ToolKind::ScriptTool => self.find_in_discovery_dirs(spec),
        }
    }

    fn find_system_binary(&self, spec: &ToolSpec) -> Option<ExternalInstallation> {
        spec.binary()
            .and_then(find_binary_on_system)
            .map(|path| ExternalInstallation {
                path,
                source: ExternalSource::SystemBinary,
            })
    }

    pub fn detect_all_external_tools(&self) -> BTreeMap<String, ExternalInstallation> {
        self.catalog
            .tools()
            .iter()
            .filter_map(|spec| {
                self.detect_external_tool(spec)
                    .map(|ext| (spec.id().to_owned(), ext))
            })
            .collect()
    }

    pub fn save_settings(&self) -> Result<(), InstallError> {
        Ok(self.settings.save(self.paths.settings_file())?)
    }

    pub fn save_installed(&self) -> Result<(), InstallError> {
        Ok(self.installed.save(self.paths.installed_file())?)
    }

    pub fn set_auto_discovery(&mut self, enabled: bool) -> Result<(), InstallError> {
        let previous = self.settings.auto_discovery();
        self.settings.set_auto_discovery(enabled);
        if let Err(err) = self.save_settings() {
            self.settings.set_auto_discovery(previous);
            return Err(err);
        }
        Ok(())
    }

    pub fn add_discovery_dir(&mut self, dir: PathBuf) -> Result<bool, InstallError> {
        let previous = self.settings.discovery_dirs().to_vec();
        if !self.settings.add_discovery_dir(dir) {
            return Ok(false);
        }
        if let Err(err) = self.save_settings() {
            self.settings.set_discovery_dirs(previous);
            return Err(err);
        }
        Ok(true)
    }

    pub fn remove_discovery_dir(&mut self, dir: &Path) -> Result<bool, InstallError> {
        let previous = self.settings.discovery_dirs().to_vec();
        if !self.settings.remove_discovery_dir(dir) {
            return Ok(false);
        }
        if let Err(err) = self.save_settings() {
            self.settings.set_discovery_dirs(previous);
            return Err(err);
        }
        Ok(true)
    }

    pub fn set_tool_local_path(
        &mut self,
        tool_id: &str,
        path: Option<PathBuf>,
    ) -> Result<(), InstallError> {
        let previous = self
            .settings
            .tool_local_path(tool_id)
            .map(Path::to_path_buf);
        self.settings.set_tool_local_path(tool_id, path);
        if let Err(err) = self.save_settings() {
            self.settings.set_tool_local_path(tool_id, previous);
            return Err(err);
        }
        Ok(())
    }

    fn find_in_discovery_dirs(&self, spec: &ToolSpec) -> Option<ExternalInstallation> {
        let mut candidate_names = vec![spec.id()];
        if let Some(slug) = spec.repo_slug().filter(|slug| *slug != spec.id()) {
            candidate_names.push(slug);
        }
        find_repo_in_scan_dirs(self.settings.discovery_dirs(), &candidate_names).map(|path| {
            ExternalInstallation {
                path,
                source: ExternalSource::DiscoveryDir,
            }
        })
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
        self.settings.remove_tool_local_path(tool_id);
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
    use launcher_catalog::{
        ExternalSource, InstalledRecord, ToolKind, ToolOrigin, ToolSpec, ToolSpecDraft,
    };
    use launcher_platform::{SystemBaseDirs, TargetOs};
    use std::fs;
    use std::path::{Path, PathBuf};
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

    fn open_strict_workspace(root: &TempDir) -> LauncherWorkspace {
        let base = sample_base(root);
        let cfg = root.0.join("cfg");
        LauncherWorkspace::open_for_base(
            TargetOs::current(),
            &base,
            Some(cfg),
            None,
            LoadMode::Strict,
        )
        .expect("open workspace")
    }

    fn add_cargo_bin_tool(ws: &mut LauncherWorkspace, id: &str, binary: &str) -> ToolSpec {
        let mut draft = custom_draft(id);
        draft.kind = ToolKind::CargoBin;
        draft.binary = Some(binary.to_owned());
        draft.install_command = None;
        ws.add_custom_tool(draft, None)
            .expect("add custom tool")
            .spec
    }

    #[test]
    fn cargo_bin_prefers_discovery_dir_over_system_binary() {
        let root = TempDir::new("cargo-bin-precedence");
        let mut ws = open_strict_workspace(&root);
        let spec = add_cargo_bin_tool(&mut ws, "git-backed-cli", "git");
        let binary_hit = ws.detect_external_tool(&spec).expect("detect binary");
        assert_eq!(binary_hit.source, ExternalSource::SystemBinary);

        let scan_dir = root.0.join("projects");
        let scan_match = scan_dir.join("git-backed-cli");
        fs::create_dir_all(&scan_match).expect("create scan match");
        ws.add_discovery_dir(scan_dir.clone()).expect("add dir");

        let dir_hit = ws.detect_external_tool(&spec).expect("detect dir");
        assert_eq!(dir_hit.source, ExternalSource::DiscoveryDir);
        assert_eq!(dir_hit.path, scan_match);

        assert!(ws.remove_discovery_dir(&scan_dir).expect("remove dir"));
        let fallback = ws.detect_external_tool(&spec).expect("fallback binary");
        assert_eq!(fallback.source, ExternalSource::SystemBinary);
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
        assert_eq!(tolerant.catalog().tools().len(), 8);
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

    #[cfg(unix)]
    fn create_dir_symlink(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).expect("create symlink");
    }

    #[cfg(windows)]
    fn create_dir_symlink(target: &Path, link: &Path) {
        std::os::windows::fs::symlink_dir(target, link).expect("create symlink");
    }

    fn open_isolated_workspace(root: &TempDir) -> LauncherWorkspace {
        let base = sample_base(root);
        let cfg = root.0.join("cfg");
        LauncherWorkspace::open_for_base(
            TargetOs::current(),
            &base,
            Some(cfg),
            None,
            LoadMode::Strict,
        )
        .expect("open workspace")
    }

    #[test]
    fn manual_local_path_wins_and_missing_manual_path_does_not_fall_back() {
        let root = TempDir::new("manual-path");
        let mut ws = open_isolated_workspace(&root);
        let manual_dir = root.0.join("my-principles");
        let scan_dir = root.0.join("projects");
        let scan_match = scan_dir.join("coding-principles");
        fs::create_dir_all(&manual_dir).expect("create manual dir");
        fs::create_dir_all(&scan_match).expect("create scan match");

        ws.add_discovery_dir(scan_dir.clone())
            .expect("add discovery dir");
        ws.set_tool_local_path("coding-principles", Some(manual_dir.clone()))
            .expect("set manual path");

        let spec = ws
            .catalog()
            .find("coding-principles")
            .expect("coding-principles exists")
            .clone();
        let detected = ws.detect_external_tool(&spec).expect("detect manual");
        assert_eq!(detected.source, ExternalSource::ManualPath);
        assert_eq!(detected.path, manual_dir);

        let missing_dir = root.0.join("deleted-manual");
        ws.set_tool_local_path("coding-principles", Some(missing_dir))
            .expect("set missing manual path");
        assert_eq!(
            ws.detect_external_tool(&spec),
            None,
            "missing manual path must not fall back to discovery_dirs"
        );
    }

    #[test]
    fn auto_discovery_detects_external_knowledge_link_and_respects_toggle() {
        let root = TempDir::new("kb-link-detect");
        let mut ws = open_isolated_workspace(&root);
        let external_repo = root.0.join("dev").join("coding-principles");
        fs::create_dir_all(&external_repo).expect("create external repo");

        let link_path = ws.paths().knowledge_link_path("coding-principles");
        fs::create_dir_all(link_path.parent().expect("link parent")).expect("create kb dir");
        create_dir_symlink(&external_repo, &link_path);

        let spec = ws
            .catalog()
            .find("coding-principles")
            .expect("coding-principles exists")
            .clone();
        let detected = ws.detect_external_tool(&spec).expect("detect kb link");
        let expected_path = fs::canonicalize(&external_repo).expect("canonical external");
        assert_eq!(detected.source, ExternalSource::KnowledgeLink);
        assert_eq!(detected.path, expected_path);

        let all = ws.detect_all_external_tools();
        assert_eq!(all.get("coding-principles"), Some(&detected));

        ws.set_auto_discovery(false)
            .expect("disable auto discovery");
        assert_eq!(ws.detect_external_tool(&spec), None);

        let manual_dir = root.0.join("manual-override");
        fs::create_dir_all(&manual_dir).expect("create manual dir");
        ws.set_tool_local_path("coding-principles", Some(manual_dir.clone()))
            .expect("set manual path");
        let manual = ws
            .detect_external_tool(&spec)
            .expect("manual path still works with auto_discovery=false");
        assert_eq!(manual.source, ExternalSource::ManualPath);
        assert_eq!(manual.path, manual_dir);
    }

    #[test]
    fn discovery_dirs_match_tool_id_and_repo_slug_and_managed_always_wins() {
        let root = TempDir::new("discovery-slug");
        let mut ws = open_isolated_workspace(&root);
        let scan_dir = root.0.join("workspace");
        let slug_match = scan_dir.join("custom-repo-slug");
        let id_match = scan_dir.join("id-tool");
        fs::create_dir_all(&slug_match).expect("create slug match");
        fs::create_dir_all(&id_match).expect("create id match");

        let mut slug_draft = custom_draft("slug-tool");
        slug_draft.repo = "https://example.com/team/custom-repo-slug.git".to_owned();
        slug_draft.kind = ToolKind::ScriptTool;
        slug_draft.install_command = None;
        slug_draft.binary = None;
        let slug_spec = ws
            .add_custom_tool(slug_draft, None)
            .expect("add slug tool")
            .spec;

        let mut id_draft = custom_draft("id-tool");
        id_draft.repo = "https://example.com/team/different-name.git".to_owned();
        id_draft.kind = ToolKind::ScriptTool;
        id_draft.install_command = None;
        id_draft.binary = None;
        let id_spec = ws
            .add_custom_tool(id_draft, None)
            .expect("add id tool")
            .spec;

        assert!(
            ws.add_discovery_dir(scan_dir.clone())
                .expect("add discovery dir")
        );
        assert!(
            !ws.add_discovery_dir(scan_dir.clone())
                .expect("duplicate discovery dir ignored")
        );

        let slug_detected = ws
            .detect_external_tool(&slug_spec)
            .expect("detect tool by repo slug");
        assert_eq!(slug_detected.source, ExternalSource::DiscoveryDir);
        assert_eq!(slug_detected.path, slug_match);

        let id_detected = ws
            .detect_external_tool(&id_spec)
            .expect("detect tool by id");
        assert_eq!(id_detected.source, ExternalSource::DiscoveryDir);
        assert_eq!(id_detected.path, id_match);

        let manual_dir = root.0.join("manual-slug-tool");
        fs::create_dir_all(&manual_dir).expect("create manual dir");
        ws.set_tool_local_path("slug-tool", Some(manual_dir))
            .expect("set manual path");
        ws.installed_mut().record(
            "slug-tool",
            InstalledRecord::new(
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                1_700_000_000,
                None,
            ),
        );
        assert_eq!(
            ws.detect_external_tool(&slug_spec),
            None,
            "managed install must win over manual path and discovery"
        );

        assert!(
            ws.remove_discovery_dir(&scan_dir)
                .expect("remove discovery dir")
        );
        assert_eq!(ws.detect_external_tool(&id_spec), None);
    }

    #[test]
    fn delete_custom_tool_cleans_up_tool_local_path() {
        let root = TempDir::new("delete-local-path");
        let mut ws = open_isolated_workspace(&root);
        let manual_dir = root.0.join("my-cli-local");
        fs::create_dir_all(&manual_dir).expect("create manual dir");

        ws.add_custom_tool(custom_draft("my-cli"), None)
            .expect("add custom tool");
        ws.set_tool_local_path("my-cli", Some(manual_dir))
            .expect("set local path");
        assert!(ws.settings().tool_local_path("my-cli").is_some());

        ws.delete_custom_tool("my-cli").expect("delete custom tool");
        assert!(ws.settings().tool_local_path("my-cli").is_none());
    }
}

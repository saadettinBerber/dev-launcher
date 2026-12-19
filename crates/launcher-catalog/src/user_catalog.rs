use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::CatalogError;
use crate::manifest::{Catalog, ToolSpec};
use crate::state::{load_json_or_default, save_json_atomic};

pub const USER_CATALOG_SCHEMA_VERSION: u32 = 1;

fn default_schema_version() -> u32 {
    USER_CATALOG_SCHEMA_VERSION
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserCatalog {
    #[serde(default = "default_schema_version")]
    schema_version: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    overrides: BTreeMap<String, ToolSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    custom_tools: Vec<ToolSpec>,
}

impl Default for UserCatalog {
    fn default() -> Self {
        Self {
            schema_version: USER_CATALOG_SCHEMA_VERSION,
            overrides: BTreeMap::new(),
            custom_tools: Vec::new(),
        }
    }
}

impl UserCatalog {
    pub fn load_or_default(path: &Path) -> Result<Self, CatalogError> {
        let catalog: Self = load_json_or_default(path)?;
        if catalog.schema_version > USER_CATALOG_SCHEMA_VERSION {
            return Err(CatalogError::UnsupportedSchemaVersion {
                found: catalog.schema_version,
                supported: USER_CATALOG_SCHEMA_VERSION,
            });
        }
        Ok(catalog)
    }

    pub fn save(&self, path: &Path) -> Result<(), CatalogError> {
        save_json_atomic(path, self)
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn overrides(&self) -> &BTreeMap<String, ToolSpec> {
        &self.overrides
    }

    pub fn custom_tools(&self) -> &[ToolSpec] {
        &self.custom_tools
    }

    pub fn has_override(&self, tool_id: &str) -> bool {
        self.overrides.contains_key(tool_id)
    }

    pub fn set_bundled_override(
        &mut self,
        bundled: &Catalog,
        spec: ToolSpec,
    ) -> Result<Option<ToolSpec>, CatalogError> {
        let id = spec.id().to_owned();
        let Some(default_spec) = bundled.find(&id) else {
            return Err(CatalogError::ToolNotFound(id));
        };
        spec.validate()?;

        if default_spec == &spec {
            Ok(self.overrides.remove(&id))
        } else {
            Ok(self.overrides.insert(id, spec))
        }
    }

    pub fn reset_bundled_override(&mut self, tool_id: &str) -> Option<ToolSpec> {
        self.overrides.remove(tool_id)
    }

    pub fn add_custom_tool(
        &mut self,
        bundled: &Catalog,
        spec: ToolSpec,
    ) -> Result<(), CatalogError> {
        spec.validate()?;
        let id = spec.id();
        if bundled.find(id).is_some() || self.custom_tools.iter().any(|tool| tool.id() == id) {
            return Err(CatalogError::DuplicateToolId(id.to_owned()));
        }
        self.custom_tools.push(spec);
        Ok(())
    }

    pub fn update_custom_tool(&mut self, spec: ToolSpec) -> Result<ToolSpec, CatalogError> {
        spec.validate()?;
        let id = spec.id();
        if let Some(existing) = self.custom_tools.iter_mut().find(|tool| tool.id() == id) {
            Ok(std::mem::replace(existing, spec))
        } else if let Some(existing) = self.overrides.get_mut(id) {
            Ok(std::mem::replace(existing, spec))
        } else {
            Err(CatalogError::ToolNotFound(id.to_owned()))
        }
    }

    pub fn remove_custom_tool(
        &mut self,
        bundled: &Catalog,
        tool_id: &str,
    ) -> Result<ToolSpec, CatalogError> {
        if bundled.find(tool_id).is_some() {
            return Err(CatalogError::CannotDeleteBundledTool(tool_id.to_owned()));
        }
        if let Some(pos) = self
            .custom_tools
            .iter()
            .position(|tool| tool.id() == tool_id)
        {
            Ok(self.custom_tools.remove(pos))
        } else if let Some(orphan) = self.overrides.remove(tool_id) {
            Ok(orphan)
        } else {
            Err(CatalogError::ToolNotFound(tool_id.to_owned()))
        }
    }

    pub fn referenced_icon_files(&self) -> BTreeSet<String> {
        self.overrides
            .values()
            .chain(self.custom_tools.iter())
            .filter_map(|spec| spec.icon_file_name().map(str::to_owned))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{USER_CATALOG_SCHEMA_VERSION, UserCatalog};
    use crate::error::CatalogError;
    use crate::manifest::{Catalog, ToolIcon, ToolKind, ToolOrigin, ToolSpec, ToolSpecDraft};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock after epoch")
                .as_nanos();
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "dev-launcher-user-catalog-{label}-{}-{seq}-{unique}",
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

    fn sample_custom_tool(id: &str) -> ToolSpec {
        ToolSpec::from_draft(ToolSpecDraft {
            id: id.to_owned(),
            name: "Internal CLI".to_owned(),
            description: "Private Bitbucket helper".to_owned(),
            repo: "git@bitbucket.org:team/internal-cli.git".to_owned(),
            branch: "main".to_owned(),
            kind: ToolKind::CustomCommand,
            crate_path: None,
            binary: Some("internal-cli".to_owned()),
            post_install: Vec::new(),
            clean_target: false,
            link_subpath: None,
            requires: vec!["python3".to_owned()],
            install_command: Some("pip install -e .".to_owned()),
            working_dir: None,
            icon: Some(ToolIcon::Image {
                file_name: "internal-cli-1.png".to_owned(),
            }),
        })
        .expect("sample custom tool should be valid")
    }

    #[test]
    fn round_trips_overrides_and_custom_tools_and_resolves_catalog() {
        let dir = TempDir::new("roundtrip");
        let path = dir.0.join("user_catalog.json");
        let bundled = Catalog::bundled().expect("bundled catalog");

        let mut user = UserCatalog::load_or_default(&path).expect("missing file defaults");
        assert_eq!(user.schema_version(), USER_CATALOG_SCHEMA_VERSION);

        let mut kb_draft = bundled.find("kb").expect("kb exists").to_draft();
        kb_draft.description = "Benim güncellenmiş açıklamam".to_owned();
        kb_draft.repo = "git@github.com:me/knowledge-bank-fork.git".to_owned();
        let kb_override = ToolSpec::from_draft(kb_draft).expect("valid override");
        user.set_bundled_override(&bundled, kb_override)
            .expect("set override");

        user.add_custom_tool(&bundled, sample_custom_tool("internal-cli"))
            .expect("add custom");
        user.save(&path).expect("save user catalog");

        let loaded = UserCatalog::load_or_default(&path).expect("reload user catalog");
        let effective = Catalog::resolve(&bundled, &loaded).expect("resolve catalog");

        assert_eq!(effective.tools().len(), 9);
        let kb = effective.find("kb").expect("kb present");
        assert_eq!(kb.description(), "Benim güncellenmiş açıklamam");
        assert_eq!(kb.git_url(), "git@github.com:me/knowledge-bank-fork.git");
        assert_eq!(effective.origin("kb"), Some(ToolOrigin::BundledOverridden));

        let custom = effective.find("internal-cli").expect("custom present");
        assert_eq!(custom.kind(), ToolKind::CustomCommand);
        assert_eq!(effective.origin("internal-cli"), Some(ToolOrigin::Custom));
        assert!(
            loaded
                .referenced_icon_files()
                .contains("internal-cli-1.png")
        );
    }

    #[test]
    fn clears_override_when_matching_bundled_and_guards_delete() {
        let bundled = Catalog::bundled().expect("bundled catalog");
        let mut user = UserCatalog::default();

        let kb_default = bundled.find("kb").expect("kb exists").clone();
        let mut kb_draft = kb_default.to_draft();
        kb_draft.description = "Custom desc".to_owned();
        user.set_bundled_override(&bundled, ToolSpec::from_draft(kb_draft).expect("valid"))
            .expect("set override");
        assert!(user.has_override("kb"));

        user.set_bundled_override(&bundled, kb_default)
            .expect("revert to equal clears override");
        assert!(!user.has_override("kb"));

        let err = user
            .remove_custom_tool(&bundled, "kb")
            .expect_err("cannot delete bundled");
        assert!(matches!(err, CatalogError::CannotDeleteBundledTool(id) if id == "kb"));

        let dup_err = user
            .add_custom_tool(&bundled, sample_custom_tool("kb"))
            .expect_err("cannot duplicate bundled id");
        assert!(matches!(dup_err, CatalogError::DuplicateToolId(id) if id == "kb"));
    }

    #[test]
    fn rejects_unsupported_future_schema_version() {
        let dir = TempDir::new("schema");
        let path = dir.0.join("user_catalog.json");
        fs::write(&path, r#"{"schema_version":99}"#).expect("write json");

        let err = UserCatalog::load_or_default(&path).expect_err("future schema rejected");
        assert!(matches!(
            err,
            CatalogError::UnsupportedSchemaVersion { found: 99, .. }
        ));
    }
}

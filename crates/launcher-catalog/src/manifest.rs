use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::error::CatalogError;

pub const BUNDLED_CATALOG_TOML: &str = include_str!("../../../catalog.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    CargoBin,
    KnowledgeRepo,
    ScriptTool,
}

#[derive(Debug, Deserialize)]
struct RawCatalog {
    #[serde(default)]
    tool: Vec<ToolSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ToolSpec {
    id: String,
    name: String,
    repo: String,
    branch: String,
    kind: ToolKind,
    crate_path: Option<String>,
    binary: Option<String>,
    #[serde(default)]
    post_install: Vec<String>,
    #[serde(default)]
    clean_target: bool,
    link_subpath: Option<String>,
    #[serde(default)]
    requires: Vec<String>,
}

impl ToolSpec {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn repo(&self) -> &str {
        &self.repo
    }

    pub fn branch(&self) -> &str {
        &self.branch
    }

    pub fn kind(&self) -> ToolKind {
        self.kind
    }

    pub fn crate_path(&self) -> Option<&str> {
        self.crate_path.as_deref()
    }

    pub fn binary(&self) -> Option<&str> {
        self.binary.as_deref()
    }

    pub fn post_install(&self) -> &[String] {
        &self.post_install
    }

    pub fn clean_target(&self) -> bool {
        self.clean_target
    }

    pub fn link_subpath(&self) -> Option<&str> {
        self.link_subpath.as_deref()
    }

    pub fn requires(&self) -> &[String] {
        &self.requires
    }

    pub fn github_https_url(&self) -> String {
        format!("https://github.com/{}.git", self.repo)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    tools: Vec<ToolSpec>,
}

impl Catalog {
    pub fn parse(raw: &str) -> Result<Self, CatalogError> {
        let parsed: RawCatalog = toml::from_str(raw)?;
        let mut seen = BTreeSet::new();

        for tool in &parsed.tool {
            require_non_empty(&tool.id, "id", &tool.id)?;
            if !seen.insert(tool.id.clone()) {
                return Err(CatalogError::DuplicateToolId(tool.id.clone()));
            }
            require_non_empty(&tool.id, "name", &tool.name)?;
            require_non_empty(&tool.id, "repo", &tool.repo)?;
            require_non_empty(&tool.id, "branch", &tool.branch)?;

            if tool.kind == ToolKind::CargoBin {
                let binary = tool.binary.as_deref().unwrap_or("");
                require_non_empty(&tool.id, "binary", binary)?;
            }
        }

        Ok(Self { tools: parsed.tool })
    }

    pub fn bundled() -> Result<Self, CatalogError> {
        Self::parse(BUNDLED_CATALOG_TOML)
    }

    pub fn tools(&self) -> &[ToolSpec] {
        &self.tools
    }

    pub fn find(&self, id: &str) -> Option<&ToolSpec> {
        self.tools.iter().find(|tool| tool.id == id)
    }
}

fn require_non_empty(tool_id: &str, field: &'static str, value: &str) -> Result<(), CatalogError> {
    if value.trim().is_empty() {
        return Err(CatalogError::InvalidField {
            tool_id: tool_id.to_owned(),
            field,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Catalog, ToolKind};
    use crate::error::CatalogError;

    #[test]
    fn bundled_catalog_parses_all_seven_tools() {
        let catalog = Catalog::bundled().expect("bundled catalog should parse");
        let ids: Vec<&str> = catalog.tools().iter().map(|tool| tool.id()).collect();

        assert_eq!(
            ids,
            vec![
                "kb",
                "notion-page",
                "clean-skillcraft",
                "law-of-demeter",
                "coding-principles",
                "clean-software-concerns",
                "dsh-bridge",
            ]
        );

        let lod = catalog
            .find("law-of-demeter")
            .expect("law-of-demeter should exist");
        assert_eq!(lod.kind(), ToolKind::CargoBin);
        assert_eq!(lod.crate_path(), Some("crates/cli"));
        assert_eq!(lod.binary(), Some("law-of-demeter"));
        assert!(lod.clean_target());
        assert_eq!(
            lod.github_https_url(),
            "https://github.com/saadettinBerber/law-of-demeter.git"
        );

        let principles = catalog
            .find("coding-principles")
            .expect("coding-principles should exist");
        assert_eq!(principles.kind(), ToolKind::KnowledgeRepo);
        assert_eq!(principles.link_subpath(), Some("principles"));
    }

    #[test]
    fn rejects_duplicate_tool_ids() {
        let raw = r#"
[[tool]]
id = "kb"
name = "One"
repo = "owner/one"
branch = "main"
kind = "knowledge_repo"

[[tool]]
id = "kb"
name = "Two"
repo = "owner/two"
branch = "main"
kind = "knowledge_repo"
"#;

        let err = Catalog::parse(raw).expect_err("duplicate id should fail");
        assert!(matches!(err, CatalogError::DuplicateToolId(id) if id == "kb"));
    }

    #[test]
    fn rejects_cargo_bin_without_binary_name() {
        let raw = r#"
[[tool]]
id = "demo"
name = "Demo"
repo = "owner/demo"
branch = "main"
kind = "cargo_bin"
"#;

        let err = Catalog::parse(raw).expect_err("missing binary should fail");
        assert!(matches!(
            err,
            CatalogError::InvalidField { tool_id, field }
            if tool_id == "demo" && field == "binary"
        ));
    }
}

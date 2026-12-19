use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::error::CatalogError;
use crate::user_catalog::{USER_CATALOG_SCHEMA_VERSION, UserCatalog};

pub const BUNDLED_CATALOG_TOML: &str = include_str!("../../../catalog.toml");
pub const SUPPORTED_ICON_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "svg"];
pub const CORE_PREREQUISITES: &[&str] = &["git", "cargo", "node", "dsh"];
const MAX_TOOL_ID_LEN: usize = 64;
const MAX_MONOGRAM_CHARS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    CargoBin,
    KnowledgeRepo,
    ScriptTool,
    CustomCommand,
}

impl ToolKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CargoBin => "cargo_bin",
            Self::KnowledgeRepo => "knowledge_repo",
            Self::ScriptTool => "script_tool",
            Self::CustomCommand => "custom_command",
        }
    }
}

impl std::fmt::Display for ToolKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for ToolKind {
    type Err = CatalogError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cargo_bin" | "cargo-bin" => Ok(Self::CargoBin),
            "knowledge_repo" | "knowledge-repo" => Ok(Self::KnowledgeRepo),
            "script_tool" | "script-tool" => Ok(Self::ScriptTool),
            "custom_command" | "custom-command" => Ok(Self::CustomCommand),
            other => Err(invalid(
                "",
                "kind",
                &format!(
                    "unknown tool kind '{other}' (expected cargo_bin, knowledge_repo, script_tool, or custom_command)"
                ),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolIcon {
    Monogram { text: String },
    Image { file_name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolOrigin {
    Bundled,
    BundledOverridden,
    Custom,
}

impl ToolOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bundled => "bundled",
            Self::BundledOverridden => "bundled_overridden",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawCatalog {
    #[serde(default)]
    tool: Vec<ToolSpec>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolSpecDraft {
    pub id: String,
    pub name: String,
    pub description: String,
    pub repo: String,
    pub branch: String,
    pub kind: ToolKind,
    pub crate_path: Option<String>,
    pub binary: Option<String>,
    pub post_install: Vec<String>,
    pub clean_target: bool,
    pub link_subpath: Option<String>,
    pub requires: Vec<String>,
    pub install_command: Option<String>,
    pub working_dir: Option<String>,
    pub icon: Option<ToolIcon>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolSpec {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    description: String,
    repo: String,
    branch: String,
    kind: ToolKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    crate_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    binary: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    post_install: Vec<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    clean_target: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link_subpath: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    requires: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    install_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    working_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<ToolIcon>,
}

impl ToolSpec {
    pub fn from_draft(draft: ToolSpecDraft) -> Result<Self, CatalogError> {
        let icon = match draft.icon {
            Some(ToolIcon::Monogram { text }) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(ToolIcon::Monogram {
                        text: trimmed.to_owned(),
                    })
                }
            }
            Some(ToolIcon::Image { file_name }) => Some(ToolIcon::Image {
                file_name: file_name.trim().to_owned(),
            }),
            None => None,
        };

        let spec = Self {
            id: draft.id.trim().to_owned(),
            name: draft.name.trim().to_owned(),
            description: draft.description.trim().to_owned(),
            repo: draft.repo.trim().to_owned(),
            branch: draft.branch.trim().to_owned(),
            kind: draft.kind,
            crate_path: trim_optional(draft.crate_path),
            binary: trim_optional(draft.binary),
            post_install: draft
                .post_install
                .into_iter()
                .map(|part| part.trim().to_owned())
                .filter(|part| !part.is_empty())
                .collect(),
            clean_target: draft.clean_target,
            link_subpath: trim_optional(draft.link_subpath),
            requires: draft
                .requires
                .into_iter()
                .map(|item| item.trim().to_owned())
                .filter(|item| !item.is_empty())
                .collect(),
            install_command: trim_optional(draft.install_command),
            working_dir: trim_optional(draft.working_dir),
            icon,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn to_draft(&self) -> ToolSpecDraft {
        ToolSpecDraft {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            repo: self.repo.clone(),
            branch: self.branch.clone(),
            kind: self.kind,
            crate_path: self.crate_path.clone(),
            binary: self.binary.clone(),
            post_install: self.post_install.clone(),
            clean_target: self.clean_target,
            link_subpath: self.link_subpath.clone(),
            requires: self.requires.clone(),
            install_command: self.install_command.clone(),
            working_dir: self.working_dir.clone(),
            icon: self.icon.clone(),
        }
    }

    pub fn validate(&self) -> Result<(), CatalogError> {
        validate_tool_id(&self.id)?;
        require_non_empty(&self.id, "name", &self.name)?;
        validate_repo_spec(&self.id, &self.repo)?;
        validate_branch(&self.id, &self.branch)?;

        if let Some(sub) = self.crate_path.as_deref() {
            validate_relative_subpath(&self.id, "crate_path", sub)?;
        }
        if let Some(sub) = self.link_subpath.as_deref() {
            validate_relative_subpath(&self.id, "link_subpath", sub)?;
        }
        if let Some(sub) = self.working_dir.as_deref() {
            validate_relative_subpath(&self.id, "working_dir", sub)?;
        }
        for req in &self.requires {
            validate_prerequisite_name(&self.id, req)?;
        }
        if let Some(first) = self.post_install.first()
            && first.trim().is_empty()
        {
            return Err(invalid(&self.id, "post_install", "program cannot be empty"));
        }
        if let Some(icon) = &self.icon {
            validate_icon(&self.id, icon)?;
        }

        match self.kind {
            ToolKind::CargoBin => {
                let binary = self.binary.as_deref().unwrap_or("");
                validate_binary_name(&self.id, binary, true)?;
            }
            ToolKind::KnowledgeRepo | ToolKind::ScriptTool => {}
            ToolKind::CustomCommand => {
                let command = self.install_command.as_deref().unwrap_or("");
                if command.trim().is_empty() {
                    return Err(invalid(
                        &self.id,
                        "install_command",
                        "custom command cannot be empty",
                    ));
                }
                if command.contains('\0') {
                    return Err(invalid(
                        &self.id,
                        "install_command",
                        "command cannot contain NUL byte",
                    ));
                }
                if let Some(binary) = self.binary.as_deref() {
                    validate_binary_name(&self.id, binary, false)?;
                }
            }
        }

        Ok(())
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn description(&self) -> &str {
        &self.description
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

    pub fn install_command(&self) -> Option<&str> {
        self.install_command.as_deref()
    }

    pub fn working_dir(&self) -> Option<&str> {
        self.working_dir.as_deref()
    }

    pub fn icon(&self) -> Option<&ToolIcon> {
        self.icon.as_ref()
    }

    pub fn icon_file_name(&self) -> Option<&str> {
        match &self.icon {
            Some(ToolIcon::Image { file_name }) => Some(file_name.as_str()),
            _ => None,
        }
    }

    pub fn git_url(&self) -> String {
        resolve_git_url(&self.repo)
    }

    pub fn repo_slug(&self) -> Option<&str> {
        extract_repo_slug(&self.repo)
    }

    pub fn effective_monogram(&self) -> String {
        if let Some(ToolIcon::Monogram { text }) = &self.icon {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return trimmed.to_uppercase();
            }
        }
        derive_monogram(&self.name)
            .or_else(|| derive_monogram(&self.id))
            .unwrap_or_else(|| "TL".to_owned())
    }

    pub fn effective_prerequisites(&self) -> Vec<&str> {
        let mut required: Vec<&str> = vec!["git"];
        if self.kind == ToolKind::CargoBin {
            required.push("cargo");
        }
        for name in &self.requires {
            let trimmed = name.trim();
            if !trimmed.is_empty() && !required.contains(&trimmed) {
                required.push(trimmed);
            }
        }
        required
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    tools: Vec<ToolSpec>,
    origins: BTreeMap<String, ToolOrigin>,
}

impl Catalog {
    pub fn parse(raw: &str) -> Result<Self, CatalogError> {
        let parsed: RawCatalog = toml::from_str(raw)?;
        let mut seen = BTreeSet::new();
        let mut origins = BTreeMap::new();

        for tool in &parsed.tool {
            tool.validate()?;
            if !seen.insert(tool.id.clone()) {
                return Err(CatalogError::DuplicateToolId(tool.id.clone()));
            }
            origins.insert(tool.id.clone(), ToolOrigin::Bundled);
        }

        Ok(Self {
            tools: parsed.tool,
            origins,
        })
    }

    pub fn bundled() -> Result<Self, CatalogError> {
        Self::parse(BUNDLED_CATALOG_TOML)
    }

    pub fn resolve(bundled: &Catalog, user: &UserCatalog) -> Result<Self, CatalogError> {
        if user.schema_version() > USER_CATALOG_SCHEMA_VERSION {
            return Err(CatalogError::UnsupportedSchemaVersion {
                found: user.schema_version(),
                supported: USER_CATALOG_SCHEMA_VERSION,
            });
        }

        let mut tools = Vec::with_capacity(bundled.tools.len() + user.custom_tools().len());
        let mut origins = BTreeMap::new();
        let mut index_by_id: BTreeMap<String, usize> = BTreeMap::new();
        let mut bundled_ids = BTreeSet::new();

        for spec in &bundled.tools {
            let id = spec.id();
            bundled_ids.insert(id.to_owned());
            let (effective, origin) = match user.overrides().get(id) {
                Some(override_spec) => {
                    if override_spec.id() != id {
                        return Err(CatalogError::OverrideIdMismatch {
                            key: id.to_owned(),
                            tool_id: override_spec.id().to_owned(),
                        });
                    }
                    override_spec.validate()?;
                    (override_spec.clone(), ToolOrigin::BundledOverridden)
                }
                None => (spec.clone(), ToolOrigin::Bundled),
            };
            index_by_id.insert(id.to_owned(), tools.len());
            origins.insert(id.to_owned(), origin);
            tools.push(effective);
        }

        for (key, orphan) in user.overrides() {
            if bundled_ids.contains(key) {
                continue;
            }
            if orphan.id() != key {
                return Err(CatalogError::OverrideIdMismatch {
                    key: key.clone(),
                    tool_id: orphan.id().to_owned(),
                });
            }
            orphan.validate()?;
            index_by_id.insert(key.clone(), tools.len());
            origins.insert(key.clone(), ToolOrigin::Custom);
            tools.push(orphan.clone());
        }

        let mut seen_custom = BTreeSet::new();
        for custom in user.custom_tools() {
            custom.validate()?;
            let id = custom.id().to_owned();
            if !seen_custom.insert(id.clone()) {
                return Err(CatalogError::DuplicateToolId(id));
            }
            if let Some(&idx) = index_by_id.get(&id) {
                if bundled_ids.contains(&id) {
                    tools[idx] = custom.clone();
                    origins.insert(id, ToolOrigin::BundledOverridden);
                } else {
                    return Err(CatalogError::DuplicateToolId(id));
                }
            } else {
                index_by_id.insert(id.clone(), tools.len());
                origins.insert(id, ToolOrigin::Custom);
                tools.push(custom.clone());
            }
        }

        Ok(Self { tools, origins })
    }

    pub fn tools(&self) -> &[ToolSpec] {
        &self.tools
    }

    pub fn find(&self, id: &str) -> Option<&ToolSpec> {
        self.tools.iter().find(|tool| tool.id == id)
    }

    pub fn origin(&self, id: &str) -> Option<ToolOrigin> {
        self.origins.get(id).copied()
    }

    pub fn is_bundled(&self, id: &str) -> bool {
        matches!(
            self.origin(id),
            Some(ToolOrigin::Bundled | ToolOrigin::BundledOverridden)
        )
    }

    pub fn is_overridden(&self, id: &str) -> bool {
        matches!(self.origin(id), Some(ToolOrigin::BundledOverridden))
    }

    pub fn is_custom(&self, id: &str) -> bool {
        matches!(self.origin(id), Some(ToolOrigin::Custom))
    }
}

pub fn resolve_git_url(repo: &str) -> String {
    let trimmed = repo.trim();
    if has_url_scheme(trimmed) || is_scp_ssh_url(trimmed) {
        return trimmed.to_owned();
    }
    let cleaned = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    format!("https://github.com/{cleaned}.git")
}

pub fn validate_repo_spec(tool_id: &str, repo: &str) -> Result<(), CatalogError> {
    let trimmed = repo.trim();
    if trimmed.is_empty() {
        return Err(invalid(tool_id, "repo", "cannot be empty"));
    }
    if trimmed.starts_with('-') {
        return Err(invalid(tool_id, "repo", "cannot start with '-'"));
    }
    if trimmed
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err(invalid(
            tool_id,
            "repo",
            "cannot contain whitespace or control characters",
        ));
    }

    if let Some(rest) = strip_url_scheme(trimmed) {
        if rest.is_empty() {
            return Err(invalid(tool_id, "repo", "URL target cannot be empty"));
        }
        return Ok(());
    }

    if is_scp_ssh_url(trimmed) {
        return Ok(());
    }

    if is_github_shorthand(trimmed) {
        return Ok(());
    }

    Err(invalid(
        tool_id,
        "repo",
        "use 'owner/repo', HTTPS URL, or SSH URL (e.g. git@bitbucket.org:team/repo.git)",
    ))
}

pub fn redact_url_credentials(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut remaining = text;

    while let Some(scheme_pos) = remaining.find("://") {
        let authority_start = scheme_pos + 3;
        result.push_str(&remaining[..authority_start]);
        let after_scheme = &remaining[authority_start..];
        let authority_end = after_scheme
            .find(|ch: char| ch == '/' || ch == '?' || ch == '#' || ch.is_whitespace())
            .unwrap_or(after_scheme.len());
        let authority = &after_scheme[..authority_end];
        if let Some(at_pos) = authority.rfind('@') {
            result.push_str("***@");
            result.push_str(&authority[at_pos + 1..]);
        } else {
            result.push_str(authority);
        }
        remaining = &after_scheme[authority_end..];
    }

    result.push_str(remaining);
    result
}

fn extract_repo_slug(repo: &str) -> Option<&str> {
    let trimmed = repo.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }

    let path_part = if let Some(after_scheme) = strip_url_scheme(trimmed) {
        let is_file_url = trimmed
            .as_bytes()
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"file://"));
        if is_file_url {
            after_scheme
        } else {
            let (_, path) = after_scheme.split_once('/')?;
            path
        }
    } else if is_scp_ssh_url(trimmed) {
        let (_, after_at) = trimmed.split_once('@')?;
        let (_, path) = after_at.split_once(':')?;
        path
    } else {
        let (_, repo_name) = trimmed.split_once('/')?;
        repo_name
    };

    let last_segment = path_part.rsplit('/').next()?;
    let slug = last_segment.strip_suffix(".git").unwrap_or(last_segment);
    if slug.is_empty() || slug == "." || slug == ".." {
        return None;
    }
    Some(slug)
}

fn has_url_scheme(value: &str) -> bool {
    strip_url_scheme(value).is_some()
}

fn strip_url_scheme(value: &str) -> Option<&str> {
    const SCHEMES: &[&str] = &["https://", "http://", "ssh://", "git://", "file://"];
    let lower = value.to_ascii_lowercase();
    SCHEMES
        .iter()
        .find(|scheme| lower.starts_with(**scheme))
        .map(|scheme| &value[scheme.len()..])
}

fn is_scp_ssh_url(value: &str) -> bool {
    if value.contains("://") {
        return false;
    }
    let Some((user, rest)) = value.split_once('@') else {
        return false;
    };
    let Some((host, path)) = rest.split_once(':') else {
        return false;
    };
    !user.is_empty() && !host.is_empty() && !host.contains('/') && !path.is_empty()
}

fn is_github_shorthand(value: &str) -> bool {
    if value.contains('@') || value.contains(':') {
        return false;
    }
    let Some((owner, repo)) = value.split_once('/') else {
        return false;
    };
    if repo.contains('/') {
        return false;
    }
    is_valid_shorthand_segment(owner) && is_valid_shorthand_segment(repo)
}

fn is_valid_shorthand_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg != "."
        && seg != ".."
        && seg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn validate_tool_id(id: &str) -> Result<(), CatalogError> {
    if id.is_empty() || id.len() > MAX_TOOL_ID_LEN {
        return Err(invalid(id, "id", "must be between 1 and 64 characters"));
    }
    let mut bytes = id.bytes();
    let Some(first) = bytes.next() else {
        return Err(invalid(id, "id", "cannot be empty"));
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return Err(invalid(
            id,
            "id",
            "must start with a lowercase ASCII letter or digit",
        ));
    }
    if !bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_') {
        return Err(invalid(
            id,
            "id",
            "use only lowercase ASCII letters, digits, '-' or '_'",
        ));
    }
    Ok(())
}

fn validate_branch(tool_id: &str, branch: &str) -> Result<(), CatalogError> {
    if branch.is_empty() {
        return Err(invalid(tool_id, "branch", "cannot be empty"));
    }
    if branch
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err(invalid(
            tool_id,
            "branch",
            "cannot contain whitespace or control characters",
        ));
    }
    if branch.starts_with('-') || branch.starts_with('/') || branch.starts_with('.') {
        return Err(invalid(
            tool_id,
            "branch",
            "cannot start with '-', '/' or '.'",
        ));
    }
    if branch.ends_with('/') || branch.ends_with(".lock") {
        return Err(invalid(tool_id, "branch", "cannot end with '/' or '.lock'"));
    }
    for forbidden in ["..", "~", "^", ":", "?", "*", "[", "\\", "@{"] {
        if branch.contains(forbidden) {
            return Err(invalid(
                tool_id,
                "branch",
                &format!("cannot contain '{forbidden}'"),
            ));
        }
    }
    Ok(())
}

fn validate_relative_subpath(
    tool_id: &str,
    field: &'static str,
    value: &str,
) -> Result<(), CatalogError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(invalid(tool_id, field, "cannot be empty"));
    }
    if trimmed.starts_with('-') {
        return Err(invalid(tool_id, field, "cannot start with '-'"));
    }
    let path = Path::new(trimmed);
    if path.is_absolute() {
        return Err(invalid(tool_id, field, "must be a relative path"));
    }
    for component in path.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(invalid(
                    tool_id,
                    field,
                    "cannot escape the tool source directory",
                ));
            }
        }
    }
    Ok(())
}

fn validate_binary_name(tool_id: &str, binary: &str, required: bool) -> Result<(), CatalogError> {
    let trimmed = binary.trim();
    if trimmed.is_empty() {
        return if required {
            Err(invalid(tool_id, "binary", "cannot be empty"))
        } else {
            Ok(())
        };
    }
    if trimmed.starts_with('-')
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed == "."
        || trimmed == ".."
    {
        return Err(invalid(tool_id, "binary", "must be a single file name"));
    }
    Ok(())
}

fn validate_prerequisite_name(tool_id: &str, name: &str) -> Result<(), CatalogError> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
        || trimmed.contains('/')
        || trimmed.contains('\\')
    {
        return Err(invalid(
            tool_id,
            "requires",
            "each prerequisite must be a valid executable name",
        ));
    }
    Ok(())
}

fn validate_icon(tool_id: &str, icon: &ToolIcon) -> Result<(), CatalogError> {
    match icon {
        ToolIcon::Monogram { text } => {
            let count = text.trim().chars().count();
            if count == 0 || count > MAX_MONOGRAM_CHARS {
                return Err(invalid(
                    tool_id,
                    "icon",
                    "monogram must be between 1 and 4 characters",
                ));
            }
        }
        ToolIcon::Image { file_name } => {
            let trimmed = file_name.trim();
            if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') {
                return Err(invalid(
                    tool_id,
                    "icon",
                    "image icon must be a plain file name",
                ));
            }
            let path = Path::new(trimmed);
            let mut components = path.components();
            if !matches!(
                (components.next(), components.next()),
                (Some(Component::Normal(_)), None)
            ) {
                return Err(invalid(
                    tool_id,
                    "icon",
                    "image icon must not contain directory traversal",
                ));
            }
            let ext = path
                .extension()
                .and_then(|value| value.to_str())
                .map(|value| value.to_ascii_lowercase())
                .unwrap_or_default();
            if !SUPPORTED_ICON_EXTENSIONS.contains(&ext.as_str()) {
                return Err(invalid(
                    tool_id,
                    "icon",
                    "unsupported image extension (use png, jpg, jpeg, webp, or svg)",
                ));
            }
        }
    }
    Ok(())
}

pub fn derive_monogram(source: &str) -> Option<String> {
    let words: Vec<Vec<char>> = source
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.chars().collect())
        .collect();

    if words.len() >= 2 {
        let mut out = String::new();
        out.push(words[0][0]);
        out.push(words[1][0]);
        return Some(out.to_uppercase());
    }
    let single = words.first()?;
    let out: String = single.iter().take(2).collect();
    (!out.is_empty()).then(|| out.to_uppercase())
}

pub fn slugify_tool_id(raw: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;

    for ch in raw.chars() {
        let mapped = match ch {
            'ğ' | 'Ğ' => Some('g'),
            'ü' | 'Ü' => Some('u'),
            'ş' | 'Ş' => Some('s'),
            'ı' | 'İ' => Some('i'),
            'ö' | 'Ö' => Some('o'),
            'ç' | 'Ç' => Some('c'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            _ => None,
        };
        if let Some(ch) = mapped {
            slug.push(ch);
            last_dash = false;
        } else if !slug.is_empty() && !last_dash {
            slug.push('-');
            last_dash = true;
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }
    slug.truncate(MAX_TOOL_ID_LEN);
    while slug.ends_with('-') {
        slug.pop();
    }
    slug
}

pub fn parse_requires_list(raw: &str) -> Vec<String> {
    raw.split([',', ';', '\n'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn parse_command_args(raw: &str) -> Vec<String> {
    raw.split_whitespace().map(str::to_owned).collect()
}

pub fn collect_prerequisite_names(tools: &[ToolSpec], core: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = core.iter().map(|s| (*s).to_owned()).collect();
    for spec in tools {
        for req in spec.effective_prerequisites() {
            if !names.iter().any(|existing| existing == req) {
                names.push(req.to_owned());
            }
        }
    }
    names
}

fn trim_optional(value: Option<String>) -> Option<String> {
    value
        .map(|raw| raw.trim().to_owned())
        .filter(|trimmed| !trimmed.is_empty())
}

fn require_non_empty(tool_id: &str, field: &'static str, value: &str) -> Result<(), CatalogError> {
    if value.trim().is_empty() {
        return Err(invalid(tool_id, field, "cannot be empty"));
    }
    Ok(())
}

fn invalid(tool_id: &str, field: &'static str, reason: &str) -> CatalogError {
    CatalogError::InvalidField {
        tool_id: tool_id.to_owned(),
        field,
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Catalog, ToolIcon, ToolKind, ToolOrigin, ToolSpec, ToolSpecDraft, redact_url_credentials,
        resolve_git_url,
    };
    use crate::error::CatalogError;

    #[test]
    fn bundled_catalog_parses_all_eight_tools_with_descriptions_and_monograms() {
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
                "check-it",
            ]
        );

        let expected_monograms = [
            ("kb", "KB"),
            ("notion-page", "NP"),
            ("clean-skillcraft", "CS"),
            ("law-of-demeter", "LD"),
            ("coding-principles", "CP"),
            ("clean-software-concerns", "SC"),
            ("dsh-bridge", "DB"),
            ("check-it", "CI"),
        ];
        for (id, mono) in expected_monograms {
            let tool = catalog.find(id).expect("tool should exist");
            assert!(!tool.description().is_empty(), "{id} needs a description");
            assert_eq!(
                tool.effective_monogram(),
                mono,
                "monogram mismatch for {id}"
            );
            assert_eq!(catalog.origin(id), Some(ToolOrigin::Bundled));
        }

        let lod = catalog
            .find("law-of-demeter")
            .expect("law-of-demeter should exist");
        assert_eq!(lod.kind(), ToolKind::CargoBin);
        assert_eq!(lod.crate_path(), Some("crates/cli"));
        assert_eq!(lod.binary(), Some("law-of-demeter"));

        let check_it = catalog.find("check-it").expect("check-it should exist");
        assert_eq!(check_it.kind(), ToolKind::CargoBin);
        assert_eq!(check_it.crate_path(), Some("crates/check-it-cli"));
        assert_eq!(check_it.binary(), Some("check-it"));
        assert!(lod.clean_target());
        assert_eq!(
            lod.git_url(),
            "https://github.com/saadettinBerber/law-of-demeter.git"
        );
    }

    #[test]
    fn resolves_multihost_git_urls_and_github_shorthand() {
        assert_eq!(
            resolve_git_url("owner/repo"),
            "https://github.com/owner/repo.git"
        );
        assert_eq!(
            resolve_git_url("owner/repo.git"),
            "https://github.com/owner/repo.git"
        );
        assert_eq!(
            resolve_git_url("git@bitbucket.org:team/private-app.git"),
            "git@bitbucket.org:team/private-app.git"
        );
        assert_eq!(
            resolve_git_url("https://gitlab.com/group/sub/project.git"),
            "https://gitlab.com/group/sub/project.git"
        );
        assert_eq!(
            resolve_git_url("ssh://git@git.example.com:2222/org/repo.git"),
            "ssh://git@git.example.com:2222/org/repo.git"
        );
        assert_eq!(
            resolve_git_url("file:///tmp/bare.git"),
            "file:///tmp/bare.git"
        );
    }

    #[test]
    fn redacts_https_credentials_without_touching_ssh_urls() {
        assert_eq!(
            redact_url_credentials("Cloning https://user:secret@bitbucket.org/team/repo.git"),
            "Cloning https://***@bitbucket.org/team/repo.git"
        );
        assert_eq!(
            redact_url_credentials("fatal: https://token123@github.com/org/repo.git not found"),
            "fatal: https://***@github.com/org/repo.git not found"
        );
        assert_eq!(
            redact_url_credentials("Cloning git@bitbucket.org:team/repo.git"),
            "Cloning git@bitbucket.org:team/repo.git"
        );
    }

    #[test]
    fn rejects_duplicate_tool_ids_and_invalid_fields() {
        let duplicate = r#"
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
        let err = Catalog::parse(duplicate).expect_err("duplicate id should fail");
        assert!(matches!(err, CatalogError::DuplicateToolId(id) if id == "kb"));

        let missing_binary = r#"
[[tool]]
id = "demo"
name = "Demo"
repo = "owner/demo"
branch = "main"
kind = "cargo_bin"
"#;
        let err = Catalog::parse(missing_binary).expect_err("missing binary should fail");
        assert!(matches!(
            err,
            CatalogError::InvalidField { tool_id, field, .. }
            if tool_id == "demo" && field == "binary"
        ));
    }

    #[test]
    fn validates_option_injection_path_traversal_and_custom_command() {
        let base_draft = ToolSpecDraft {
            id: "my-app".to_owned(),
            name: "My App".to_owned(),
            description: "Private Bitbucket app".to_owned(),
            repo: "git@bitbucket.org:team/my-app.git".to_owned(),
            branch: "develop".to_owned(),
            kind: ToolKind::CustomCommand,
            crate_path: None,
            binary: None,
            post_install: Vec::new(),
            clean_target: false,
            link_subpath: None,
            requires: vec!["node".to_owned(), "git".to_owned(), "node".to_owned()],
            install_command: Some("npm ci && npm run build".to_owned()),
            working_dir: Some("packages/cli".to_owned()),
            icon: Some(ToolIcon::Image {
                file_name: "my-app-123.svg".to_owned(),
            }),
        };

        let valid = ToolSpec::from_draft(base_draft.clone()).expect("valid custom command");
        assert_eq!(valid.effective_prerequisites(), vec!["git", "node"]);
        assert_eq!(valid.icon_file_name(), Some("my-app-123.svg"));

        let mut bad_repo = base_draft.clone();
        bad_repo.repo = "--upload-pack=evil".to_owned();
        assert!(ToolSpec::from_draft(bad_repo).is_err());

        let mut bad_branch = base_draft.clone();
        bad_branch.branch = "--exec".to_owned();
        assert!(ToolSpec::from_draft(bad_branch).is_err());

        let mut bad_id = base_draft.clone();
        bad_id.id = "../escape".to_owned();
        assert!(ToolSpec::from_draft(bad_id).is_err());

        let mut bad_cmd = base_draft.clone();
        bad_cmd.install_command = Some("   ".to_owned());
        assert!(ToolSpec::from_draft(bad_cmd).is_err());

        let mut bad_dir = base_draft.clone();
        bad_dir.working_dir = Some("../outside".to_owned());
        assert!(ToolSpec::from_draft(bad_dir).is_err());

        let mut bad_icon = base_draft;
        bad_icon.icon = Some(ToolIcon::Image {
            file_name: "../evil.png".to_owned(),
        });
        assert!(ToolSpec::from_draft(bad_icon).is_err());
    }

    #[test]
    fn slugifies_parses_lists_and_collects_prerequisites() {
        assert_eq!(super::slugify_tool_id("Özel Proje CLI!"), "ozel-proje-cli");
        assert_eq!(
            super::slugify_tool_id("  My__Internal  App "),
            "my-internal-app"
        );
        assert_eq!(
            super::parse_requires_list("node, python3;  make\nbun"),
            vec!["node", "python3", "make", "bun"]
        );
        assert_eq!(
            super::parse_command_args("clean-skillcraft   install"),
            vec!["clean-skillcraft", "install"]
        );
        let custom = ToolSpec::from_draft(ToolSpecDraft {
            id: "py-tool".to_owned(),
            name: "Py Tool".to_owned(),
            description: String::new(),
            repo: "git@bitbucket.org:team/py-tool.git".to_owned(),
            branch: "main".to_owned(),
            kind: ToolKind::CustomCommand,
            crate_path: None,
            binary: None,
            post_install: Vec::new(),
            clean_target: false,
            link_subpath: None,
            requires: vec!["python3".to_owned(), "node".to_owned(), "make".to_owned()],
            install_command: Some("make install".to_owned()),
            working_dir: None,
            icon: None,
        })
        .expect("valid custom tool");
        let names = super::collect_prerequisite_names(&[custom], super::CORE_PREREQUISITES);
        assert_eq!(
            names,
            vec!["git", "cargo", "node", "dsh", "python3", "make"]
        );
        assert_eq!(
            "custom-command".parse::<ToolKind>().expect("parse kind"),
            ToolKind::CustomCommand
        );
        assert_eq!(ToolKind::CustomCommand.as_str(), "custom_command");
        assert_eq!(ToolOrigin::BundledOverridden.as_str(), "bundled_overridden");
    }

    #[test]
    fn extracts_repo_slug_from_shorthand_https_ssh_and_rejects_invalid() {
        assert_eq!(super::extract_repo_slug("owner/my-repo"), Some("my-repo"));
        assert_eq!(
            super::extract_repo_slug("owner/my-repo.git"),
            Some("my-repo")
        );
        assert_eq!(super::extract_repo_slug("owner/my-repo/"), Some("my-repo"));
        assert_eq!(
            super::extract_repo_slug("https://github.com/owner/my-repo.git"),
            Some("my-repo")
        );
        assert_eq!(
            super::extract_repo_slug("https://github.com/owner/my-repo/"),
            Some("my-repo")
        );
        assert_eq!(
            super::extract_repo_slug("https://gitlab.com/group/sub/my-repo.git/"),
            Some("my-repo")
        );
        assert_eq!(
            super::extract_repo_slug("git@github.com:owner/my-repo.git"),
            Some("my-repo")
        );
        assert_eq!(
            super::extract_repo_slug("git@bitbucket.org:team/my-repo"),
            Some("my-repo")
        );
        assert_eq!(
            super::extract_repo_slug("ssh://git@github.com:22/owner/my-repo.git"),
            Some("my-repo")
        );
        assert_eq!(
            super::extract_repo_slug("file:///tmp/repos/my-repo.git"),
            Some("my-repo")
        );
        assert_eq!(super::extract_repo_slug(""), None);
        assert_eq!(super::extract_repo_slug("   "), None);
        assert_eq!(super::extract_repo_slug("owner/"), None);
        assert_eq!(super::extract_repo_slug("single-segment"), None);
        assert_eq!(super::extract_repo_slug("https://github.com/"), None);
        assert_eq!(super::extract_repo_slug("owner/.git"), None);
        assert_eq!(super::extract_repo_slug("owner/.."), None);
        assert_eq!(super::extract_repo_slug("git@github.com:"), None);

        let catalog = super::Catalog::bundled().expect("bundled catalog");
        let kb = catalog.find("kb").expect("kb exists");
        assert_eq!(kb.repo_slug(), Some("knowledge-bank"));
    }
}

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::{App, AppContext, Context, Entity, Window, component::input::InputState};
use launcher_catalog::{
    SUPPORTED_ICON_EXTENSIONS, ToolIcon, ToolKind, ToolOrigin, ToolSpec, ToolSpecDraft,
};

pub const MAX_ICON_FILE_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolEditorMode {
    Editing {
        tool_id: String,
        is_builtin: bool,
        is_customized: bool,
    },
    Creating,
}

impl ToolEditorMode {
    pub fn editing_tool_id(&self) -> Option<&str> {
        match self {
            Self::Editing { tool_id, .. } => Some(tool_id.as_str()),
            Self::Creating => None,
        }
    }

    pub fn is_creating(&self) -> bool {
        matches!(self, Self::Creating)
    }
}

pub struct ToolEditorState {
    pub mode: ToolEditorMode,
    pub kind: ToolKind,
    pub clean_target: bool,
    pub icon_file_name: Option<String>,
    pub pending_icon_source: Option<PathBuf>,
    pub icon_removed: bool,
    pub id_manually_edited: bool,
    pub syncing_inputs: bool,
    pub confirming_delete: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub id_input: Entity<InputState>,
    pub name_input: Entity<InputState>,
    pub description_input: Entity<InputState>,
    pub monogram_input: Entity<InputState>,
    pub repo_input: Entity<InputState>,
    pub branch_input: Entity<InputState>,
    pub crate_path_input: Entity<InputState>,
    pub binary_input: Entity<InputState>,
    pub post_install_input: Entity<InputState>,
    pub link_subpath_input: Entity<InputState>,
    pub requires_input: Entity<InputState>,
    pub install_command_input: Entity<InputState>,
    pub working_dir_input: Entity<InputState>,
}

impl ToolEditorState {
    pub fn new(window: &mut Window, cx: &mut Context<crate::app::LauncherApp>) -> Self {
        let id_input = cx.new(|cx| InputState::new(window, cx).placeholder("ornek-uygulama"));
        let name_input = cx.new(|cx| InputState::new(window, cx).placeholder("Örnek Uygulama"));
        let description_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Kısa açıklama…"));
        let monogram_input = cx.new(|cx| InputState::new(window, cx).placeholder("ÖU"));
        let repo_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("owner/repo veya git@bitbucket.org:ekip/proje.git")
        });
        let branch_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value("main")
                .placeholder("main")
        });
        let crate_path_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("crates/cli (opsiyonel)"));
        let binary_input = cx.new(|cx| InputState::new(window, cx).placeholder("cli-adi"));
        let post_install_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("clean-skillcraft install"));
        let link_subpath_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("principles (opsiyonel)"));
        let requires_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("node, python3, dsh"));
        let install_command_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("npm ci && npm run build"));
        let working_dir_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("packages/cli (opsiyonel)"));

        Self {
            mode: ToolEditorMode::Creating,
            kind: ToolKind::CustomCommand,
            clean_target: true,
            icon_file_name: None,
            pending_icon_source: None,
            icon_removed: false,
            id_manually_edited: false,
            syncing_inputs: false,
            confirming_delete: false,
            error: None,
            notice: None,
            id_input,
            name_input,
            description_input,
            monogram_input,
            repo_input,
            branch_input,
            crate_path_input,
            binary_input,
            post_install_input,
            link_subpath_input,
            requires_input,
            install_command_input,
            working_dir_input,
        }
    }

    pub fn load_tool(
        &mut self,
        spec: &ToolSpec,
        origin: ToolOrigin,
        window: &mut Window,
        cx: &mut Context<crate::app::LauncherApp>,
    ) {
        self.syncing_inputs = true;
        self.mode = ToolEditorMode::Editing {
            tool_id: spec.id().to_owned(),
            is_builtin: matches!(origin, ToolOrigin::Bundled | ToolOrigin::BundledOverridden),
            is_customized: origin == ToolOrigin::BundledOverridden,
        };
        self.kind = spec.kind();
        self.clean_target = spec.clean_target();
        self.icon_file_name = spec.icon_file_name().map(str::to_owned);
        self.pending_icon_source = None;
        self.icon_removed = false;
        self.id_manually_edited = true;
        self.confirming_delete = false;
        self.error = None;
        self.notice = None;

        let monogram_value = match spec.icon() {
            Some(ToolIcon::Monogram { text }) => text.clone(),
            _ => String::new(),
        };

        set_input(&self.id_input, spec.id(), window, cx);
        set_input(&self.name_input, spec.name(), window, cx);
        set_input(&self.description_input, spec.description(), window, cx);
        set_input(&self.monogram_input, &monogram_value, window, cx);
        set_input(&self.repo_input, spec.repo(), window, cx);
        set_input(&self.branch_input, spec.branch(), window, cx);
        set_input(
            &self.crate_path_input,
            spec.crate_path().unwrap_or(""),
            window,
            cx,
        );
        set_input(&self.binary_input, spec.binary().unwrap_or(""), window, cx);
        set_input(
            &self.post_install_input,
            &spec.post_install().join(" "),
            window,
            cx,
        );
        set_input(
            &self.link_subpath_input,
            spec.link_subpath().unwrap_or(""),
            window,
            cx,
        );
        set_input(
            &self.requires_input,
            &spec.requires().join(", "),
            window,
            cx,
        );
        set_input(
            &self.install_command_input,
            spec.install_command().unwrap_or(""),
            window,
            cx,
        );
        set_input(
            &self.working_dir_input,
            spec.working_dir().unwrap_or(""),
            window,
            cx,
        );
        self.syncing_inputs = false;
    }

    pub fn start_new(&mut self, window: &mut Window, cx: &mut Context<crate::app::LauncherApp>) {
        self.syncing_inputs = true;
        self.mode = ToolEditorMode::Creating;
        self.kind = ToolKind::CustomCommand;
        self.clean_target = true;
        self.icon_file_name = None;
        self.pending_icon_source = None;
        self.icon_removed = false;
        self.id_manually_edited = false;
        self.confirming_delete = false;
        self.error = None;
        self.notice = None;

        set_input(&self.id_input, "", window, cx);
        set_input(&self.name_input, "", window, cx);
        set_input(&self.description_input, "", window, cx);
        set_input(&self.monogram_input, "", window, cx);
        set_input(&self.repo_input, "", window, cx);
        set_input(&self.branch_input, "main", window, cx);
        set_input(&self.crate_path_input, "", window, cx);
        set_input(&self.binary_input, "", window, cx);
        set_input(&self.post_install_input, "", window, cx);
        set_input(&self.link_subpath_input, "", window, cx);
        set_input(&self.requires_input, "", window, cx);
        set_input(&self.install_command_input, "", window, cx);
        set_input(&self.working_dir_input, "", window, cx);
        self.syncing_inputs = false;
    }

    pub fn preview_icon_path(&self, icons_dir: &Path) -> Option<PathBuf> {
        if let Some(pending) = &self.pending_icon_source {
            return Some(pending.clone());
        }
        if self.icon_removed {
            return None;
        }
        self.icon_file_name
            .as_deref()
            .map(|file_name| icons_dir.join(file_name))
    }

    pub fn preview_monogram(&self, cx: &App) -> String {
        let custom = self.monogram_input.read(cx).value().to_string();
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return trimmed.to_uppercase();
        }
        let name = self.name_input.read(cx).value().to_string();
        let id = self.id_input.read(cx).value().to_string();
        derive_preview_monogram(&name)
            .or_else(|| derive_preview_monogram(&id))
            .unwrap_or_else(|| "TL".to_owned())
    }

    pub fn build_draft(&self, resolved_icon: Option<ToolIcon>, cx: &App) -> ToolSpecDraft {
        let id = match &self.mode {
            ToolEditorMode::Editing { tool_id, .. } => tool_id.clone(),
            ToolEditorMode::Creating => self.id_input.read(cx).value().to_string(),
        };
        let post_install = parse_command_args(&self.post_install_input.read(cx).value());
        let requires = parse_requires_list(&self.requires_input.read(cx).value());

        ToolSpecDraft {
            id,
            name: self.name_input.read(cx).value().to_string(),
            description: self.description_input.read(cx).value().to_string(),
            repo: self.repo_input.read(cx).value().to_string(),
            branch: self.branch_input.read(cx).value().to_string(),
            kind: self.kind,
            crate_path: opt_input(&self.crate_path_input, cx),
            binary: opt_input(&self.binary_input, cx),
            post_install,
            clean_target: self.clean_target,
            link_subpath: opt_input(&self.link_subpath_input, cx),
            requires,
            install_command: opt_input(&self.install_command_input, cx),
            working_dir: opt_input(&self.working_dir_input, cx),
            icon: resolved_icon,
        }
    }
}

fn set_input(
    input: &Entity<InputState>,
    value: &str,
    window: &mut Window,
    cx: &mut Context<crate::app::LauncherApp>,
) {
    let text = value.to_owned();
    input.update(cx, |state, cx| state.set_value(text, window, cx));
}

fn opt_input(input: &Entity<InputState>, cx: &App) -> Option<String> {
    let raw = input.read(cx).value().to_string();
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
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
    slug.truncate(64);
    while slug.ends_with('-') {
        slug.pop();
    }
    slug
}

pub fn validate_icon_source(path: &Path) -> Result<String, String> {
    let metadata = fs::metadata(path).map_err(|err| format!("Görsel dosyası okunamadı: {err}"))?;
    if !metadata.is_file() {
        return Err("Seçilen yol bir dosya değil.".to_owned());
    }
    if metadata.len() > MAX_ICON_FILE_BYTES {
        return Err("Görsel boyutu en fazla 5 MB olabilir.".to_owned());
    }
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_default();
    if !SUPPORTED_ICON_EXTENSIONS.contains(&ext.as_str()) {
        return Err("Desteklenen formatlar: PNG, JPG, JPEG, WebP, SVG.".to_owned());
    }
    Ok(ext)
}

pub fn import_icon_file(source: &Path, icons_dir: &Path, tool_id: &str) -> Result<String, String> {
    let ext = validate_icon_source(source)?;
    fs::create_dir_all(icons_dir).map_err(|err| format!("Simge klasörü oluşturulamadı: {err}"))?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let safe_id = slugify_tool_id(tool_id);
    let prefix = if safe_id.is_empty() { "tool" } else { &safe_id };
    let file_name = format!("{prefix}-{stamp}.{ext}");
    let dest = icons_dir.join(&file_name);

    fs::copy(source, &dest).map_err(|err| format!("Görsel kopyalanamadı: {err}"))?;
    Ok(file_name)
}

fn derive_preview_monogram(source: &str) -> Option<String> {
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

#[cfg(test)]
mod tests {
    use super::{
        import_icon_file, parse_command_args, parse_requires_list, slugify_tool_id,
        validate_icon_source,
    };
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn slugifies_turkish_and_mixed_tool_names() {
        assert_eq!(slugify_tool_id("Özel Proje CLI!"), "ozel-proje-cli");
        assert_eq!(slugify_tool_id("  My__Internal  App "), "my-internal-app");
        assert_eq!(slugify_tool_id("Şifre Yöneticisi"), "sifre-yoneticisi");
    }

    #[test]
    fn parses_requires_and_post_install_lists() {
        assert_eq!(
            parse_requires_list("node, python3;  make\nbun"),
            vec!["node", "python3", "make", "bun"]
        );
        assert_eq!(
            parse_command_args("clean-skillcraft   install"),
            vec!["clean-skillcraft", "install"]
        );
    }

    #[test]
    fn validates_and_imports_supported_icon_files() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "dev-launcher-editor-icon-{}-{seq}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");

        let valid_src = dir.join("logo.SVG");
        let bad_src = dir.join("notes.txt");
        let icons_dir = dir.join("icons");
        fs::write(&valid_src, b"<svg></svg>").expect("write svg");
        fs::write(&bad_src, b"plain").expect("write txt");

        assert!(validate_icon_source(&bad_src).is_err());
        let imported = import_icon_file(&valid_src, &icons_dir, "my-app").expect("import svg");
        assert!(imported.starts_with("my-app-"));
        assert!(imported.ends_with(".svg"));
        assert!(icons_dir.join(&imported).is_file());

        let _ = fs::remove_dir_all(&dir);
    }
}

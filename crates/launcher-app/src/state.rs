use std::collections::BTreeMap;
use std::path::{Component, Path};

use gpui_kit::Hsla;
use launcher_catalog::{
    ExternalInstallation, ExternalSource, ExternalVersionState, InstalledState, ToolKind, ToolSpec,
    ToolStatus,
};
use launcher_platform::PrerequisiteStatus;
use launcher_self_update::{BuildInfo, UpToDateChannel, UpdateChannel};

use crate::guide::fold_turkish_lower;
use crate::theme::ThemePalette;
use crate::widgets::ButtonKind;

pub const SELF_UPDATE_TOOL_ID: &str = "dev-launcher";
pub const CLI_SELF_UPDATE_TOOL_ID: &str = "dev-launcher-cli";
pub const BUILD_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD_SHA: Option<&str> = option_env!("DEV_LAUNCHER_BUILD_SHA");

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SelfUpdateUiState {
    #[default]
    Idle,
    Checking,
    UpToDate(UpToDateChannel),
    Available(UpdateChannel),
    Updating(UpdateChannel),
    Error(String),
}

impl SelfUpdateUiState {
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Updating(_))
    }

    pub fn is_updating(&self) -> bool {
        matches!(self, Self::Updating(_))
    }

    pub fn can_check(&self) -> bool {
        !self.is_busy()
    }

    pub fn available_channel(&self) -> Option<&UpdateChannel> {
        match self {
            Self::Available(channel) => Some(channel),
            _ => None,
        }
    }

    pub fn badge_label(&self) -> &'static str {
        match self {
            Self::Idle => "BEKLİYOR",
            Self::Checking => "KONTROL EDİLİYOR",
            Self::UpToDate(_) => "GÜNCEL",
            Self::Available(_) => "GÜNCELLEME VAR",
            Self::Updating(_) => "GÜNCELLENİYOR",
            Self::Error(_) => "HATA",
        }
    }

    pub fn badge_color(&self, palette: &ThemePalette) -> Hsla {
        match self {
            Self::Idle => palette.text_secondary,
            Self::Checking | Self::Updating(_) => palette.accent_text,
            Self::UpToDate(_) => palette.status_success,
            Self::Available(_) => palette.status_warning,
            Self::Error(_) => palette.status_error,
        }
    }

    pub fn header_pill_label(&self) -> Option<&'static str> {
        matches!(self, Self::Available(_)).then_some("Güncelleme var")
    }

    pub fn check_button_label(&self) -> &'static str {
        if matches!(self, Self::Checking) {
            "Kontrol Ediliyor…"
        } else {
            "Güncellemeyi Kontrol Et"
        }
    }

    pub fn update_button_label(&self) -> &'static str {
        if self.is_updating() {
            "Güncelleniyor…"
        } else {
            "Güncelle ve Yeniden Başlat"
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CliSelfUpdateUiState {
    #[default]
    Idle,
    Checking,
    NotInstalled(UpdateChannel),
    UpToDate(UpToDateChannel),
    Available(UpdateChannel),
    Installing(UpdateChannel),
    Updating(UpdateChannel),
    Error(String),
}

impl CliSelfUpdateUiState {
    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Installing(_) | Self::Updating(_)
        )
    }

    pub fn is_applying(&self) -> bool {
        matches!(self, Self::Installing(_) | Self::Updating(_))
    }

    pub fn can_check(&self) -> bool {
        !self.is_busy()
    }

    pub fn has_update_available(&self) -> bool {
        matches!(self, Self::Available(_))
    }

    pub fn action_channel(&self) -> Option<&UpdateChannel> {
        match self {
            Self::NotInstalled(channel) | Self::Available(channel) => Some(channel),
            _ => None,
        }
    }

    pub fn badge_label(&self) -> &'static str {
        match self {
            Self::Idle => "BEKLİYOR",
            Self::Checking => "KONTROL EDİLİYOR",
            Self::NotInstalled(_) => "KURULU DEĞİL",
            Self::UpToDate(_) => "GÜNCEL",
            Self::Available(_) => "GÜNCELLEME VAR",
            Self::Installing(_) => "KURULUYOR",
            Self::Updating(_) => "GÜNCELLENİYOR",
            Self::Error(_) => "HATA",
        }
    }

    pub fn badge_color(&self, palette: &ThemePalette) -> Hsla {
        match self {
            Self::Idle => palette.text_secondary,
            Self::Checking | Self::Installing(_) | Self::Updating(_) => palette.accent_text,
            Self::UpToDate(_) => palette.status_success,
            Self::NotInstalled(_) | Self::Available(_) => palette.status_warning,
            Self::Error(_) => palette.status_error,
        }
    }

    pub fn check_button_label(&self) -> &'static str {
        if matches!(self, Self::Checking) {
            "Kontrol Ediliyor…"
        } else {
            "Kontrol Et"
        }
    }

    pub fn primary_button_label(&self) -> &'static str {
        match self {
            Self::NotInstalled(_) => "CLI'ı Kur",
            Self::Installing(_) => "Kuruluyor…",
            Self::Updating(_) => "Güncelleniyor…",
            _ => "CLI'ı Güncelle",
        }
    }
}

pub fn format_cli_build_version(build: Option<&BuildInfo>) -> String {
    let Some(info) = build else {
        return "Sistemde kurulu değil".to_owned();
    };
    match info
        .commit_sha
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(commit) => format!("dev-launcher-cli v{} ({})", info.version, short_sha(commit)),
        None => format!("dev-launcher-cli v{}", info.version),
    }
}

pub fn format_build_version(version: &str, sha: Option<&str>) -> String {
    match sha.map(str::trim).filter(|value| !value.is_empty()) {
        Some(commit) => format!("dev-launcher v{version} ({})", short_sha(commit)),
        None => format!("dev-launcher v{version}"),
    }
}

pub fn format_update_source(channel: &UpdateChannel) -> &'static str {
    match channel {
        UpdateChannel::Release(_) => "GitHub Release",
        UpdateChannel::SourceBuild { .. } => "Kaynaktan Derleme",
    }
}

pub fn format_candidate_summary_with_current(
    channel: &UpdateChannel,
    current_sha: Option<&str>,
) -> String {
    match channel {
        UpdateChannel::Release(info) => format!("{} hazır", info.tag),
        UpdateChannel::SourceBuild { remote_sha, .. } => {
            match current_sha.map(str::trim).filter(|value| !value.is_empty()) {
                Some(cur) => format!(
                    "Yeni commit hazır: {} → {}",
                    short_sha(cur),
                    short_sha(remote_sha)
                ),
                None => format!("Yeni commit ({}) hazır", short_sha(remote_sha)),
            }
        }
    }
}

pub fn format_up_to_date_source(channel: UpToDateChannel) -> &'static str {
    match channel {
        UpToDateChannel::Release => "GitHub Release",
        UpToDateChannel::SourceBuild => "Kaynaktan kontrol",
    }
}

pub fn is_log_tool_active(
    selected_tool: Option<&str>,
    runtimes: &BTreeMap<String, ToolRuntime>,
    self_updates: (&SelfUpdateUiState, &CliSelfUpdateUiState),
) -> bool {
    let (self_update, cli_self_update) = self_updates;
    if selected_tool == Some(SELF_UPDATE_TOOL_ID) {
        return self_update.is_updating();
    }
    if selected_tool == Some(CLI_SELF_UPDATE_TOOL_ID) {
        return cli_self_update.is_applying();
    }
    selected_tool.is_some_and(|id| runtimes.get(id).is_some_and(|rt| rt.building))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolFilter {
    All,
    Installed,
    Missing,
    Updates,
}

impl ToolFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Tümü",
            Self::Installed => "Yüklü",
            Self::Missing => "Eksik",
            Self::Updates => "Güncelleme Var",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveScreen {
    Tools,
    Settings,
    Guide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    Appearance,
    Tools,
    Sources,
    AutoUpdate,
    Prerequisites,
    About,
}

impl SettingsSection {
    pub const ALL: &'static [Self] = &[
        Self::Appearance,
        Self::Tools,
        Self::Sources,
        Self::AutoUpdate,
        Self::Prerequisites,
        Self::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Görünüm ve Renk",
            Self::Tools => "Araçlar ve Katalog",
            Self::Sources => "Kaynak ve Keşif",
            Self::AutoUpdate => "Otomatik Güncelleme",
            Self::Prerequisites => "Sistem Önkoşulları",
            Self::About => "Hakkında",
        }
    }

    fn search_keywords(self) -> &'static str {
        match self {
            Self::Appearance => {
                "görünüm renk tema modu sistem koyu açık vurgu rengi mavi zümrüt kehribar mercan mor grafit hex kontrast canlı önizleme"
            }
            Self::Tools => {
                "araçlar katalog yeni araç repo url dal branch simge görsel ikon monogram kurulum komutu post_install harici yol varsayılana dön user_catalog.json"
            }
            Self::Sources => {
                "kaynak dizini sources otomatik keşif tarama klasörleri discovery_dirs harici git fast-forward"
            }
            Self::AutoUpdate => {
                "otomatik güncelleme kontrol aralığı 15 dk 30 dk 60 dk kapalı derleme sonrası target klasörünü temizle cargo clean clean_target"
            }
            Self::Prerequisites => "sistem önkoşulları önkoşulları tara path hazır eksik",
            Self::About => {
                "hakkında sürüm güncelleme kanalı kararlı release geliştirme main güncelleme kontrol et yeniden başlat github release kaynaktan derleme ayar dosyası kurulum kaydı kullanıcı kataloğu settings.json installed.json user_catalog.json dev-launcher cli dev-launcher-cli komut satırı"
            }
        }
    }
}

pub fn matching_settings_sections(
    query: &str,
    tools: &[ToolSpec],
    prerequisites: &[PrerequisiteStatus],
) -> Vec<SettingsSection> {
    let needle = fold_turkish_lower(query.trim());
    if needle.is_empty() {
        return SettingsSection::ALL.to_vec();
    }

    SettingsSection::ALL
        .iter()
        .copied()
        .filter(|section| settings_section_matches(*section, &needle, tools, prerequisites))
        .collect()
}

fn settings_section_matches(
    section: SettingsSection,
    needle: &str,
    tools: &[ToolSpec],
    prerequisites: &[PrerequisiteStatus],
) -> bool {
    if fold_turkish_lower(section.label()).contains(needle)
        || fold_turkish_lower(section.search_keywords()).contains(needle)
    {
        return true;
    }

    match section {
        SettingsSection::Tools => tools.iter().any(|spec| {
            fold_turkish_lower(spec.name()).contains(needle)
                || fold_turkish_lower(spec.id()).contains(needle)
                || fold_turkish_lower(spec.description()).contains(needle)
                || fold_turkish_lower(spec.repo()).contains(needle)
        }),
        SettingsSection::Prerequisites => prerequisites.iter().any(|status| {
            fold_turkish_lower(status.name()).contains(needle)
                || fold_turkish_lower(status.version().unwrap_or("")).contains(needle)
        }),
        _ => false,
    }
}

pub fn effective_settings_section(
    active: SettingsSection,
    matching: &[SettingsSection],
) -> Option<SettingsSection> {
    if matching.contains(&active) {
        Some(active)
    } else {
        matching.first().copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolBadgeKind {
    UpToDate,
    UpdateAvailable,
    External,
    Building,
    NotInstalled,
    MissingPrereq,
    Error,
}

impl ToolBadgeKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::UpToDate | Self::UpdateAvailable | Self::External => "YÜKLÜ",
            Self::Building => "DERLENİYOR",
            Self::NotInstalled => "YÜKLÜ DEĞİL",
            Self::MissingPrereq => "ÖNKOŞUL EKSİK",
            Self::Error => "HATA",
        }
    }

    pub fn color(self, palette: &ThemePalette) -> Hsla {
        match self {
            Self::UpToDate => palette.status_success,
            Self::UpdateAvailable => palette.status_warning,
            Self::External => palette.status_info,
            Self::Building => palette.accent_text,
            Self::NotInstalled => palette.text_secondary,
            Self::MissingPrereq | Self::Error => palette.status_error,
        }
    }

    pub fn action_button_kind(self) -> ButtonKind {
        match self {
            Self::UpdateAvailable | Self::NotInstalled => ButtonKind::Solid,
            Self::MissingPrereq | Self::Error => ButtonKind::DangerOutline,
            Self::External | Self::Building | Self::UpToDate => ButtonKind::Inset,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeDetailTone {
    Neutral,
    Muted,
    Success,
    Warning,
    Error,
    Info,
    Accent,
}

impl BadgeDetailTone {
    pub fn color(self, palette: &ThemePalette) -> Hsla {
        match self {
            Self::Neutral => palette.text_primary,
            Self::Muted => palette.text_secondary,
            Self::Success => palette.status_success,
            Self::Warning => palette.status_warning,
            Self::Error => palette.status_error,
            Self::Info => palette.status_info,
            Self::Accent => palette.accent_text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgeDetailRow {
    pub label: &'static str,
    pub value: String,
    pub monospace: bool,
    pub tone: BadgeDetailTone,
}

impl BadgeDetailRow {
    fn plain(label: &'static str, value: impl Into<String>, tone: BadgeDetailTone) -> Self {
        Self {
            label,
            value: value.into(),
            monospace: false,
            tone,
        }
    }

    fn mono(label: &'static str, value: impl Into<String>, tone: BadgeDetailTone) -> Self {
        Self {
            label,
            value: value.into(),
            monospace: true,
            tone,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgeDetail {
    pub title: String,
    pub rows: Vec<BadgeDetailRow>,
    pub hint: Option<String>,
}

impl BadgeDetail {
    fn new(title: impl Into<String>, rows: Vec<BadgeDetailRow>, hint: Option<String>) -> Self {
        Self {
            title: title.into(),
            rows,
            hint,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRuntime {
    pub status: ToolStatus,
    pub building: bool,
    pub stage_line: Option<String>,
    pub missing_prereq: Option<String>,
    pub last_error: Option<String>,
}

impl Default for ToolRuntime {
    fn default() -> Self {
        Self {
            status: ToolStatus::NotInstalled,
            building: false,
            stage_line: None,
            missing_prereq: None,
            last_error: None,
        }
    }
}

impl ToolRuntime {
    pub fn badge(&self) -> ToolBadgeKind {
        if self.building {
            return ToolBadgeKind::Building;
        }
        if self.last_error.is_some() {
            return ToolBadgeKind::Error;
        }
        if self.missing_prereq.is_some() {
            return ToolBadgeKind::MissingPrereq;
        }
        match self.status {
            ToolStatus::UpToDate { .. } => ToolBadgeKind::UpToDate,
            ToolStatus::UpdateAvailable { .. } => ToolBadgeKind::UpdateAvailable,
            ToolStatus::External { .. } => ToolBadgeKind::External,
            ToolStatus::NotInstalled => ToolBadgeKind::NotInstalled,
            ToolStatus::CheckFailed { .. } => ToolBadgeKind::Error,
        }
    }

    pub fn badge_color(&self, palette: &ThemePalette) -> Hsla {
        match self.badge() {
            ToolBadgeKind::External => match &self.status {
                ToolStatus::External {
                    version: ExternalVersionState::UpToDate { .. },
                    ..
                } => palette.status_success,
                ToolStatus::External {
                    version: ExternalVersionState::UpdateAvailable { .. },
                    ..
                } => palette.status_warning,
                _ => palette.status_info,
            },
            other => other.color(palette),
        }
    }

    pub fn badge_detail(&self, spec: &ToolSpec) -> BadgeDetail {
        if self.building {
            return self.building_badge_detail();
        }
        if let Some(err) = &self.last_error {
            return error_badge_detail("İşlem başarısız", err);
        }
        if let Some(missing) = &self.missing_prereq {
            return missing_prereq_badge_detail(missing);
        }
        self.status_badge_detail(spec)
    }

    fn building_badge_detail(&self) -> BadgeDetail {
        let stage = self
            .stage_line
            .clone()
            .unwrap_or_else(|| "Kurulum veya güncelleme sürüyor…".to_owned());
        let mut rows = vec![BadgeDetailRow::mono(
            "Aşama",
            stage,
            BadgeDetailTone::Accent,
        )];
        if let ToolStatus::UpdateAvailable { remote_sha, .. }
        | ToolStatus::External {
            version: ExternalVersionState::UpdateAvailable { remote_sha, .. },
            ..
        } = &self.status
        {
            rows.push(BadgeDetailRow::mono(
                "Hedef",
                short_sha(remote_sha),
                BadgeDetailTone::Neutral,
            ));
        }
        rows.push(BadgeDetailRow::plain(
            "Süre",
            "Toplam boyut bilinmiyor",
            BadgeDetailTone::Muted,
        ));
        BadgeDetail::new(
            "İşlem sürüyor",
            rows,
            Some("Çıktıyı görmek için “Logu Gör” düğmesini kullan.".to_owned()),
        )
    }

    fn status_badge_detail(&self, spec: &ToolSpec) -> BadgeDetail {
        match &self.status {
            ToolStatus::UpToDate { commit_sha } => up_to_date_badge_detail(commit_sha, spec.kind()),
            ToolStatus::UpdateAvailable {
                installed_sha,
                remote_sha,
            } => update_available_badge_detail(installed_sha, remote_sha, spec.branch()),
            ToolStatus::External {
                path,
                source,
                version,
            } => external_badge_detail(path, *source, version),
            ToolStatus::CheckFailed {
                installed_sha,
                reason,
            } => check_failed_badge_detail(installed_sha.as_deref(), reason),
            ToolStatus::NotInstalled => not_installed_badge_detail(spec),
        }
    }

    pub fn is_installed(&self) -> bool {
        matches!(
            self.status,
            ToolStatus::UpToDate { .. }
                | ToolStatus::UpdateAvailable { .. }
                | ToolStatus::External { .. }
                | ToolStatus::CheckFailed {
                    installed_sha: Some(_),
                    ..
                }
        )
    }

    pub fn has_update(&self) -> bool {
        matches!(
            self.status,
            ToolStatus::UpdateAvailable { .. }
                | ToolStatus::External {
                    version: ExternalVersionState::UpdateAvailable { .. },
                    ..
                }
        )
    }

    pub fn external_git_target(&self) -> Option<(&Path, ExternalSource)> {
        match &self.status {
            ToolStatus::External {
                path,
                source,
                version,
            } if version.is_git_backed() => Some((path.as_path(), *source)),
            _ => None,
        }
    }

    pub fn is_external_git_updatable(&self) -> bool {
        self.external_git_target().is_some()
    }

    pub fn action_button_kind(&self) -> ButtonKind {
        if self.badge() == ToolBadgeKind::External && self.has_external_update() {
            ButtonKind::Solid
        } else {
            self.badge().action_button_kind()
        }
    }

    pub fn primary_action_label(&self, kind: ToolKind) -> &'static str {
        match self.badge() {
            ToolBadgeKind::Building => "Logu Gör",
            ToolBadgeKind::Error => "Yeniden Dene",
            ToolBadgeKind::MissingPrereq => "Yeniden Tara",
            ToolBadgeKind::UpdateAvailable => "Güncelle",
            ToolBadgeKind::External => {
                if self.has_external_update() {
                    "Güncelle"
                } else if self.is_external_git_updatable() {
                    match kind {
                        ToolKind::KnowledgeRepo => "Eşitle",
                        ToolKind::CargoBin | ToolKind::ScriptTool | ToolKind::CustomCommand => {
                            "Yeniden Kur"
                        }
                    }
                } else {
                    "Yönetime Al"
                }
            }
            ToolBadgeKind::NotInstalled => "Kur",
            ToolBadgeKind::UpToDate => match kind {
                ToolKind::KnowledgeRepo => "Eşitle",
                ToolKind::CargoBin | ToolKind::ScriptTool | ToolKind::CustomCommand => {
                    "Yeniden Kur"
                }
            },
        }
    }

    pub fn primary_action_tooltip(&self, kind: ToolKind) -> &'static str {
        match self.badge() {
            ToolBadgeKind::Building => "Devam eden işlemin canlı çıktısını alt log panelinde açar.",
            ToolBadgeKind::Error => {
                if self.is_external_git_updatable() {
                    "Son başarısız harici güncelleme işlemini yeniden dener."
                } else {
                    "Son başarısız kurulum/güncelleme işlemini yeniden dener."
                }
            }
            ToolBadgeKind::MissingPrereq => {
                "Eksik sistem önkoşullarını PATH üzerinde yeniden tarar."
            }
            ToolBadgeKind::NotInstalled => match kind {
                ToolKind::KnowledgeRepo => {
                    "Depoyu sources/ dizinine klonlar ve kb bilgi bankasına bağlar."
                }
                ToolKind::CargoBin => {
                    "Depoyu sources/ dizinine klonlar, cargo install ile derler ve PATH'e kurar."
                }
                ToolKind::ScriptTool => {
                    "Depoyu sources/ dizinine klonlar ve kurulum betiğini çalıştırır."
                }
                ToolKind::CustomCommand => {
                    "Depoyu sources/ dizinine klonlar ve tanımlı kurulum komutunu çalıştırır."
                }
            },
            ToolBadgeKind::UpdateAvailable => match kind {
                ToolKind::KnowledgeRepo => {
                    "sources/ içindeki depoyu son sürüme çeker ve kb bağlantısını yeniler."
                }
                ToolKind::CargoBin => {
                    "sources/ içindeki depoyu son sürüme çeker ve ikiliyi yeniden derler."
                }
                ToolKind::ScriptTool | ToolKind::CustomCommand => {
                    "sources/ içindeki depoyu son sürüme çeker ve kurulum adımını çalıştırır."
                }
            },
            ToolBadgeKind::External => {
                if self.has_external_update() {
                    match kind {
                        ToolKind::KnowledgeRepo => {
                            "Harici git deposunu güvenli (fast-forward) günceller ve kb bağlantısını yeniler."
                        }
                        ToolKind::CargoBin => {
                            "Harici git deposunu fast-forward günceller ve ikiliyi yeniden derler (target/ temizlenmez)."
                        }
                        ToolKind::ScriptTool | ToolKind::CustomCommand => {
                            "Harici git deposunu fast-forward günceller ve kurulum adımını çalıştırır."
                        }
                    }
                } else if self.is_external_git_updatable() {
                    match kind {
                        ToolKind::KnowledgeRepo => {
                            "Araç zaten güncel. Harici git deposunu kontrol edip kb bağlantısını yeniler."
                        }
                        ToolKind::CargoBin => {
                            "Araç zaten güncel. Harici git deposundan ikiliyi zorla yeniden derler (target/ temizlenmez)."
                        }
                        ToolKind::ScriptTool | ToolKind::CustomCommand => {
                            "Araç zaten güncel. Harici git deposunda kurulum adımını baştan çalıştırır."
                        }
                    }
                } else {
                    "Depoyu sources/ dizinine klonlayıp derler; mevcut sistem dosyalarını silmez."
                }
            }
            ToolBadgeKind::UpToDate => match kind {
                ToolKind::KnowledgeRepo => {
                    "Araç zaten güncel. sources/ deposunu uzak dalla eşitleyip kb bağlantısını yeniler."
                }
                ToolKind::CargoBin => {
                    "Araç zaten güncel. sources/ deposundan ikiliyi sıfırdan yeniden derler ve kurar."
                }
                ToolKind::ScriptTool | ToolKind::CustomCommand => {
                    "Araç zaten güncel. sources/ deposunda kurulum adımını baştan çalıştırır."
                }
            },
        }
    }

    pub fn action_log_start_message(&self, kind: ToolKind) -> &'static str {
        match self.badge() {
            ToolBadgeKind::NotInstalled => "Kurulum başlatıldı.",
            ToolBadgeKind::UpdateAvailable => "Güncelleme başlatıldı.",
            ToolBadgeKind::External if self.has_external_update() => "Güncelleme başlatıldı.",
            ToolBadgeKind::External if !self.is_external_git_updatable() => {
                "Yönetime alma (sources/) başlatıldı."
            }
            ToolBadgeKind::UpToDate | ToolBadgeKind::External => match kind {
                ToolKind::KnowledgeRepo => "Eşitleme başlatıldı.",
                ToolKind::CargoBin | ToolKind::ScriptTool | ToolKind::CustomCommand => {
                    "Yeniden kurulum başlatıldı."
                }
            },
            ToolBadgeKind::Error => "İşlem yeniden deneniyor.",
            ToolBadgeKind::Building | ToolBadgeKind::MissingPrereq => {
                "Kurulum/güncelleme başlatıldı."
            }
        }
    }

    pub fn matches_filter(&self, filter: ToolFilter) -> bool {
        match filter {
            ToolFilter::All => true,
            ToolFilter::Installed => self.is_installed(),
            ToolFilter::Missing => !self.is_installed(),
            ToolFilter::Updates => self.has_update(),
        }
    }

    pub fn commit_summary(&self) -> String {
        match &self.status {
            ToolStatus::UpToDate { commit_sha } => short_sha(commit_sha),
            ToolStatus::UpdateAvailable {
                installed_sha,
                remote_sha,
            } => format!("{} → {}", short_sha(installed_sha), short_sha(remote_sha)),
            ToolStatus::CheckFailed {
                installed_sha: Some(sha),
                ..
            } => short_sha(sha),
            ToolStatus::External { version, .. } => match version {
                ExternalVersionState::UpToDate { local_sha } => short_sha(local_sha),
                ExternalVersionState::UpdateAvailable {
                    local_sha,
                    remote_sha,
                } => format!("{} → {}", short_sha(local_sha), short_sha(remote_sha)),
                ExternalVersionState::CheckFailed {
                    local_sha: Some(sha),
                    ..
                } => short_sha(sha),
                ExternalVersionState::Unknown | ExternalVersionState::CheckFailed { .. } => {
                    "Yüklü".to_owned()
                }
            },
            ToolStatus::NotInstalled | ToolStatus::CheckFailed { .. } => "–".to_owned(),
        }
    }

    pub fn has_external_update(&self) -> bool {
        matches!(
            self.status,
            ToolStatus::External {
                version: ExternalVersionState::UpdateAvailable { .. },
                ..
            }
        )
    }

    pub fn has_external_up_to_date(&self) -> bool {
        matches!(
            self.status,
            ToolStatus::External {
                version: ExternalVersionState::UpToDate { .. },
                ..
            }
        )
    }

    pub fn card_commit_line(&self, _spec: &ToolSpec) -> (String, bool) {
        if self.building {
            let target = match &self.status {
                ToolStatus::UpdateAvailable { remote_sha, .. }
                | ToolStatus::External {
                    version: ExternalVersionState::UpdateAvailable { remote_sha, .. },
                    ..
                } => {
                    format!("Hedef  ·  {}", short_sha(remote_sha))
                }
                _ => "İşlem sürüyor…".to_owned(),
            };
            return (target, true);
        }
        if let Some(missing) = &self.missing_prereq {
            return (format!("Gereksinim: {missing}"), true);
        }
        match &self.status {
            ToolStatus::UpToDate { commit_sha } => {
                (format!("Mevcut  ·  {}", short_sha(commit_sha)), false)
            }
            ToolStatus::UpdateAvailable { remote_sha, .. } => {
                (format!("Yeni  ·  {}", short_sha(remote_sha)), true)
            }
            ToolStatus::External {
                path,
                source,
                version,
            } => match version {
                ExternalVersionState::UpToDate { local_sha } => (
                    format!(
                        "{}  ·  {}",
                        external_source_label(*source),
                        short_sha(local_sha)
                    ),
                    false,
                ),
                ExternalVersionState::UpdateAvailable { remote_sha, .. } => {
                    (format!("Yeni  ·  {}", short_sha(remote_sha)), true)
                }
                ExternalVersionState::Unknown | ExternalVersionState::CheckFailed { .. } => (
                    format!(
                        "{}  ·  {}",
                        external_source_label(*source),
                        short_display_path(path)
                    ),
                    false,
                ),
            },
            ToolStatus::CheckFailed {
                installed_sha: Some(sha),
                ..
            } => (format!("Mevcut  ·  {}", short_sha(sha)), false),
            ToolStatus::NotInstalled | ToolStatus::CheckFailed { .. } => {
                ("Yüklü değil".to_owned(), false)
            }
        }
    }

    pub fn menu_detail_lines(&self, spec: &ToolSpec) -> Vec<String> {
        let mut lines = Vec::with_capacity(3);
        let status_line = if self.building {
            let stage = self.stage_line.as_deref().unwrap_or("İşlem sürüyor…");
            format!("Durum: {stage}")
        } else if let Some(missing) = &self.missing_prereq {
            format!("Önkoşul eksik: {missing}")
        } else {
            match &self.status {
                ToolStatus::UpToDate { commit_sha } => {
                    format!("Yüklü  ·  {}", short_sha(commit_sha))
                }
                ToolStatus::UpdateAvailable {
                    installed_sha,
                    remote_sha,
                } => format!(
                    "Güncelleme var  ·  {} → {}",
                    short_sha(installed_sha),
                    short_sha(remote_sha)
                ),
                ToolStatus::External {
                    source, version, ..
                } => match version {
                    ExternalVersionState::UpToDate { local_sha } => format!(
                        "Yüklü  ·  {}  ·  {}",
                        external_source_label(*source),
                        short_sha(local_sha)
                    ),
                    ExternalVersionState::UpdateAvailable {
                        local_sha,
                        remote_sha,
                    } => format!(
                        "Güncelleme var  ·  {} → {}",
                        short_sha(local_sha),
                        short_sha(remote_sha)
                    ),
                    ExternalVersionState::CheckFailed { .. } => format!(
                        "Yüklü  ·  {} (kontrol başarısız)",
                        external_source_label(*source)
                    ),
                    ExternalVersionState::Unknown => {
                        format!("Yüklü  ·  {}", external_source_label(*source))
                    }
                },
                ToolStatus::CheckFailed {
                    installed_sha: Some(sha),
                    ..
                } => format!("Yüklü  ·  {} (kontrol başarısız)", short_sha(sha)),
                ToolStatus::CheckFailed { .. } => "Kontrol başarısız".to_owned(),
                ToolStatus::NotInstalled => "Yüklü değil".to_owned(),
            }
        };
        lines.push(status_line);

        if let ToolStatus::External { path, .. } = &self.status {
            lines.push(short_display_path(path));
        }

        lines.push(format!("{} ({})", spec.repo(), spec.branch()));
        lines
    }
}

fn error_badge_detail(title: &str, message: &str) -> BadgeDetail {
    BadgeDetail::new(
        title,
        vec![BadgeDetailRow::mono(
            "Hata",
            message,
            BadgeDetailTone::Error,
        )],
        Some("Ayrıntı için “Logu Gör” veya “Yeniden Dene”.".to_owned()),
    )
}

fn missing_prereq_badge_detail(missing: &str) -> BadgeDetail {
    BadgeDetail::new(
        "Önkoşul eksik",
        vec![
            BadgeDetailRow::mono("Eksik", missing, BadgeDetailTone::Error),
            BadgeDetailRow::plain("Neden", "PATH içinde bulunamadı", BadgeDetailTone::Muted),
        ],
        Some(format!(
            "{missing} kurduktan sonra “Yeniden Tara” düğmesini kullan."
        )),
    )
}

fn up_to_date_badge_detail(commit_sha: &str, kind: ToolKind) -> BadgeDetail {
    let hint = match kind {
        ToolKind::KnowledgeRepo => {
            "Araç zaten güncel. Bağlantıyı yenilemek için “Eşitle” düğmesini kullanabilirsin."
        }
        ToolKind::CargoBin | ToolKind::ScriptTool | ToolKind::CustomCommand => {
            "Araç zaten güncel. Zorla yeniden derlemek gerekirse “Yeniden Kur” düğmesini kullan."
        }
    };
    BadgeDetail::new(
        "Yüklü ve güncel",
        vec![
            BadgeDetailRow::plain("Kaynak", "dev-launcher", BadgeDetailTone::Neutral),
            BadgeDetailRow::mono("Sürüm", short_sha(commit_sha), BadgeDetailTone::Success),
            BadgeDetailRow::plain("Kontrol", "Uzak dal ile eşleşiyor", BadgeDetailTone::Muted),
        ],
        Some(hint.to_owned()),
    )
}

fn update_available_badge_detail(
    installed_sha: &str,
    remote_sha: &str,
    branch: &str,
) -> BadgeDetail {
    BadgeDetail::new(
        "Güncelleme var",
        vec![
            BadgeDetailRow::mono("Mevcut", short_sha(installed_sha), BadgeDetailTone::Neutral),
            BadgeDetailRow::mono("Yeni", short_sha(remote_sha), BadgeDetailTone::Warning),
            BadgeDetailRow::plain(
                "Kaynak",
                format!("dev-launcher · {branch}"),
                BadgeDetailTone::Muted,
            ),
        ],
        Some("Güncellemek için karttaki “Güncelle” düğmesini kullan.".to_owned()),
    )
}

fn check_failed_badge_detail(installed_sha: Option<&str>, reason: &str) -> BadgeDetail {
    let mut rows = Vec::with_capacity(2);
    if let Some(sha) = installed_sha {
        rows.push(BadgeDetailRow::mono(
            "Mevcut",
            short_sha(sha),
            BadgeDetailTone::Neutral,
        ));
    }
    rows.push(BadgeDetailRow::mono("Hata", reason, BadgeDetailTone::Error));
    BadgeDetail::new(
        "Sürüm kontrolü başarısız",
        rows,
        Some("Ayrıntı için “Logu Gör” veya “Yeniden Dene”.".to_owned()),
    )
}

fn not_installed_badge_detail(spec: &ToolSpec) -> BadgeDetail {
    BadgeDetail::new(
        "Bu bilgisayarda yüklü değil",
        vec![
            BadgeDetailRow::mono("Repo", spec.repo(), BadgeDetailTone::Neutral),
            BadgeDetailRow::mono("Tür", tool_kind_label(spec.kind()), BadgeDetailTone::Muted),
        ],
        Some("İndirip bağlamak için “Kur” düğmesini kullan.".to_owned()),
    )
}

fn external_badge_detail(
    path: &Path,
    source: ExternalSource,
    version: &ExternalVersionState,
) -> BadgeDetail {
    let source_label = external_source_label(source);
    let display_path = short_display_path(path);
    match version {
        ExternalVersionState::UpToDate { local_sha } => {
            external_up_to_date_detail(source_label, local_sha, display_path)
        }
        ExternalVersionState::UpdateAvailable {
            local_sha,
            remote_sha,
        } => external_update_available_detail(source_label, local_sha, remote_sha),
        ExternalVersionState::CheckFailed { local_sha, reason } => {
            external_check_failed_detail(source_label, local_sha.as_deref(), reason)
        }
        ExternalVersionState::Unknown => external_unknown_detail(source_label, display_path),
    }
}

fn external_up_to_date_detail(
    source_label: &str,
    local_sha: &str,
    display_path: String,
) -> BadgeDetail {
    let hint = "Harici git deposunda güncel. İstersen ··· menüsünden yönetime alabilirsin.";
    BadgeDetail::new(
        "Yüklü ve güncel",
        vec![
            BadgeDetailRow::plain("Kaynak", source_label, BadgeDetailTone::Neutral),
            BadgeDetailRow::mono("Sürüm", short_sha(local_sha), BadgeDetailTone::Success),
            BadgeDetailRow::mono("Konum", display_path, BadgeDetailTone::Muted),
        ],
        Some(hint.to_owned()),
    )
}

fn external_update_available_detail(
    source_label: &str,
    local_sha: &str,
    remote_sha: &str,
) -> BadgeDetail {
    let hint = "Yerinde güncellemek için karttaki “Güncelle” düğmesini kullan.";
    BadgeDetail::new(
        "Güncelleme var",
        vec![
            BadgeDetailRow::mono("Mevcut", short_sha(local_sha), BadgeDetailTone::Neutral),
            BadgeDetailRow::mono("Yeni", short_sha(remote_sha), BadgeDetailTone::Warning),
            BadgeDetailRow::plain("Kaynak", source_label, BadgeDetailTone::Muted),
        ],
        Some(hint.to_owned()),
    )
}

fn external_unknown_detail(source_label: &str, display_path: String) -> BadgeDetail {
    let note = "Uzak sürümle karşılaştırılamadı";
    let hint = "Yönetmek için “Yönetime Al” düğmesini kullan.";
    BadgeDetail::new(
        "Yüklü · Sürüm doğrulanamadı",
        vec![
            BadgeDetailRow::plain("Kaynak", source_label, BadgeDetailTone::Neutral),
            BadgeDetailRow::mono("Konum", display_path, BadgeDetailTone::Info),
            BadgeDetailRow::plain("Not", note, BadgeDetailTone::Muted),
        ],
        Some(hint.to_owned()),
    )
}

fn external_check_failed_detail(
    source_label: &str,
    local_sha: Option<&str>,
    reason: &str,
) -> BadgeDetail {
    let mut rows = Vec::with_capacity(3);
    if let Some(sha) = local_sha {
        rows.push(BadgeDetailRow::mono(
            "Mevcut",
            short_sha(sha),
            BadgeDetailTone::Neutral,
        ));
    }
    rows.push(BadgeDetailRow::plain(
        "Kaynak",
        source_label,
        BadgeDetailTone::Muted,
    ));
    rows.push(BadgeDetailRow::mono("Hata", reason, BadgeDetailTone::Error));
    BadgeDetail::new(
        "Sürüm kontrolü başarısız",
        rows,
        Some("Ayrıntı için “Logu Gör” veya “Yeniden Dene”.".to_owned()),
    )
}

pub fn external_source_label(source: ExternalSource) -> &'static str {
    match source {
        ExternalSource::ManualPath => "Elle yol",
        ExternalSource::KnowledgeLink => "Bağlantı",
        ExternalSource::SystemBinary => "Sistem",
        ExternalSource::DiscoveryDir => "Klasör",
    }
}

pub fn short_display_path(path: &Path) -> String {
    const MAX_DISPLAY_CHARS: usize = 28;
    const MAX_SINGLE_SEGMENT_CHARS: usize = 24;

    let parts: Vec<String> = path
        .components()
        .filter_map(|component| match component {
            Component::Normal(segment) => Some(segment.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();

    if parts.is_empty() {
        let rendered = path.display().to_string();
        return if rendered.is_empty() {
            "–".to_owned()
        } else {
            rendered
        };
    }

    let candidate = if parts.len() > 2 {
        format!("…/{}/{}", parts[parts.len() - 2], parts[parts.len() - 1])
    } else if path.is_absolute() {
        format!("/{}", parts.join("/"))
    } else {
        parts.join("/")
    };

    if candidate.chars().count() <= MAX_DISPLAY_CHARS {
        return candidate;
    }

    let last = &parts[parts.len() - 1];
    let has_parent = parts.len() > 1 || path.is_absolute();
    let short_last = if last.chars().count() > MAX_SINGLE_SEGMENT_CHARS {
        let tail: String = last
            .chars()
            .rev()
            .take(MAX_SINGLE_SEGMENT_CHARS - 2)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        format!("…{tail}")
    } else {
        last.clone()
    };

    if has_parent && !short_last.starts_with('…') {
        format!("…/{short_last}")
    } else {
        short_last
    }
}

pub use launcher_catalog::short_sha;

pub fn tool_kind_label(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::CargoBin => "CARGO_BIN",
        ToolKind::KnowledgeRepo => "KNOWLEDGE_REPO",
        ToolKind::ScriptTool => "SCRIPT_TOOL",
        ToolKind::CustomCommand => "CUSTOM_CMD",
    }
}

pub fn display_description(spec: &ToolSpec) -> &str {
    let trimmed = spec.description().trim();
    if trimmed.is_empty() {
        "Yerel geliştirme aracı"
    } else {
        trimmed
    }
}

pub fn matches_search(spec: &ToolSpec, query: &str) -> bool {
    let trimmed = query.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return true;
    }
    spec.id().to_ascii_lowercase().contains(&trimmed)
        || spec.name().to_ascii_lowercase().contains(&trimmed)
        || spec.repo().to_ascii_lowercase().contains(&trimmed)
        || spec.description().to_ascii_lowercase().contains(&trimmed)
        || tool_kind_label(spec.kind())
            .to_ascii_lowercase()
            .contains(&trimmed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Git,
    Cargo,
    Success,
    Warn,
    Error,
}

impl LogLevel {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Info => "[bilgi]",
            Self::Git => "[git]",
            Self::Cargo => "[cargo]",
            Self::Success => "[tamam]",
            Self::Warn => "[ipucu]",
            Self::Error => "[hata]",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub timestamp: String,
    pub tool_id: String,
    pub level: LogLevel,
    pub message: String,
}

pub fn classify_log_line(line: &str) -> LogLevel {
    let lower = line.to_ascii_lowercase();
    if lower.contains("error") || lower.contains("failed") || lower.contains("hata") {
        LogLevel::Error
    } else if lower.contains("finished") || lower.contains("installed") || lower.contains("ok") {
        LogLevel::Success
    } else if lower.contains("cargo ") || lower.contains("compiling") || lower.contains("cleaning")
    {
        LogLevel::Cargo
    } else if lower.contains("git ") || lower.contains("cloning") || lower.contains("updating") {
        LogLevel::Git
    } else {
        LogLevel::Info
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilterCounts {
    pub all: usize,
    pub installed: usize,
    pub missing: usize,
    pub updates: usize,
    pub building: usize,
    pub errors: usize,
}

pub fn compute_counts(
    tools: &[ToolSpec],
    runtimes: &BTreeMap<String, ToolRuntime>,
) -> FilterCounts {
    let mut counts = FilterCounts {
        all: tools.len(),
        installed: 0,
        missing: 0,
        updates: 0,
        building: 0,
        errors: 0,
    };

    for spec in tools {
        if let Some(runtime) = runtimes.get(spec.id()) {
            if runtime.is_installed() {
                counts.installed += 1;
            } else {
                counts.missing += 1;
            }
            if runtime.has_update() {
                counts.updates += 1;
            }
            if runtime.building {
                counts.building += 1;
            }
            if matches!(runtime.badge(), ToolBadgeKind::Error) {
                counts.errors += 1;
            }
        } else {
            counts.missing += 1;
        }
    }

    counts
}

pub fn initial_runtimes(
    tools: &[ToolSpec],
    installed: &InstalledState,
    external: &BTreeMap<String, ExternalInstallation>,
) -> BTreeMap<String, ToolRuntime> {
    let mut map = BTreeMap::new();
    for spec in tools {
        let status = match installed.get(spec.id()) {
            Some(record) => ToolStatus::UpToDate {
                commit_sha: record.commit_sha().to_owned(),
            },
            None => external.get(spec.id()).map_or(
                ToolStatus::NotInstalled,
                ExternalInstallation::to_tool_status,
            ),
        };
        map.insert(
            spec.id().to_owned(),
            ToolRuntime {
                status,
                ..ToolRuntime::default()
            },
        );
    }
    map
}

#[cfg(test)]
mod tests {
    use super::{
        BadgeDetail, SELF_UPDATE_TOOL_ID, SelfUpdateUiState, SettingsSection, ToolBadgeKind,
        ToolFilter, ToolRuntime, compute_counts, effective_settings_section, format_build_version,
        format_update_source, initial_runtimes, is_log_tool_active, matches_search,
        matching_settings_sections, short_display_path, short_sha,
    };
    use crate::theme::ThemePalette;
    use crate::widgets::ButtonKind;
    use launcher_catalog::{
        Catalog, ExternalInstallation, ExternalSource, ExternalVersionState, InstalledRecord,
        InstalledState, ToolKind, ToolStatus,
    };
    use launcher_platform::check_prerequisites;
    use launcher_self_update::{ReleaseFallbackReason, UpToDateChannel, UpdateChannel};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    const SHA_OLD: &str = "8c12e04aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SHA_NEW: &str = "d91b7a2bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn formats_short_sha_and_commit_transition() {
        assert_eq!(short_sha(SHA_OLD), "8c12e04");
        let rt = ToolRuntime {
            status: ToolStatus::UpdateAvailable {
                installed_sha: SHA_OLD.to_owned(),
                remote_sha: SHA_NEW.to_owned(),
            },
            ..ToolRuntime::default()
        };
        assert_eq!(rt.commit_summary(), "8c12e04 → d91b7a2");
        assert_eq!(rt.badge(), ToolBadgeKind::UpdateAvailable);
        assert_eq!(rt.primary_action_label(ToolKind::CargoBin), "Güncelle");
        assert!(rt.matches_filter(ToolFilter::Installed));
        assert!(rt.matches_filter(ToolFilter::Updates));
        assert!(!rt.matches_filter(ToolFilter::Missing));
    }

    #[test]
    fn computes_filter_counts_across_catalog() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let mut runtimes = BTreeMap::new();
        runtimes.insert(
            "kb".to_owned(),
            ToolRuntime {
                status: ToolStatus::UpToDate {
                    commit_sha: SHA_OLD.to_owned(),
                },
                ..ToolRuntime::default()
            },
        );
        runtimes.insert(
            "notion-page".to_owned(),
            ToolRuntime {
                status: ToolStatus::UpdateAvailable {
                    installed_sha: SHA_OLD.to_owned(),
                    remote_sha: SHA_NEW.to_owned(),
                },
                ..ToolRuntime::default()
            },
        );
        runtimes.insert(
            "clean-skillcraft".to_owned(),
            ToolRuntime {
                status: ToolStatus::UpdateAvailable {
                    installed_sha: SHA_OLD.to_owned(),
                    remote_sha: SHA_NEW.to_owned(),
                },
                building: true,
                ..ToolRuntime::default()
            },
        );

        let counts = compute_counts(catalog.tools(), &runtimes);
        assert_eq!(counts.all, 8);
        assert_eq!(counts.installed, 3);
        assert_eq!(counts.missing, 5);
        assert_eq!(counts.updates, 2);
        assert_eq!(counts.building, 1);
        assert_eq!(counts.errors, 0);
    }

    #[test]
    fn matches_search_and_monograms_for_catalog_tools() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let kb = catalog.find("kb").expect("kb exists");
        let dsh = catalog.find("dsh-bridge").expect("dsh-bridge exists");
        assert_eq!(kb.effective_monogram(), "KB");
        assert_eq!(dsh.effective_monogram(), "DB");
        assert!(matches_search(kb, ""));
        assert!(matches_search(kb, "bilgi"));
        assert!(matches_search(kb, "KNOWLEDGE"));
        assert!(matches_search(kb, "cargo_bin"));
        assert!(!matches_search(kb, "notion"));
    }

    #[test]
    fn self_update_state_labels_and_header_pill_are_consistent() {
        let palette = ThemePalette::resolve(launcher_catalog::ThemePreference::Dark, "blue", true);
        let ch = UpdateChannel::SourceBuild {
            remote_sha: SHA_NEW.to_owned(),
            fallback_reason: ReleaseFallbackReason::NotFoundOrPrivate,
        };
        assert_eq!(SelfUpdateUiState::Idle.header_pill_label(), None);
        assert_eq!(SelfUpdateUiState::Checking.header_pill_label(), None);
        assert_eq!(
            SelfUpdateUiState::UpToDate(UpToDateChannel::Release).header_pill_label(),
            None
        );
        let avail = SelfUpdateUiState::Available(ch.clone());
        assert_eq!(avail.header_pill_label(), Some("Güncelleme var"));
        assert_eq!(avail.badge_color(&palette), palette.status_warning);
        assert!(avail.can_check());
        let upd = SelfUpdateUiState::Updating(ch.clone());
        assert!(upd.is_busy() && !upd.can_check());
        assert_eq!(format_update_source(&ch), "Kaynaktan Derleme");
        assert_eq!(
            format_build_version("0.1.0", Some(SHA_OLD)),
            "dev-launcher v0.1.0 (8c12e04)"
        );
        assert_eq!(format_build_version("0.1.0", None), "dev-launcher v0.1.0");
        assert_eq!(
            super::format_candidate_summary_with_current(&ch, Some(SHA_OLD)),
            "Yeni commit hazır: 8c12e04 → d91b7a2"
        );
        assert_eq!(
            super::format_candidate_summary_with_current(&ch, None),
            "Yeni commit (d91b7a2) hazır"
        );
    }

    #[test]
    fn log_drawer_reports_active_stream_for_self_update_only_while_updating() {
        let channel = UpdateChannel::SourceBuild {
            remote_sha: SHA_NEW.to_owned(),
            fallback_reason: ReleaseFallbackReason::NotFoundOrPrivate,
        };
        let runtimes = BTreeMap::new();
        assert!(!is_log_tool_active(
            Some(SELF_UPDATE_TOOL_ID),
            &runtimes,
            (
                &SelfUpdateUiState::Checking,
                &super::CliSelfUpdateUiState::Idle
            ),
        ));
        assert!(is_log_tool_active(
            Some(SELF_UPDATE_TOOL_ID),
            &runtimes,
            (
                &SelfUpdateUiState::Updating(channel.clone()),
                &super::CliSelfUpdateUiState::Idle,
            ),
        ));
        assert!(!is_log_tool_active(
            Some(super::CLI_SELF_UPDATE_TOOL_ID),
            &runtimes,
            (
                &SelfUpdateUiState::Idle,
                &super::CliSelfUpdateUiState::Checking
            ),
        ));
        assert!(is_log_tool_active(
            Some(super::CLI_SELF_UPDATE_TOOL_ID),
            &runtimes,
            (
                &SelfUpdateUiState::Idle,
                &super::CliSelfUpdateUiState::Installing(channel.clone()),
            ),
        ));
        assert!(is_log_tool_active(
            Some(super::CLI_SELF_UPDATE_TOOL_ID),
            &runtimes,
            (
                &SelfUpdateUiState::Idle,
                &super::CliSelfUpdateUiState::Updating(channel),
            ),
        ));
    }

    #[test]
    fn cli_self_update_state_and_version_formatting_are_consistent() {
        let palette = ThemePalette::resolve(launcher_catalog::ThemePreference::Dark, "blue", true);
        let ch = UpdateChannel::SourceBuild {
            remote_sha: SHA_NEW.to_owned(),
            fallback_reason: ReleaseFallbackReason::NotFoundOrPrivate,
        };
        assert_eq!(
            super::format_cli_build_version(None),
            "Sistemde kurulu değil"
        );
        let build =
            launcher_self_update::BuildInfo::from_compile_env("0.1.0", Some(SHA_OLD), false)
                .expect("valid build info");
        assert_eq!(
            super::format_cli_build_version(Some(&build)),
            "dev-launcher-cli v0.1.0 (8c12e04)"
        );
        let build_no_sha = launcher_self_update::BuildInfo::from_compile_env("0.1.0", None, false)
            .expect("valid build info");
        assert_eq!(
            super::format_cli_build_version(Some(&build_no_sha)),
            "dev-launcher-cli v0.1.0"
        );

        let missing = super::CliSelfUpdateUiState::NotInstalled(ch.clone());
        assert_eq!(missing.badge_label(), "KURULU DEĞİL");
        assert_eq!(missing.primary_button_label(), "CLI'ı Kur");
        assert_eq!(missing.badge_color(&palette), palette.status_warning);
        assert!(missing.action_channel().is_some());
        assert!(!missing.has_update_available());

        let avail = super::CliSelfUpdateUiState::Available(ch.clone());
        assert_eq!(avail.badge_label(), "GÜNCELLEME VAR");
        assert_eq!(avail.primary_button_label(), "CLI'ı Güncelle");
        assert!(avail.has_update_available());

        let installing = super::CliSelfUpdateUiState::Installing(ch.clone());
        assert!(installing.is_busy() && installing.is_applying() && !installing.can_check());
        assert_eq!(installing.primary_button_label(), "Kuruluyor…");

        let updating = super::CliSelfUpdateUiState::Updating(ch);
        assert!(updating.is_busy() && updating.is_applying() && !updating.can_check());
        assert_eq!(updating.primary_button_label(), "Güncelleniyor…");

        let tools = vec![];
        let prereqs = vec![];
        assert_eq!(
            matching_settings_sections("cli", &tools, &prereqs),
            vec![SettingsSection::About]
        );
    }

    fn external_runtime(path: &str, version: ExternalVersionState) -> ToolRuntime {
        ToolRuntime {
            status: ToolStatus::External {
                path: PathBuf::from(path),
                source: ExternalSource::DiscoveryDir,
                version,
            },
            ..ToolRuntime::default()
        }
    }

    fn dark_palette() -> ThemePalette {
        ThemePalette::resolve(launcher_catalog::ThemePreference::Dark, "blue", true)
    }

    fn hint_of(detail: &BadgeDetail) -> &str {
        detail.hint.as_deref().unwrap_or("")
    }

    #[test]
    fn external_unknown_tool_badge_filters_and_action_match_contract() {
        let rt = external_runtime(
            "/Users/dev/projects/dev-workflow/kb",
            ExternalVersionState::Unknown,
        );
        let p = dark_palette();
        assert_eq!(rt.badge(), ToolBadgeKind::External);
        assert_eq!(
            (rt.badge().label(), rt.badge_color(&p)),
            ("YÜKLÜ", p.status_info)
        );
        assert_eq!(rt.action_button_kind(), ButtonKind::Inset);
        assert!(rt.is_installed() && !rt.has_update() && !rt.is_external_git_updatable());
        assert!(rt.matches_filter(ToolFilter::Installed));
        assert!(!rt.matches_filter(ToolFilter::Missing));
        assert!(!rt.matches_filter(ToolFilter::Updates));
        assert_eq!(rt.primary_action_label(ToolKind::CargoBin), "Yönetime Al");
        assert_eq!(rt.commit_summary(), "Yüklü");
    }

    #[test]
    fn external_unknown_tool_badge_detail_matches_contract() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let kb = catalog.find("kb").expect("kb exists");
        let rt = external_runtime(
            "/Users/dev/projects/dev-workflow/kb",
            ExternalVersionState::Unknown,
        );
        let detail = rt.badge_detail(kb);
        assert_eq!(detail.title, "Yüklü · Sürüm doğrulanamadı");
        assert_eq!(detail.rows[0].label, "Kaynak");
        assert_eq!(detail.rows[0].value, "Klasör");
        assert_eq!(detail.rows[1].label, "Konum");
        assert_eq!(detail.rows[1].value, "…/dev-workflow/kb");
        assert!(hint_of(&detail).contains("Yönetime Al"));
    }

    #[test]
    fn external_up_to_date_git_tool_badge_and_action_match_contract() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let kb = catalog.find("kb").expect("kb exists");
        let version = ExternalVersionState::UpToDate {
            local_sha: SHA_OLD.to_owned(),
        };
        let rt = external_runtime("/Users/dev/dsh-bridge", version);
        let p = dark_palette();
        assert_eq!(
            (rt.badge().label(), rt.badge_color(&p)),
            ("YÜKLÜ", p.status_success)
        );
        assert_eq!(rt.action_button_kind(), ButtonKind::Inset);
        assert!(!rt.has_update() && rt.is_external_git_updatable());
        assert_eq!(rt.primary_action_label(ToolKind::KnowledgeRepo), "Eşitle");
        assert_eq!(rt.primary_action_label(ToolKind::CargoBin), "Yeniden Kur");
        assert_eq!(rt.commit_summary(), "8c12e04");
        let detail = rt.badge_detail(kb);
        assert_eq!(detail.title, "Yüklü ve güncel");
        let hint = hint_of(&detail);
        assert!(hint.contains("···") && !hint.contains("“Yönetime Al”"));
    }

    #[test]
    fn external_outdated_git_tool_badge_and_action_match_contract() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let version = ExternalVersionState::UpdateAvailable {
            local_sha: SHA_OLD.to_owned(),
            remote_sha: SHA_NEW.to_owned(),
        };
        let rt = external_runtime("/Users/dev/dsh-bridge", version);
        let p = dark_palette();
        assert_eq!(
            (rt.badge().label(), rt.badge_color(&p)),
            ("YÜKLÜ", p.status_warning)
        );
        assert_eq!(rt.action_button_kind(), ButtonKind::Solid);
        assert!(rt.has_update() && rt.has_external_update() && rt.is_external_git_updatable());
        assert!(rt.matches_filter(ToolFilter::Updates));
        assert_eq!(rt.primary_action_label(ToolKind::ScriptTool), "Güncelle");
        assert_eq!(rt.commit_summary(), "8c12e04 → d91b7a2");
        let runtimes = BTreeMap::from([("dsh-bridge".to_owned(), rt)]);
        assert_eq!(compute_counts(catalog.tools(), &runtimes).updates, 1);
    }

    #[test]
    fn external_outdated_git_tool_badge_detail_matches_contract() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let kb = catalog.find("kb").expect("kb exists");
        let version = ExternalVersionState::UpdateAvailable {
            local_sha: SHA_OLD.to_owned(),
            remote_sha: SHA_NEW.to_owned(),
        };
        let rt = external_runtime("/Users/dev/dsh-bridge", version);
        let detail = rt.badge_detail(kb);
        assert_eq!(detail.title, "Güncelleme var");
        assert_eq!(detail.rows[0].value, "8c12e04");
        assert_eq!(detail.rows[1].value, "d91b7a2");
        let hint = hint_of(&detail);
        assert!(hint.contains("“Güncelle”") && !hint.contains("Yönetime Al"));
    }

    #[test]
    fn badge_detail_covers_building_missing_prereq_and_error_states() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let spec = catalog.find("dsh-bridge").expect("dsh-bridge exists");

        let building = ToolRuntime {
            status: ToolStatus::UpdateAvailable {
                installed_sha: SHA_OLD.to_owned(),
                remote_sha: SHA_NEW.to_owned(),
            },
            building: true,
            stage_line: Some("cargo install --locked".to_owned()),
            ..ToolRuntime::default()
        };
        let b = building.badge_detail(spec);
        assert_eq!(b.title, "İşlem sürüyor");
        assert_eq!(b.rows[0].value, "cargo install --locked");
        assert_eq!(b.rows[1].value, "d91b7a2");

        let prereq = ToolRuntime {
            missing_prereq: Some("dsh".to_owned()),
            ..ToolRuntime::default()
        };
        let p = prereq.badge_detail(spec);
        assert_eq!(p.title, "Önkoşul eksik");
        assert_eq!(p.rows[0].value, "dsh");

        let check_failed = ToolRuntime {
            status: ToolStatus::CheckFailed {
                installed_sha: Some(SHA_OLD.to_owned()),
                reason: "git pull --ff-only kod 128".to_owned(),
            },
            ..ToolRuntime::default()
        };
        let f = check_failed.badge_detail(spec);
        assert_eq!(f.title, "Sürüm kontrolü başarısız");
        assert_eq!(f.rows[0].value, "8c12e04");
        assert_eq!(f.rows[1].value, "git pull --ff-only kod 128");
    }

    #[test]
    fn menu_detail_lines_describe_status_source_and_repo() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let kb = catalog.find("kb").expect("kb exists");

        let external = ToolRuntime {
            status: ToolStatus::External {
                path: PathBuf::from("/Users/dev/.cargo/bin/kb"),
                source: ExternalSource::SystemBinary,
                version: ExternalVersionState::Unknown,
            },
            ..ToolRuntime::default()
        };
        assert_eq!(
            external.menu_detail_lines(kb),
            vec![
                "Yüklü  ·  Sistem".to_owned(),
                "…/bin/kb".to_owned(),
                format!("{} ({})", kb.repo(), kb.branch()),
            ]
        );

        let missing = ToolRuntime::default();
        assert_eq!(missing.badge().label(), "YÜKLÜ DEĞİL");
        assert_eq!(
            missing.card_commit_line(kb),
            ("Yüklü değil".to_owned(), false)
        );
        assert_eq!(
            missing.menu_detail_lines(kb),
            vec![
                "Yüklü değil".to_owned(),
                format!("{} ({})", kb.repo(), kb.branch()),
            ]
        );
    }

    #[test]
    fn card_commit_line_formats_each_external_source_and_shortens_paths() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let spec = catalog.find("kb").expect("kb exists");
        let cases = [
            (
                ExternalSource::ManualPath,
                "/Users/dev/custom/my-tools/kb",
                "Elle yol  ·  …/my-tools/kb",
            ),
            (
                ExternalSource::KnowledgeLink,
                "/Users/dev/.local/share/knowledge-bank/principles",
                "Bağlantı  ·  …/knowledge-bank/principles",
            ),
            (
                ExternalSource::SystemBinary,
                "/opt/homebrew/bin/kb",
                "Sistem  ·  …/bin/kb",
            ),
            (
                ExternalSource::DiscoveryDir,
                "/Users/dev/projects/dev-workflow/kb",
                "Klasör  ·  …/dev-workflow/kb",
            ),
        ];

        for (source, path, expected) in cases {
            let rt = ToolRuntime {
                status: ToolStatus::External {
                    path: PathBuf::from(path),
                    source,
                    version: ExternalVersionState::Unknown,
                },
                ..ToolRuntime::default()
            };
            assert_eq!(rt.card_commit_line(spec), (expected.to_owned(), false));
        }

        let long_path = Path::new("/Users/dev/tools/super-extraordinarily-long-binary-name");
        let shortened = short_display_path(long_path);
        assert!(shortened.starts_with('…'));
        assert!(shortened.chars().count() <= 28);
        assert_eq!(short_display_path(Path::new("kb")), "kb");
        assert_eq!(short_display_path(Path::new("/kb")), "/kb");
    }

    #[test]
    fn initial_runtimes_marks_unmanaged_external_tools_and_keeps_managed_tools() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let mut installed = InstalledState::default();
        installed.record("kb", InstalledRecord::new(SHA_OLD, 1_700_000_000, None));
        let mut external = BTreeMap::new();
        external.insert(
            "kb".to_owned(),
            ExternalInstallation {
                path: PathBuf::from("/tmp/kb-external"),
                source: ExternalSource::ManualPath,
            },
        );
        external.insert(
            "notion-page".to_owned(),
            ExternalInstallation {
                path: PathBuf::from("/tmp/notion-page"),
                source: ExternalSource::DiscoveryDir,
            },
        );

        let runtimes = initial_runtimes(catalog.tools(), &installed, &external);

        assert_eq!(
            runtimes.get("kb").expect("kb runtime").status,
            ToolStatus::UpToDate {
                commit_sha: SHA_OLD.to_owned(),
            }
        );
        assert_eq!(
            runtimes
                .get("notion-page")
                .expect("notion-page runtime")
                .status,
            ToolStatus::External {
                path: PathBuf::from("/tmp/notion-page"),
                source: ExternalSource::DiscoveryDir,
                version: ExternalVersionState::Unknown,
            }
        );
        assert_eq!(
            runtimes
                .get("clean-skillcraft")
                .expect("clean-skillcraft runtime")
                .status,
            ToolStatus::NotInstalled
        );
    }

    #[test]
    fn settings_search_matches_sections_turkish_keywords_and_dynamic_items() {
        let catalog = Catalog::bundled().expect("bundled catalog");
        let tools = catalog.tools();
        let prereqs = check_prerequisites(&["git", "dev-launcher-missing-tool-xyz"]);

        assert_eq!(
            matching_settings_sections("", tools, &prereqs),
            SettingsSection::ALL.to_vec()
        );
        assert_eq!(
            matching_settings_sections("   ", tools, &prereqs),
            SettingsSection::ALL.to_vec()
        );

        let appearance = matching_settings_sections("ZÜMRÜT", tools, &prereqs);
        assert_eq!(appearance, vec![SettingsSection::Appearance]);

        let tool_match = matching_settings_sections("notion-page", tools, &prereqs);
        assert_eq!(tool_match, vec![SettingsSection::Tools]);

        let prereq_match =
            matching_settings_sections("dev-launcher-missing-tool-xyz", tools, &prereqs);
        assert_eq!(prereq_match, vec![SettingsSection::Prerequisites]);

        let clean_match = matching_settings_sections("cargo clean", tools, &prereqs);
        assert_eq!(clean_match, vec![SettingsSection::AutoUpdate]);

        assert_eq!(
            matching_settings_sections("güncelleme kanalı", tools, &prereqs),
            vec![SettingsSection::About]
        );
        assert_eq!(
            matching_settings_sections("kararlı", tools, &prereqs),
            vec![SettingsSection::About]
        );

        assert!(matching_settings_sections("olmayan-ayar-xyz", tools, &prereqs).is_empty());

        assert_eq!(
            effective_settings_section(SettingsSection::About, &[SettingsSection::Appearance]),
            Some(SettingsSection::Appearance)
        );
        assert_eq!(
            effective_settings_section(
                SettingsSection::Tools,
                &[SettingsSection::Appearance, SettingsSection::Tools]
            ),
            Some(SettingsSection::Tools)
        );
        assert_eq!(
            effective_settings_section(SettingsSection::Appearance, &[]),
            None
        );
    }

    #[test]
    fn primary_action_tooltips_and_log_messages_explain_each_state() {
        let up_to_date = ToolRuntime {
            status: ToolStatus::UpToDate {
                commit_sha: SHA_OLD.to_owned(),
            },
            ..ToolRuntime::default()
        };
        assert!(
            up_to_date
                .primary_action_tooltip(ToolKind::KnowledgeRepo)
                .contains("güncel")
        );
        assert_eq!(
            up_to_date.action_log_start_message(ToolKind::KnowledgeRepo),
            "Eşitleme başlatıldı."
        );
        assert_eq!(
            up_to_date.action_log_start_message(ToolKind::CargoBin),
            "Yeniden kurulum başlatıldı."
        );

        let ext_unknown = external_runtime("/opt/bin/kb", ExternalVersionState::Unknown);
        assert!(
            ext_unknown
                .primary_action_tooltip(ToolKind::CargoBin)
                .contains("silmez")
        );
        assert_eq!(
            ext_unknown.action_log_start_message(ToolKind::CargoBin),
            "Yönetime alma (sources/) başlatıldı."
        );

        let ext_outdated = external_runtime(
            "/Users/dev/repo",
            ExternalVersionState::UpdateAvailable {
                local_sha: SHA_OLD.to_owned(),
                remote_sha: SHA_NEW.to_owned(),
            },
        );
        assert!(
            ext_outdated
                .primary_action_tooltip(ToolKind::CargoBin)
                .contains("fast-forward")
        );
        assert_eq!(
            ext_outdated.action_log_start_message(ToolKind::CargoBin),
            "Güncelleme başlatıldı."
        );

        let ext_up_to_date = external_runtime(
            "/Users/dev/repo",
            ExternalVersionState::UpToDate {
                local_sha: SHA_OLD.to_owned(),
            },
        );
        assert!(
            ext_up_to_date
                .primary_action_tooltip(ToolKind::CargoBin)
                .contains("target/ temizlenmez")
        );
        assert_eq!(
            ext_up_to_date.action_log_start_message(ToolKind::CargoBin),
            "Yeniden kurulum başlatıldı."
        );
        assert_eq!(
            ext_up_to_date.action_log_start_message(ToolKind::KnowledgeRepo),
            "Eşitleme başlatıldı."
        );

        let missing = ToolRuntime::default();
        assert_eq!(
            missing.action_log_start_message(ToolKind::CargoBin),
            "Kurulum başlatıldı."
        );

        let catalog = Catalog::bundled().expect("bundled catalog");
        let kb = catalog.find("kb").expect("kb exists");
        let principles = catalog
            .find("coding-principles")
            .expect("coding-principles exists");
        assert!(hint_of(&up_to_date.badge_detail(kb)).contains("Yeniden Kur"));
        assert!(hint_of(&up_to_date.badge_detail(principles)).contains("Eşitle"));
    }
}

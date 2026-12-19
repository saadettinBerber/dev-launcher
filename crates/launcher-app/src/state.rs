use std::collections::BTreeMap;

use launcher_catalog::{InstalledState, ToolKind, ToolSpec, ToolStatus};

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    Appearance,
    Sources,
    AutoUpdate,
    Prerequisites,
    About,
}

impl SettingsSection {
    pub const ALL: &'static [Self] = &[
        Self::Appearance,
        Self::Sources,
        Self::AutoUpdate,
        Self::Prerequisites,
        Self::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Görünüm ve Renk",
            Self::Sources => "Kaynak Dizini",
            Self::AutoUpdate => "Otomatik Güncelleme",
            Self::Prerequisites => "Sistem Önkoşulları",
            Self::About => "Hakkında",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolBadgeKind {
    UpToDate,
    UpdateAvailable,
    Building,
    NotInstalled,
    MissingPrereq,
    Error,
}

impl ToolBadgeKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::UpToDate => "GÜNCEL",
            Self::UpdateAvailable => "GÜNCELLEME VAR",
            Self::Building => "DERLENİYOR",
            Self::NotInstalled => "KURULU DEĞİL",
            Self::MissingPrereq => "ÖNKOŞUL EKSİK",
            Self::Error => "HATA",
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
            ToolStatus::NotInstalled => ToolBadgeKind::NotInstalled,
            ToolStatus::CheckFailed { .. } => ToolBadgeKind::Error,
        }
    }

    pub fn is_installed(&self) -> bool {
        matches!(
            self.status,
            ToolStatus::UpToDate { .. }
                | ToolStatus::UpdateAvailable { .. }
                | ToolStatus::CheckFailed {
                    installed_sha: Some(_),
                    ..
                }
        )
    }

    pub fn has_update(&self) -> bool {
        matches!(self.status, ToolStatus::UpdateAvailable { .. })
    }

    pub fn primary_action_label(&self, kind: ToolKind) -> &'static str {
        match self.badge() {
            ToolBadgeKind::Building => "Logu Gör",
            ToolBadgeKind::Error => "Yeniden Dene",
            ToolBadgeKind::MissingPrereq => "Yeniden Tara",
            ToolBadgeKind::UpdateAvailable => "Güncelle",
            ToolBadgeKind::NotInstalled => "Kur",
            ToolBadgeKind::UpToDate => match kind {
                ToolKind::KnowledgeRepo => "Eşitle",
                ToolKind::CargoBin | ToolKind::ScriptTool => "Yeniden Kur",
            },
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
            ToolStatus::NotInstalled | ToolStatus::CheckFailed { .. } => "–".to_owned(),
        }
    }
}

pub fn short_sha(sha: &str) -> String {
    sha.chars().take(7).collect()
}

pub fn tool_kind_label(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::CargoBin => "CARGO_BIN",
        ToolKind::KnowledgeRepo => "KNOWLEDGE_REPO",
        ToolKind::ScriptTool => "SCRIPT_TOOL",
    }
}

pub fn tool_detail_line(spec: &ToolSpec) -> String {
    match spec.kind() {
        ToolKind::CargoBin => {
            let binary = spec.binary().unwrap_or(spec.id());
            if let Some(crate_path) = spec.crate_path() {
                format!("{crate_path} → ~/.cargo/bin/{binary}")
            } else if !spec.post_install().is_empty() {
                format!("post: {}", spec.post_install().join(" "))
            } else {
                format!("binary: {binary}")
            }
        }
        ToolKind::KnowledgeRepo => {
            if let Some(sub) = spec.link_subpath() {
                format!("bağlantı: {sub}/ → kb veri dizini")
            } else {
                "kb veri dizinine bağlanacak".to_owned()
            }
        }
        ToolKind::ScriptTool => {
            if spec.requires().is_empty() {
                "script kurulumu".to_owned()
            } else {
                format!("gereksinim: {}", spec.requires().join(", "))
            }
        }
    }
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
        let rt = runtimes.get(spec.id());
        if let Some(runtime) = rt {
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
) -> BTreeMap<String, ToolRuntime> {
    let mut map = BTreeMap::new();
    for spec in tools {
        let status = match installed.get(spec.id()) {
            Some(record) => ToolStatus::UpToDate {
                commit_sha: record.commit_sha().to_owned(),
            },
            None => ToolStatus::NotInstalled,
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
    use super::{ToolBadgeKind, ToolFilter, ToolRuntime, compute_counts, short_sha};
    use launcher_catalog::{Catalog, ToolKind, ToolStatus};
    use std::collections::BTreeMap;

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
        assert_eq!(counts.all, 7);
        assert_eq!(counts.installed, 3);
        assert_eq!(counts.missing, 4);
        assert_eq!(counts.updates, 2);
        assert_eq!(counts.building, 1);
        assert_eq!(counts.errors, 0);
    }
}

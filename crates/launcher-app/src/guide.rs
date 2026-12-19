use launcher_catalog::ToolKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideCategory {
    All,
    General,
    ToolKinds,
    Directories,
    Updates,
    Catalog,
}

impl GuideCategory {
    pub const ALL: &'static [Self] = &[
        Self::All,
        Self::General,
        Self::ToolKinds,
        Self::Directories,
        Self::Updates,
        Self::Catalog,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Tümü",
            Self::General => "Genel ve Kullanım",
            Self::ToolKinds => "Araç Türleri",
            Self::Directories => "Dizinler ve Harici",
            Self::Updates => "Güncelleme ve SHA",
            Self::Catalog => "Katalog ve Özel",
        }
    }

    pub fn matches(self, entry_category: Self) -> bool {
        self == Self::All || self == entry_category
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideChipTone {
    Neutral,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideChip {
    pub text: &'static str,
    pub tone: GuideChipTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideEntry {
    pub id: &'static str,
    pub category: GuideCategory,
    pub tag: &'static str,
    pub question: &'static str,
    pub answer: &'static str,
    pub chips: &'static [GuideChip],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideConcept {
    pub monogram: &'static str,
    pub kind: ToolKind,
    pub title: &'static str,
    pub description: &'static str,
}

pub const GUIDE_CONCEPTS: &[GuideConcept] = &[
    GuideConcept {
        monogram: "CB",
        kind: ToolKind::CargoBin,
        title: "CARGO_BIN",
        description: "Rust ikilisi derler,\ntarget/ temizlenir",
    },
    GuideConcept {
        monogram: "KR",
        kind: ToolKind::KnowledgeRepo,
        title: "KNOWLEDGE_REPO",
        description: "kb içine bilgi deposu\nsembolik bağlar",
    },
    GuideConcept {
        monogram: "ST",
        kind: ToolKind::ScriptTool,
        title: "SCRIPT_TOOL",
        description: "Betik/eklenti; requires\nönkoşulu denetler",
    },
    GuideConcept {
        monogram: "CC",
        kind: ToolKind::CustomCommand,
        title: "CUSTOM_CMD",
        description: "Serbest kurulum ve\npost_install komutu",
    },
];

pub const GUIDE_ENTRIES: &[GuideEntry] = &[
    // Dizinler ve Harici (3)
    GuideEntry {
        id: "sources-vs-external",
        category: GuideCategory::Directories,
        tag: "DİZİNLER",
        question: "Yönetilen sources/ dizini ile harici git dizini arasındaki fark nedir?",
        answer: "sources/ dizinindeki depoları uygulama tam yönetir (--force, cargo clean ve kaldırma). Elle tanıtılan veya keşifle bulunan harici git dizinlerinde ise yalnızca yıkıcı olmayan git fetch + merge --ff-only uygulanır; cargo clean çalıştırılmaz ve harici klasör asla silinmez.",
        chips: &[
            GuideChip {
                text: "~/Library/Application Support/dev-launcher/sources",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "YIKICI OLMAYAN",
                tone: GuideChipTone::Success,
            },
        ],
    },
    // Güncelleme ve SHA (3)
    GuideEntry {
        id: "version-check-sha",
        category: GuideCategory::Updates,
        tag: "GÜNCELLEME",
        question: "Sürüm kontrolü nasıl çalışır? GitHub Releases kullanılıyor mu?",
        answer: "Hayır. Yerel installed.json dosyasındaki commit SHA ile uzak depodaki son commit SHA değeri git ls-remote üzerinden karşılaştırılır. Uygulama içinde token saklanmaz; sistem git kimlik bilgileri (SSH/HTTPS) kullanılır.",
        chips: &[
            GuideChip {
                text: "GÜNCEL",
                tone: GuideChipTone::Success,
            },
            GuideChip {
                text: "GÜNCELLEME VAR",
                tone: GuideChipTone::Warning,
            },
            GuideChip {
                text: "installed.json",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "git ls-remote",
                tone: GuideChipTone::Neutral,
            },
        ],
    },
    GuideEntry {
        id: "take-over-management",
        category: GuideCategory::Directories,
        tag: "DİZİNLER",
        question: "Harici bir araçta \"Yönetime Al\" düğmesi ne yapar?",
        answer: "Salt ikili (Sistem) veya git dışı bir kurulum tespit edildiğinde bu eylem depoyu uygulamanın kendi sources/ dizinine klonlayıp derler. Mevcut harici dizin silinmez; sonraki güncellemeler yönetilen kurulum üzerinden izlenir.",
        chips: &[
            GuideChip {
                text: "Sistem",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "sources/",
                tone: GuideChipTone::Neutral,
            },
        ],
    },
    GuideEntry {
        id: "external-ff-only-stops",
        category: GuideCategory::Updates,
        tag: "GÜNCELLEME",
        question: "Harici git güncellemesi kirli çalışma ağacında veya farklı dalda neden durur?",
        answer: "Kendi kodunuzu ezmemek için dev-launcher harici depoda yalnızca hızlı ileri (fast-forward) güncelleme yapar. Kaydedilmemiş değişiklik, farklı dal veya detached HEAD varsa işlem durur ve HATA rozetiyle bildirilir.",
        chips: &[
            GuideChip {
                text: "git fetch",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "git merge --ff-only",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "HATA",
                tone: GuideChipTone::Error,
            },
        ],
    },
    // Araç Türleri (2)
    GuideEntry {
        id: "clean-target-reason",
        category: GuideCategory::ToolKinds,
        tag: "ARAÇ TÜRLERİ",
        question: "Derleme sonrası target/ klasörü neden otomatik temizlenir (clean_target)?",
        answer: "Rust derleme çıktıları yüzlerce MB disk alanı kaplar. Yönetilen sources/ dizininde kurulum biter bitmez cargo clean çalıştırılarak yalnızca kaynak kod ve kurulan ikili bırakılır. Harici geliştirme dizinlerindeki target/ klasörüne dokunulmaz.",
        chips: &[
            GuideChip {
                text: "cargo clean",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "clean_target = true",
                tone: GuideChipTone::Neutral,
            },
        ],
    },
    // Katalog ve Özel (2)
    GuideEntry {
        id: "bundled-vs-user-catalog",
        category: GuideCategory::Catalog,
        tag: "KATALOG",
        question: "Gömülü 7 araç (catalog.toml) ile user_catalog.json arasındaki fark nedir?",
        answer: "catalog.toml uygulama içindeki varsayılan 7 aracı tutar. Ayarlar → Araçlar ve Katalog üzerinden yaptığınız düzenlemeler, özel simgeler (icons/) ve eklediğiniz yeni depolar user_catalog.json dosyasına yazılır. \"Varsayılana Dön\" yalnızca gömülü aracın yerel değişikliğini sıfırlar.",
        chips: &[
            GuideChip {
                text: "catalog.toml",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "user_catalog.json",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "icons/",
                tone: GuideChipTone::Neutral,
            },
        ],
    },
    GuideEntry {
        id: "private-git-repos",
        category: GuideCategory::Catalog,
        tag: "KATALOG",
        question: "Özel (private) GitHub, GitLab veya Bitbucket depolarına nasıl erişilir?",
        answer: "Uygulama parola veya erişim anahtarı saklamaz. Arka plan komutları etkileşimsiz çalışır (GIT_TERMINAL_PROMPT=0, BatchMode=yes); sistemdeki ssh-agent veya işletim sistemi kimlik yardımcısı yapılandırılmış olmalıdır.",
        chips: &[
            GuideChip {
                text: "GIT_TERMINAL_PROMPT=0",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "BatchMode=yes",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "SSH / HTTPS",
                tone: GuideChipTone::Success,
            },
        ],
    },
    // Genel ve Kullanım (2)
    GuideEntry {
        id: "self-update-hybrid",
        category: GuideCategory::General,
        tag: "GENEL",
        question: "dev-launcher kendini nasıl günceller? (Release ve kaynaktan derleme)",
        answer: "Varsayılan Kararlı (Release) kanalında önce GitHub Releases üzerinde yeni sürüm ve SHA256SUMS.txt doğrulaması aranır; Release yoksa veya depo özel olduğu için erişilemiyorsa otomatik olarak git ls-remote ve kaynaktan derleme yoluna düşülür. Ayarlar → Hakkında → Güncelleme Kanalı üzerinden Geliştirme (main) seçildiğinde ise doğrudan main dalındaki yeni commit'ler izlenir ve kaynaktan (cargo build --release) derlenir.",
        chips: &[
            GuideChip {
                text: "GitHub Release",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "Kaynaktan Derleme",
                tone: GuideChipTone::Neutral,
            },
        ],
    },
    GuideEntry {
        id: "external-sources-labels",
        category: GuideCategory::Directories,
        tag: "DİZİNLER",
        question: "Kartlarda görünen Elle yol, Klasör, Bağlantı ve Sistem etiketleri ne anlama gelir?",
        answer: "Bu etiketler harici bir aracın nereden keşfedildiğini gösterir: Elle yol (Ayarlar'da tanımlanan yerel klasör), Klasör (tarama dizininde bulunan depo), Bağlantı (knowledge-bank sembolik bağı) ve Sistem (PATH içindeki salt ikili dosya).",
        chips: &[
            GuideChip {
                text: "Elle yol",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "Klasör",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "Bağlantı",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "Sistem",
                tone: GuideChipTone::Neutral,
            },
        ],
    },
    GuideEntry {
        id: "card-action-buttons",
        category: GuideCategory::Updates,
        tag: "EYLEMLER",
        question: "Kartlardaki Eşitle, Yeniden Kur, Güncelle ve Yönetime Al düğmeleri ne yapar?",
        answer: "Güncelle yalnızca yeni commit varsa aracı son sürüme çeker. Araç zaten güncelse bilgi depolarında Eşitle (depoyu kontrol edip kb bağlantısını yeniler), derlenen araçlarda Yeniden Kur (sıfırdan yeniden derler/kurar) görünür; her iki durumda da araç zaten hazırdır. Yönetime Al ise sistemde bulunan harici bir ikiliyi silmeden depoyu sources/ dizinine alıp yönetime geçirir.",
        chips: &[
            GuideChip {
                text: "Eşitle",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "Yeniden Kur",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "Güncelle",
                tone: GuideChipTone::Warning,
            },
            GuideChip {
                text: "Yönetime Al",
                tone: GuideChipTone::Neutral,
            },
        ],
    },
    GuideEntry {
        id: "auto-update-and-prereqs",
        category: GuideCategory::Updates,
        tag: "GÜNCELLEME",
        question: "Oto güncel anahtarı ve Önkoşullar göstergesi nasıl çalışır?",
        answer: "Uygulama açıkken belirlenen kontrol aralığında uzak commit SHA değerleri taranır; Oto güncel açık olan araçlar hazır olduğunda güncellenir. Bir aracın requires listesindeki komut PATH içinde yoksa kartta ÖNKOŞUL EKSİK uyarısı çıkar ve üst çubuktaki Önkoşullar düğmesi eksik sayısını gösterir.",
        chips: &[
            GuideChip {
                text: "ÖNKOŞUL EKSİK",
                tone: GuideChipTone::Error,
            },
            GuideChip {
                text: "settings.json",
                tone: GuideChipTone::Neutral,
            },
        ],
    },
    GuideEntry {
        id: "custom-command-adapter",
        category: GuideCategory::ToolKinds,
        tag: "ARAÇ TÜRLERİ",
        question: "CUSTOM_CMD ve SCRIPT_TOOL ne zaman tercih edilmelidir?",
        answer: "Standart bir Rust CLI aracı için CARGO_BIN, kb bilgi deposu için KNOWLEDGE_REPO yeterlidir. Ek önkoşul isteyen eklentilerde (ör. node ve dsh) SCRIPT_TOOL, kendi derleme veya betik akışı olan diğer projelerde ise serbest komut tanımlamak için CUSTOM_CMD seçilir.",
        chips: &[
            GuideChip {
                text: "install_command",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "post_install",
                tone: GuideChipTone::Neutral,
            },
        ],
    },
    GuideEntry {
        id: "no-tray-and-cli",
        category: GuideCategory::General,
        tag: "GENEL",
        question: "Neden sistem tepsisi (tray) yok? Terminalden kullanım mümkün mü?",
        answer: "Üç işletim sisteminde sade ve kararlı kalmak için uygulama yalnızca ana pencere olarak çalışır. Ajanlar veya betikler için arayüz bağımlılığı olmayan dev-launcher-cli aracı aynı kataloğu ve ayarları --json çıktısıyla yönetir.",
        chips: &[
            GuideChip {
                text: "dev-launcher-cli",
                tone: GuideChipTone::Neutral,
            },
            GuideChip {
                text: "--json",
                tone: GuideChipTone::Neutral,
            },
        ],
    },
];

pub fn default_expanded_ids() -> [&'static str; 2] {
    ["sources-vs-external", "version-check-sha"]
}

pub fn fold_turkish_lower(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            'İ' => out.push('i'),
            'I' => out.push('ı'),
            other => {
                for lower in other.to_lowercase() {
                    out.push(lower);
                }
            }
        }
    }
    out
}

pub fn matches_guide_query(entry: &GuideEntry, query: &str) -> bool {
    let needle = fold_turkish_lower(query.trim());
    if needle.is_empty() {
        return true;
    }
    if fold_turkish_lower(entry.question).contains(&needle)
        || fold_turkish_lower(entry.answer).contains(&needle)
        || fold_turkish_lower(entry.tag).contains(&needle)
        || fold_turkish_lower(entry.category.label()).contains(&needle)
    {
        return true;
    }
    entry
        .chips
        .iter()
        .any(|chip| fold_turkish_lower(chip.text).contains(&needle))
}

pub fn filtered_guide_entries(category: GuideCategory, query: &str) -> Vec<&'static GuideEntry> {
    GUIDE_ENTRIES
        .iter()
        .filter(|entry| category.matches(entry.category) && matches_guide_query(entry, query))
        .collect()
}

pub fn count_guide_category(category: GuideCategory, query: &str) -> usize {
    GUIDE_ENTRIES
        .iter()
        .filter(|entry| category.matches(entry.category) && matches_guide_query(entry, query))
        .count()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{
        GUIDE_CONCEPTS, GUIDE_ENTRIES, GuideCategory, count_guide_category, default_expanded_ids,
        filtered_guide_entries, fold_turkish_lower,
    };

    #[test]
    fn entries_have_unique_ids_and_non_empty_content() {
        let mut ids = BTreeSet::new();
        assert_eq!(GUIDE_ENTRIES.len(), 13);
        assert_eq!(GUIDE_CONCEPTS.len(), 4);

        for entry in GUIDE_ENTRIES {
            assert!(ids.insert(entry.id), "duplicate guide id: {}", entry.id);
            assert!(!entry.question.trim().is_empty());
            assert!(!entry.answer.trim().is_empty());
            assert!(!entry.tag.trim().is_empty());
            assert_ne!(entry.category, GuideCategory::All);
        }

        for id in default_expanded_ids() {
            assert!(ids.contains(id), "missing default expanded id: {id}");
        }
    }

    #[test]
    fn category_counts_sum_to_all_entries() {
        let total = count_guide_category(GuideCategory::All, "");
        let per_category_sum: usize = GuideCategory::ALL
            .iter()
            .copied()
            .filter(|cat| *cat != GuideCategory::All)
            .map(|cat| count_guide_category(cat, ""))
            .sum();
        assert_eq!(total, GUIDE_ENTRIES.len());
        assert_eq!(per_category_sum, total);
    }

    #[test]
    fn search_filters_entries_and_respects_category() {
        let all_git = filtered_guide_entries(GuideCategory::All, "git");
        assert!(all_git.len() >= 3);

        let catalog_git = filtered_guide_entries(GuideCategory::Catalog, "git");
        assert!(
            catalog_git
                .iter()
                .all(|e| e.category == GuideCategory::Catalog)
        );
        assert_eq!(catalog_git.len(), 1);
        assert_eq!(catalog_git[0].id, "private-git-repos");
    }

    #[test]
    fn turkish_case_folding_matches_dotted_and_dotless_i() {
        assert_eq!(fold_turkish_lower("DİZİNLER"), "dizinler");
        assert_eq!(fold_turkish_lower("YIKICI"), "yıkıcı");
        let results = filtered_guide_entries(GuideCategory::All, "dizinler");
        assert!(results.iter().any(|e| e.id == "sources-vs-external"));
    }

    #[test]
    fn chip_text_is_searchable() {
        let results = filtered_guide_entries(GuideCategory::All, "batchmode");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "private-git-repos");
    }
}

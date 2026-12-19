# dev-launcher geliştirme kararları

**Hedef dal** `main`

**Geliştirme dili** Rust

**19 Aralık 2026** · Planlanan tüm işler (`D1-saadettinBerber`–`D11-saadettinBerber`, `R1`–`R4`) tamamlandı. v2 masaüstü uygulaması, düzenlenebilir katalog, özel Git depoları, özel kurulum komutu, araç simgesi/görseli ve ajan/terminal CLI katmanı (`dev-launcher-cli`) uygulandı.

## Kaynaklar

| Kaynak | Erişim | Konum |
|---|---|---|
| Proje kuralları | Markdown | [AGENTS.md](../AGENTS.md) |
| Mimari tasarım | Markdown | [architecture.md](architecture.md) |
| Araştırma ve mimari tasarım | Markdown | [research.md](plans/research.md) |
| Karar ve plan biçimi | Markdown | `clean-skillcraft` (`skills/partials/decision-format.md`, `skills/cores/decision-management.md`) |
| Rust geliştirme standartları | Markdown | `rust-development` (`AGENTS.md`, `docs/clean-code.md`, `docs/proje-yapisi.md`) |
| GPUI Kit kuralları | Markdown | `gpui-kit` ve `gpui-kit-design-guides` skill belgeleri (`gpui-kit = "=0.11.0"` referansı: `Oku/oku-translate`) |
| Kodlama ilkeleri | Bilgi bankası | `coding-principles` (`kb principles`) |

## Onaylanan mimari kararlar

- **Arayüz ve platform:** Rust (Edition `2024`) + `gpui-kit = "=0.11.0"`; macOS, Windows ve Linux masaüstü uygulaması (uygulama ikonu dahil, **sistem tepsisi / tray yok**).
- **Kapsam ve kaynak:** Gömülü 7 varsayılan araca ek olarak kullanıcının erişebildiği herhangi bir Git deposu (GitHub, Bitbucket, GitLab, self-hosted; `public` veya `private`) desteklenir. Uygulama içinde token/parola saklanmaz; sistem `git` kimlik bilgileri (`ssh-agent` / OS credential helper) kullanılır ve arka plan işlemlerinin kilitlenmemesi için etkileşimsiz ortam (`GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`, `credential.interactive=never`, `GIT_SSH_COMMAND` tanımlı değilse `BatchMode=yes`) zorunlu tutulur.
- **Katalog konumu ve kullanıcı özelleştirmeleri:** `catalog.toml` gömülü varsayılan araç tanımlarını (`description` ve varsayılan monogram dahil) tutar. Tüm araçların (gömülü araç override'ları + kullanıcının eklediği özel araçlar) tüm alanları (ad, açıklama, repo URL, branch, kurulum türü/parametreleri, özel monogram veya görsel simge) `<config_dir>/user_catalog.json` ve `<config_dir>/icons/` altında saklanır. `settings.json` ve `installed.json` şemaları geriye dönük uyumlu kalır. Gömülü araçlar "Varsayılana Dön" ile sıfırlanabilir; kullanıcı araçları silinebilir. İlk gömülü araç listesi: `kb` (`knowledge-bank`), `notion-page` (`notion-styles-page`), `clean-skillcraft`, `law-of-demeter`, `coding-principles`, `clean-software-concerns`, `dsh-bridge`.
- **Kurulum ve güncelleme modeli:** GitHub Releases yerine kaynaktan kurulum (`git clone` / `git fetch` + `checkout`) ve yerel `installed.json` ile uzak commit `SHA` karşılaştırması kullanılır. Mevcut `cargo_bin`, `knowledge_repo`, `script_tool` türlerine ek olarak 4. esnek tür `custom_command` (`install_command` + opsiyonel `working_dir`, `post_install`, `requires`, `binary`) eklenir. Uzak `SHA` sorgusu (`git ls-remote`) ve klon/güncelleme, her aracın düzenlenebilir `repo` URL'si ve `branch` değeri üzerinden çalışır. Derleme sonrası `target/` klasörü otomatik temizlenir (`cargo clean`).
- **İşletim sistemine duyarlı dizinler:** Kaynak kodlar işletim sistemine göre varsayılan `sources/` dizininde (`macOS: ~/Library/Application Support/dev-launcher/sources`, `Linux: ~/.local/share/dev-launcher/sources`, `Windows: %LOCALAPPDATA%\dev-launcher\sources`) tutulur ve Ayarlar'dan değiştirilebilir; kullanıcının geliştirme klasörlerine dokunulmaz.
- **Otomatik güncelleme:** Araç bazlı `auto_update` tercihi her bilgisayardaki yerel `settings.json` dosyasında saklanır.
- **Workspace yapısı:** Derleme hızı, sıfır GUI bağımlılıklı CLI ve paralel worktree çalışması için 5 crate: `launcher-platform`, `launcher-catalog`, `launcher-installer`, `launcher-app` (GPUI), `launcher-cli` (`dev-launcher-cli`).
- **Ajan ve terminal CLI katmanı (`crates/launcher-cli` / `dev-launcher-cli`):** `gpui-kit` bağımlılığı olmadan derlenen ayrı workspace crate'i (*Effective Rust* Item 25 & 26). Minimal `clap` (`derive`, `default-features = false`, `features = ["std", "derive", "help", "usage", "error-context"]`) kullanır. Tüm komutlar (`list`, `show`, `status`, `doctor`, `install`, `update`, `uninstall`, `tool add/edit/reset/remove`, `config get/set`) etkileşimsizdir; `--json` modunda `stdout`'a yalnızca şemalı JSON (`schema_version = 1`), canlı loglar `stderr`'e gider; deterministik çıkış kodları (`0` başarılı, `1` çalışma/git/kurulum hatası, `2` argüman/doğrulama, `3` eksik önkoşul, `4` araç bulunamadı) garanti edilir.
- **Ortak koordinasyon katmanı (sıfır tekrar, sıfır gereksiz crate):** Ortam yükleme, dinamik önkoşul toplama, simge içe aktarma/temizlik ve katalog CRUD akışları `launcher-platform`, `launcher-catalog` ve `launcher-installer` (`LauncherWorkspace`) içine taşınır; hem `launcher-app` hem `launcher-cli` aynı tek doğruluk kaynağını kullanır.

## Geliştirme standartları

| Karar | Seçim |
|---|---|
| Geliştirme modeli | Test güdümlü (Red -> Green -> Refactor); çekirdek crate'ler UI'dan bağımsız birim/entegrasyon testleriyle doğrulanır. |
| Çalışma düzeni | Bağımsız crate'ler paralel worktree'lerde geliştirilir (`D2-saadettinBerber` ve `D3-saadettinBerber` paralel). |
| Dal ve worktree adları | Açık, konuya özel adlar kullanılır (`feat/platform-paths`, `feat/catalog-state` vb.); dal ve worktree adlarında kullanıcı adı (`saadettinBerber`) yer almaz. İş kimlikleri (`D<n>-saadettinBerber`) yalnızca karar ve plan belgelerinde kullanılır. |
| Çatışma çözümü | Henüz belirlenmedi (varsayılan öneri: çatışmada dur ve bildir). |
| Refactoring | Her ana faz/grup sonrasında planlı refactor noktası (`R1`, `R2`). |
| Green denetimi | `cargo check --locked`, `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` |
| Refactor denetimi | Kapsamdaki tüm testler ve aynı 4 zorunlu kontrol (uyarı kalmaz). |
| Bağlam ve kaynak sınırları | Henüz belirlenmedi (gerekirse `$development-setup` ile netleştirilir). |
| Mutation testing / Belgesiz okuma | Henüz belirlenmedi. |

## Yapılacak işler

| İş | Kabul koşulu | Durum |
|---|---|---|
| `D1-saadettinBerber` — Workspace ve katalog iskeleti | `Cargo.toml` (Edition `2024`, `resolver = "3"`), 4 crate iskeleti ve 7 araçlı `catalog.toml` oluşturulur; 4 zorunlu kontrol yeşil geçer. | Tamamlandı |
| `D2-saadettinBerber` — `launcher-platform` (OS dizinleri ve önkoşullar) | macOS/Linux/Windows varsayılan `sources/`, `config/`, `bin/` ve `knowledge-bank/` yolları çözülür; `git`/`cargo`/`node`/`dsh` önkoşul kontrolü ve symlink işlemleri birim testlerle doğrulanır. | Tamamlandı |
| `D3-saadettinBerber` — `launcher-catalog` (manifest, durum ve SHA kontrolü) | `catalog.toml`, `installed.json` ve `settings.json` (araç bazlı `auto_update`) okunur/yazılır; yerel ve uzak commit `SHA` karşılaştırması birim testlerle doğrulanır. | Tamamlandı |
| `D4-saadettinBerber` — `launcher-installer` (kurulum, güncelleme ve temizlik) | `cargo_bin`, `knowledge_repo` ve `script_tool` adaptörleri çalışır; derleme sonrası `target/` otomatik temizlenir; geçici yerel git repolarıyla entegrasyon testleri geçer. | Tamamlandı |
| `D5-saadettinBerber` — `launcher-app` (`gpui-kit` arayüzü ve ikon) | Masaüstü penceresi (tray olmadan, uygulama ikonuyla) açılır; filtreler (*Tümü / Yüklü / Eksik / Güncelleme Var*), tek tık kur/güncelle, araç bazlı `auto_update`, canlı log ve Ayarlar çalışır. | Tamamlandı |
| `D6-saadettinBerber` — `launcher-platform` & `launcher-catalog` (kullanıcı kataloğu ve genel Git URL) | `user_catalog.json`, `icons/` yolları, genel Git URL çözümleme/maskeleme, `custom_command`, `ToolIcon` ve gömülü+kullanıcı katalog birleştirme/validasyonu birim testlerle doğrulanır. | Tamamlandı |
| `D7-saadettinBerber` — `launcher-installer` (multi-host git, canlı log, `custom_command`) | SSH/HTTPS non-interactive git sync (URL/dal değişimi ve force-push dahil), gerçek canlı log akışı, süreç grubu iptali, `custom_command` adaptörü, dinamik `requires` ve güvenli temizlik testlerle doğrulanır. | Tamamlandı |
| `D8-saadettinBerber` — `launcher-app` (Ayarlar → Araçlar ve Katalog düzenleyici, özel simge/görsel) | Gömülü ve özel araçların tüm alanları Ayarlar'dan düzenlenir, yeni araç eklenir, özel araç silinir, gömülü araç varsayılana döner; PNG/JPEG/WebP/SVG görsel seçimi ve monogram fallback çalışır; dinamik önkoşullar taranır. | Tamamlandı |
| `D9-saadettinBerber` — Ortak koordinasyon katmanı (`LauncherWorkspace` + ortak yardımcılar) | `LauncherPaths` override'ları, `missing_prerequisites`, simge ve katalog yardımcıları, `LauncherWorkspace` çekirdek crate'lere taşınır; `launcher-app` tekrardan arındırılıp aynı tek doğruluk kaynağını kullanır. | Tamamlandı |
| `D10-saadettinBerber` — `launcher-cli` iskeleti, sorgu ve yaşam döngüsü komutları | Minimal `clap`, `src/lib.rs` (`CliEnv`) + ince `src/main.rs`, `--json` zarfı/çıkış kodları ve `list/show/status/doctor/install/update/uninstall` komutları mock birim testleriyle doğrulanır. | Tamamlandı |
| `D11-saadettinBerber` — `launcher-cli` katalog/ayar komutları ve entegrasyon testleri | `tool add/edit/reset/remove` ve `config get/set` komutları çalışır; gerçek `dev-launcher-cli` ikilisiyle geçici dizin ve yerel bare git depolarında uçtan uca testler yeşil geçer. | Tamamlandı |

## Çalışma sırası

| Sıra | İş | Worktree | Ön koşul |
|---|---|---|---|
| 1 | `D1-saadettinBerber` | `main` (`feat/workspace-skeleton`) | Karar kaydı onaylandı |
| 2 | `D2-saadettinBerber` | `feat/platform-paths` | `D1-saadettinBerber` `main` üzerinde doğrulandı |
| 2 | `D3-saadettinBerber` | `feat/catalog-state` | `D1-saadettinBerber` `main` üzerinde doğrulandı |
| 3 | `R1` — `launcher-platform` ve `launcher-catalog` refactor | `main` | `D2-saadettinBerber` ve `D3-saadettinBerber` birleştirilip doğrulandı |
| 4 | `D4-saadettinBerber` | `feat/installer-engine` | `R1` tamamlandı |
| 5 | `D5-saadettinBerber` | `feat/gpui-desktop-app` | `D4-saadettinBerber` doğrulandı |
| 6 | `R2` — Tam uygulama ve test refactor | `main` | `D5-saadettinBerber` doğrulandı |
| 7 | `D6-saadettinBerber` | `main` | `R2` tamamlandı; karar güncellemesi onaylandı |
| 8 | `D7-saadettinBerber` | `main` | `D6-saadettinBerber` doğrulandı |
| 9 | `D8-saadettinBerber` | `main` | `D7-saadettinBerber` doğrulandı |
| 10 | `R3` — Tam uygulama ve test refactor | `main` | `D8-saadettinBerber` doğrulandı |
| 11 | `D9-saadettinBerber` | `main` | `R3` tamamlandı; CLI kararları onaylandı |
| 12 | `D10-saadettinBerber` | `main` | `D9-saadettinBerber` doğrulandı |
| 13 | `D11-saadettinBerber` | `main` | `D10-saadettinBerber` doğrulandı |
| 14 | `R4` — CLI + ortak katman refactor ve doğrulama | `main` | `D11-saadettinBerber` doğrulandı |

## Birleştirme kuralları

- Paralel işler (`D2-saadettinBerber` ve `D3-saadettinBerber`) aynı doğrulanmış `D1-saadettinBerber` commit tabanından ayrılır ve ayrı crate dizinlerine (`crates/launcher-platform` ve `crates/launcher-catalog`) sahip olduğu için çakışma yüzeyi minimaldir.
- Birleştirme sırası: önce `D2-saadettinBerber`, sonra `D3-saadettinBerber`; her birleştirme sonrasında 4 zorunlu kontrol (`check`, `fmt`, `clippy`, `test`) birleşik ağaçta çalıştırılır.
- Onaylanmış karar kaydı tek başına uygulama başlatma yetkisi vermez; her iş başlatılmadan önce taban commit sabitlenir.

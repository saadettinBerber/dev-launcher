# dev-launcher geliştirme kararları

**Hedef dal** `main`

**Geliştirme dili** Rust

**19 Aralık 2026** · `D1-saadettinBerber`, `D2-saadettinBerber`, `D3-saadettinBerber`, `R1` ve `D4-saadettinBerber` tamamlandı. `D5-saadettinBerber` (`feat/gpui-desktop-app`) sıradadır.

## Kaynaklar

| Kaynak | Erişim | Konum |
|---|---|---|
| Mimari tasarım | Markdown | [architecture.md](architecture.md) |
| Araştırma ve mimari tasarım | Markdown | [research.md](plans/research.md) |
| Karar ve plan biçimi | Markdown | `clean-skillcraft` (`skills/partials/decision-format.md`, `skills/cores/decision-management.md`) |
| Rust geliştirme standartları | Markdown | `rust-development` (`AGENTS.md`, `docs/clean-code.md`, `docs/proje-yapisi.md`) |
| GPUI Kit kuralları | Markdown | `gpui-kit` ve `gpui-kit-design-guides` skill belgeleri (`gpui-kit = "=0.11.0"` referansı: `Oku/oku-translate`) |
| Kodlama ilkeleri | Bilgi bankası | `coding-principles` (`kb principles`) |

## Onaylanan mimari kararlar

- **Arayüz ve platform:** Rust (Edition `2024`) + `gpui-kit = "=0.11.0"`; macOS, Windows ve Linux masaüstü uygulaması (uygulama ikonu dahil, **sistem tepsisi / tray yok**).
- **Kapsam ve kaynak:** Yalnızca kullanıcının kendi herkese açık (`public`) GitHub repoları; üçüncü parti araçlar kapsam dışı.
- **Katalog konumu:** `catalog.toml` doğrudan `dev-launcher` reposunun içinde tutulur. İlk araç listesi: `kb` (`knowledge-bank`), `notion-page` (`notion-styles-page`), `clean-skillcraft`, `law-of-demeter`, `coding-principles`, `clean-software-concerns`, `dsh-bridge`.
- **Kurulum ve güncelleme modeli:** GitHub Releases yerine kaynaktan kurulum (`git clone` / `git pull --ff-only` + `cargo install --locked --force` veya repo symlink / script). Güncelleme tespiti yerel `installed.json` içindeki son kurulan Git commit kimliği (`SHA`) ile uzak `main` dalı `SHA` karşılaştırmasıyla yapılır. Derleme sonrası `target/` klasörü otomatik temizlenir (`cargo clean`).
- **İşletim sistemine duyarlı dizinler:** Kaynak kodlar işletim sistemine göre varsayılan `sources/` dizininde (`macOS: ~/Library/Application Support/dev-launcher/sources`, `Linux: ~/.local/share/dev-launcher/sources`, `Windows: %LOCALAPPDATA%\dev-launcher\sources`) tutulur ve Ayarlar'dan değiştirilebilir; kullanıcının geliştirme klasörlerine dokunulmaz.
- **Otomatik güncelleme:** Araç bazlı `auto_update` tercihi her bilgisayardaki yerel `settings.json` dosyasında saklanır.
- **Workspace yapısı:** Derleme hızı ve paralel worktree çalışması için 4 crate: `launcher-platform`, `launcher-catalog`, `launcher-installer`, `launcher-app`.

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
| `D5-saadettinBerber` — `launcher-app` (`gpui-kit` arayüzü ve ikon) | Masaüstü penceresi (tray olmadan, uygulama ikonuyla) açılır; filtreler (*Tümü / Yüklü / Eksik / Güncelleme Var*), tek tık kur/güncelle, araç bazlı `auto_update`, canlı log ve Ayarlar çalışır. | Bekliyor |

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

## Birleştirme kuralları

- Paralel işler (`D2-saadettinBerber` ve `D3-saadettinBerber`) aynı doğrulanmış `D1-saadettinBerber` commit tabanından ayrılır ve ayrı crate dizinlerine (`crates/launcher-platform` ve `crates/launcher-catalog`) sahip olduğu için çakışma yüzeyi minimaldir.
- Birleştirme sırası: önce `D2-saadettinBerber`, sonra `D3-saadettinBerber`; her birleştirme sonrasında 4 zorunlu kontrol (`check`, `fmt`, `clippy`, `test`) birleşik ağaçta çalıştırılır.
- Onaylanmış karar kaydı tek başına uygulama başlatma yetkisi vermez; her iş başlatılmadan önce taban commit sabitlenir.

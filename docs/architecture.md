# dev-launcher mimarisi

**19 Aralık 2026** · Onaylanan mimari kararlar, gerekçeler, crate sınırları, veri akışı ve geliştirme aşamaları. İlgili belgeler: [decision.md](decision.md) ve [research.md](plans/research.md).

## 1. Amaç ve Kapsam

---

**`dev-launcher`, varsayılan araç kataloğuyla birlikte kullanıcının erişebildiği herhangi bir Git deposunu (GitHub, Bitbucket, GitLab, self-hosted; `public` veya `private`) üç işletim sisteminde tek yerden kurup güncelleyen bir masaüstü uygulamasıdır.**

- **Kapsam içi:** Gömülü 8 araç (`kb` (`knowledge-bank`), `notion-page` (`notion-styles-page`), `clean-skillcraft`, `law-of-demeter`, `coding-principles`, `clean-software-concerns`, `dsh-bridge`, `check-it`), tüm araçların Ayarlar'dan düzenlenmesi (ad, açıklama, repo URL, branch, kurulum türü/parametreleri, özel monogram veya yerel görsel simge) ve kullanıcının eklediği özel depolar / `custom_command` projeleri.

- **Kapsam dışı:** Uygulama içi token/parola kasası (sistem `git` kimlik bilgileri kullanılır) ve sistem tepsisi (`tray`) yaşam döngüsü.

- **Kullanıcı deneyimi:** Uygulama ikonuyla doğrudan açılan sade bir masaüstü penceresidir; araçların kurulum durumunu gösterir, tek tıkla kurulum/güncelleme yapar ve araç bazlı otomatik güncelleme (`auto_update`) sunar.

## 2. Alınan Mimari Kararlar ve Gerekçeleri

---

**Her karar karmaşıklığı azaltmak, disk alanını korumak ve macOS, Linux ve Windows üzerinde tutarlı davranmak için seçildi.**

| Konu | Seçilen karar | Gerekçe |
|---|---|---|
| Arayüz ve teknoloji | Rust (Edition `2024`) + `gpui-kit = "=0.11.0"` | Saf HTML tarayıcı güvenlik sınırları nedeniyle diskteki araçları yönetemez. Yerel web sunucusu veya Tauri yerine, zaten OS başına derlenmiş tek binary gerektiğinde ekosistemle uyumlu native arayüz daha temizdir. `gpui-kit = "=0.11.0"`, `Oku/oku-translate` projesinde doğrulanmıştır. |
| Pencere ve arka plan | Sadece ana pencere + uygulama ikonu (**tray yok**) | Sistem tepsisi (`tray-icon`) ve menü çubuğu entegrasyonu üç işletim sisteminde event-loop karmaşıklığı yaratır. İlk mimari sade tutulur; otomatik güncelleme kontrolleri uygulama açıkken yapılır. |
| Kurulum ve güncelleme | Kaynaktan kurulum + Commit `SHA` karşılaştırması | Araç repolarında GitHub Releases yoktur. Yerel `installed.json` içindeki son kurulan Git commit kimliği (`SHA`) ile her aracın düzenlenebilir `repo` URL'si ve `branch` değerindeki uzak `SHA` karşılaştırılarak güncelleme tespiti yapılır. |
| Disk alanı yönetimi | Derleme sonrası `target/` temizliği (`cargo clean`) | Rust derleme çıktıları yüzlerce MB yer kaplar. Binary kurulduktan hemen sonra `target/` temizlenir; diskte yalnızca kaynak kod ve kurulan binary kalır. |
| Dizin izolasyonu | OS-duyarlı `sources/` + güvenli harici git güncellemesi | Yönetilen `sources/` dizini tam yetkili (`--force`, `cargo clean`, kaldırma) kalır. Kullanıcının tanıttığı ve `origin` adresi araç tanımıyla eşleşen harici git dizinleri ise yalnızca yıkıcı olmayan biçimde (temiz çalışma ağacı + beklenen dal + `git merge --ff-only`, `cargo clean` ve silme olmadan) yerinde güncellenir. |
| Katalog ve tercihler | Gömülü `catalog.toml`, yerel `user_catalog.json`, `icons/`, `settings.json` ve `installed.json` | Gömülü araç tanımları (`description` dahil) tek kaynakta (`catalog.toml`) yaşar; kullanıcı override'ları, özel araçlar ve simge görselleri `<config_dir>/user_catalog.json` ile `<config_dir>/icons/` altında saklanır. `settings.json` ve `installed.json` şemaları geriye dönük uyumlu kalır. |
| Hafif bağımlılık yığını | `gpui-kit` arka plan executor'ı + sistem `git` (etkileşimsiz SSH/HTTPS) | Uzak commit `SHA` kontrolünü `git ls-remote` (`GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`, `credential.interactive=never`, `BatchMode=yes`) ile yapmak hem GitHub API sınırından hem uygulama içi token/TLS/`libgit2` yükünden kaçınır ve SSH/credential helper ile GitHub, Bitbucket ve GitLab özel depolarını doğal destekler. |

### İşletim sistemine göre varsayılan dizinler

| İşletim sistemi | Varsayılan `sources/` dizini | Varsayılan binary dizini |
|---|---|---|
| **macOS** | `~/Library/Application Support/dev-launcher/sources/<araç>` | `~/.cargo/bin` veya `~/.local/bin` |
| **Linux** | `~/.local/share/dev-launcher/sources/<araç>` | `~/.cargo/bin` veya `~/.local/bin` |
| **Windows** | `%LOCALAPPDATA%\dev-launcher\sources\<araç>` | `%USERPROFILE%\.cargo\bin` |

## 3. Workspace ve Crate Sınırları

---

**Bağımlılıklar tek yönde aşağı akar; `gpui-kit` yalnızca `launcher-app` katmanında bulunur.**

```text
launcher-app (gpui-kit = "=0.11.0" arayüzü)     launcher-cli (dev-launcher-cli, clap, --json, sıfır GUI bağımlılığı)
        \                                                      /
         ├── launcher-self-update (GitHub Releases + kaynak derleme yedeği, self-replace)
         └────────── launcher-installer (LauncherWorkspace, git, adaptörler, canlı log, temizlik)
                       ├── launcher-catalog (catalog.toml, user_catalog.json, icons, installed.json, settings.json, SHA)
                       └── launcher-platform (OS dizinleri, önkoşullar, dosya/symlink işlemleri)
```

- **`crates/launcher-platform`:** İşletim sistemini (`macOS`, `Linux`, `Windows`) algılar; varsayılan `sources/`, `config/`, `icons/`, `bin/` ve `knowledge-bank/` yollarını üretir; dinamik önkoşulları kontrol eder, `PATH` zenginleştirme ve güvenli symlink ekleme/silme işlemlerini sağlar.

- **`crates/launcher-catalog`:** Gömülü `catalog.toml`, yerel `user_catalog.json` (override'lar + özel araçlar), `installed.json` ve `settings.json` dosyalarını yönetir; genel Git URL çözümleme/maskeleme, doğrulama, etkin katalog birleştirme ve uzak commit `SHA` durum hesabını yapar.

- **`crates/launcher-installer`:** `cargo_bin`, `knowledge_repo`, `script_tool` ve `custom_command` adaptörlerini yürütür; multi-host SSH/HTTPS `git clone` / `fetch` + `checkout`, URL/dal değişimi, `cargo install --locked --force`, symlink bağlantıları, derleme sonrası `target/` temizliği ve gerçek canlı log akışıyla süreç grubu iptalini uygular.

- **`crates/launcher-app`:** Tek UI katmanıdır; pencereyi çizer, filtreleri (*Tümü / Yüklü / Eksik / Güncelleme Var*), tek tık kur/güncelle aksiyonlarını, araç bazlı `auto_update` anahtarlarını, canlı logu ve Ayarlar ekranını (Araçlar ve Katalog düzenleyici + özel simge/görsel seçici dahil) sunar. Uzun süren I/O ve derleme işlerini `cx.background_spawn` ile arka planda çalıştırır.

- **`crates/launcher-cli` (`dev-launcher-cli`):** Ajanlar ve terminal kullanıcıları için `gpui-kit` bağımlılığı olmayan ayrı CLI crate'idir. `build.rs` ile gömülen `DEV_LAUNCHER_BUILD_SHA` bilgisini `--version` çıktısında raporlar; `LauncherWorkspace` üzerinde `list/show/status/doctor/install/update/uninstall`, `tool add/edit/reset/remove` ve `config get/set` komutlarını etkileşimsiz çalıştırır; `--json` modunda `stdout`'a yalnızca `schema_version = 1` zarflı JSON, canlı logları `stderr`'e yazar ve deterministik çıkış kodları (`0`–`4`) döndürür.

- **`crates/launcher-self-update`:** `dev-launcher` masaüstü uygulamasının (`UpdateComponent::DesktopApp`) ve eşlikçi `dev-launcher-cli` aracının (`UpdateComponent::Cli`) `gpui-kit` bağımlılığı olmayan ortak hibrit güncelleme crate'idir. Önce GitHub Releases (`vX.Y.Z` + `SHA256SUMS.txt` doğrulama + güvenli `.tar.gz`/`.zip` açma) akışını dener; depo özel (*private*) olduğu için erişilemiyorsa, release yoksa veya `main` kanalı seçildiyse `git ls-remote` + `cargo build --release --locked -p launcher-app` / `-p launcher-cli` yedeğine düşer. Masaüstü ikili değişimi `self-replace` + yeniden başlatma ile; CLI kurulumu/güncellemesi ise `launcher-platform::resolve_cli_install_target` ile belirlenen yolda atomik ikili değişimiyle (`SystemBinaryInstaller`) yürütülür.

Çekirdek üç crate `gpui-kit`'e bağımlı olmadığı için birim ve entegrasyon testleriyle hızlıca doğrulanır ve paralel worktree'lerde çakışmadan geliştirilir.

## 4. Kurulum ve Güncelleme Yaşam Döngüsü

---

**Her araç aynı durum ve doğrulama akışından geçer.**

1. **Önkoşul kontrolü:** `launcher-platform`, sistemde `git`, `cargo`, `node`, `dsh` ve aktif katalogdaki araçların tüm dinamik `requires` komutlarının bulunup bulunmadığını doğrular.

2. **Durum yükleme:** `launcher-catalog`, gömülü `catalog.toml` ile yerel `user_catalog.json` kayıtlarını birleştirir; `installed.json` (son kurulan commit `SHA`) ve `settings.json` (araç bazlı `auto_update`, özel dizin) tercihlerini okur.

3. **Uzak sürüm kontrolü:** Her aracın `repo` (kısa `owner/repo` veya tam HTTPS/SSH URL) ve `branch` bilgisi için uzak depodaki son commit `SHA` değeri `git ls-remote` (etkileşimsiz SSH/HTTPS) üzerinden sorgulanır.

4. **Durum üretme:** Yerel kurulum ve uzak `SHA` karşılaştırılarak her araç için durum belirlenir: `NotInstalled`, `External` (`Unknown`, `UpToDate`, `UpdateAvailable`, `CheckFailed`), `UpToDate`, `UpdateAvailable` veya `CheckFailed`.

5. **Kurulum/güncelleme adaptörü:** Araç `auto_update` kapsamındaysa veya kullanıcı başlattıysa iki güvenli yol izlenir:

   - **Yönetilen `sources/` dizini:** Depo `origin` URL'si eşitlenir, `fetch` + `checkout --force -B` çalışır ve kurulum sonrası `clean_target = true` ise `target/` temizlenir.

   - **Harici git dizini (`External` ve `origin` eşleşmesi):** Çalışma ağacı temizse ve beklenen daldaysa yalnızca `git fetch` + `git merge --ff-only` uygulanır; kirli/farklı dal/detached HEAD/çakışma durumunda durulup hata bildirilir. `knowledge_repo` için mevcut symlink değiştirilmez; diğer türlerde kurulum adaptörü `repo_root` içinde **`cargo clean` çalıştırmadan** yürütülür ve harici dizin asla silinmez (`installed.json` güncellenmez). Salt binary (`SystemBinary`) veya git dışı harici tespitlerde *"Yönetime Al"* davranışı korunur.

   Adaptör davranışları:

   - `cargo_bin`: `cargo install --locked --force` ve varsa `post_install` komutu (`clean-skillcraft install` gibi).

   - `knowledge_repo`: yönetilen kurulumda `knowledge-bank` veri dizinine ilgili klasör veya `link_subpath` (`principles/`) bağlantısı; harici dizinde yalnızca güvenli git güncellemesi.

   - `script_tool`: önkoşul kontrolüyle (`node`, `dsh` vb.) aracın kendi kurulum/yenileme akışı.

   - `custom_command`: kullanıcının tanımladığı serbest kurulum komutu (`install_command`, opsiyonel `working_dir` içinde `sh -c` / `cmd /C`), varsa `post_install`.

6. **Temizlik:** Yalnızca yönetilen `sources/` dizinindeki `clean_target = true` tanımlı `cargo_bin` araçlarında kurulum biter bitmez `target/` klasörü `cargo clean` ile silinir. Harici geliştirme dizinlerindeki `target/` klasörüne dokunulmaz.

7. **Kayıt:** Yönetilen kurulum başarılıysa yeni kurulan commit `SHA` değeri `installed.json` dosyasına yazılır; harici git güncellemesinde `installed.json` değiştirilmez. Hata oluşursa araç `Failed` durumuna alınır ve log kullanıcıya gösterilir.

## 5. Geliştirme Aşamaları ve Dal Stratejisi

---

**Dal ve worktree adları açık ve konuya özeldir; kullanıcı adı (`saadettinBerber`) dal veya worktree adlarında yer almaz.**

İş kimlikleri (`D<n>-saadettinBerber`) yalnızca [decision.md](decision.md) ve plan belgelerinde izleme amacıyla kullanılır. Her aşama dört zorunlu kontrol (`cargo check --locked`, `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`) yeşil olmadan kapatılmaz.

| Aşama | İş kimliği | Dal / worktree | Kapsam | Durum |
|---|---|---|---|---|
| 1 | `D1-saadettinBerber` | `main` (`feat/workspace-skeleton`) | 4 crate'lik workspace, `Cargo.lock` ve 7 araçlı `catalog.toml` | Tamamlandı (`6a95238`) |
| 2 | `D2-saadettinBerber` | `feat/platform-paths` | `launcher-platform`: OS dizinleri, önkoşullar ve symlink yardımcıları (paralel) | Tamamlandı |
| 2 | `D3-saadettinBerber` | `feat/catalog-state` | `launcher-catalog`: manifest, `installed.json`, `settings.json` ve `SHA` karşılaştırma (paralel) | Tamamlandı |
| 3 | `R1` | `main` | `launcher-platform` ve `launcher-catalog` birleşik refactor ve doğrulama | Tamamlandı (`78c46c6`) |
| 4 | `D4-saadettinBerber` | `feat/installer-engine` | `launcher-installer`: adaptörler, canlı log, `target/` temizliği ve geçici git repo testleri | Tamamlandı (`44ddba6`) |
| 5 | `D5-saadettinBerber` | `feat/gpui-desktop-app` | `launcher-app`: `gpui-kit` penceresi, filtreler, kur/güncelle, `auto_update`, Ayarlar ve ikon | Tamamlandı (`959cd92`) |
| 6 | `R2` | `main` | v2 tasarım uyarlaması, ortak rozet/eylem kaynakları ve tam uygulama refactor | Tamamlandı |
| 7 | `D6-saadettinBerber` | `main` | `launcher-platform` & `launcher-catalog`: `user_catalog.json`, `icons/`, genel Git URL, `custom_command` | Tamamlandı |
| 8 | `D7-saadettinBerber` | `main` | `launcher-installer`: multi-host git sync, canlı log, süreç grubu iptali, `custom_command` | Tamamlandı |
| 9 | `D8-saadettinBerber` | `main` | `launcher-app`: Ayarlar → Araçlar ve Katalog düzenleyici, özel simge/görsel, dinamik önkoşullar | Tamamlandı |
| 10 | `R3` | `main` | Tam uygulama ve test refactor | Tamamlandı |
| 11 | `D9-saadettinBerber` | `main` | Ortak koordinasyon katmanı (`LauncherWorkspace`, simge/önkoşul yardımcıları) ve `launcher-app` sadeleştirmesi | Tamamlandı |
| 12 | `D10-saadettinBerber` | `main` | `launcher-cli` (`dev-launcher-cli`): minimal `clap`, `CliEnv`, sorgu ve yaşam döngüsü komutları | Tamamlandı |
| 13 | `D11-saadettinBerber` | `main` | `launcher-cli`: `tool`/`config` komutları ve gerçek binary entegrasyon testleri | Tamamlandı |
| 14 | `R4` | `main` | CLI + ortak katman refactor ve 4 zorunlu kontrol | Tamamlandı |
| 15 | `D12-saadettinBerber` | `feat/self-update` | `launcher-self-update`: hibrit öz-güncelleme motoru ve mock testler | Tamamlandı |
| 16 | `D13-saadettinBerber` | `feat/self-update` | `launcher-app`: `art.jpeg` ikonu, `build.rs` ve öz-güncelleme arayüzü | Tamamlandı |
| 17 | `D14-saadettinBerber` | `feat/self-update` | `.github/workflows/release.yml`: 5 hedef için `launcher-app` + `dev-launcher-cli` | Tamamlandı |
| 18 | `R5` | `feat/self-update` | Öz-güncelleme refactor, `rust-check` ve 4 zorunlu kontrol | Tamamlandı |

Güncel durum, kabul koşulları ve birleştirme kuralları için [decision.md](decision.md) dosyasını esas al.

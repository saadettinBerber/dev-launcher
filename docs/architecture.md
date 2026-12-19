# dev-launcher mimarisi

**19 Aralık 2026** · Onaylanan mimari kararlar, gerekçeler, crate sınırları, veri akışı ve geliştirme aşamaları. İlgili belgeler: [decision.md](decision.md) ve [research.md](plans/research.md).

## 1. Amaç ve Kapsam

---

**`dev-launcher`, yalnızca kullanıcının kendi herkese açık (`public`) GitHub repolarını üç işletim sisteminde tek yerden kurup güncelleyen bir masaüstü uygulamasıdır.**

- **Kapsam içi:** `kb` (`knowledge-bank`), `notion-page` (`notion-styles-page`), `clean-skillcraft`, `law-of-demeter`, `coding-principles`, `clean-software-concerns` ve `dsh-bridge`.

- **Kapsam dışı:** Üçüncü parti araçlar (`ripgrep`, `gh` vb.), GitHub Releases üretimi ve sistem tepsisi (`tray`) yaşam döngüsü.

- **Kullanıcı deneyimi:** Uygulama ikonuyla doğrudan açılan sade bir masaüstü penceresidir; araçların kurulum durumunu gösterir, tek tıkla kurulum/güncelleme yapar ve araç bazlı otomatik güncelleme (`auto_update`) sunar.

## 2. Alınan Mimari Kararlar ve Gerekçeleri

---

**Her karar karmaşıklığı azaltmak, disk alanını korumak ve macOS, Linux ve Windows üzerinde tutarlı davranmak için seçildi.**

| Konu | Seçilen karar | Gerekçe |
|---|---|---|
| Arayüz ve teknoloji | Rust (Edition `2024`) + `gpui-kit = "=0.11.0"` | Saf HTML tarayıcı güvenlik sınırları nedeniyle diskteki araçları yönetemez. Yerel web sunucusu veya Tauri yerine, zaten OS başına derlenmiş tek binary gerektiğinde ekosistemle uyumlu native arayüz daha temizdir. `gpui-kit = "=0.11.0"`, `Oku/oku-translate` projesinde doğrulanmıştır. |
| Pencere ve arka plan | Sadece ana pencere + uygulama ikonu (**tray yok**) | Sistem tepsisi (`tray-icon`) ve menü çubuğu entegrasyonu üç işletim sisteminde event-loop karmaşıklığı yaratır. İlk mimari sade tutulur; otomatik güncelleme kontrolleri uygulama açıkken yapılır. |
| Kurulum ve güncelleme | Kaynaktan kurulum + Commit `SHA` karşılaştırması | Araç repolarında GitHub Releases yoktur. Yerel `installed.json` içindeki son kurulan Git commit kimliği (`SHA`) ile uzak `main` dalı `SHA` karşılaştırılarak güncelleme tespiti yapılır. |
| Disk alanı yönetimi | Derleme sonrası `target/` temizliği (`cargo clean`) | Rust derleme çıktıları yüzlerce MB yer kaplar. Binary kurulduktan hemen sonra `target/` temizlenir; diskte yalnızca kaynak kod ve kurulan binary kalır. |
| Dizin izolasyonu | OS-duyarlı varsayılan `sources/` dizini | Launcher kendi indirme/derleme dizinini yönetir ve Ayarlar'dan değiştirilebilir; kullanıcının geliştirme klasörlerindeki yarıda kalmış değişikliklere dokunmaz. |
| Katalog ve tercihler | Repo içi `catalog.toml`, yerel `settings.json` ve `installed.json` | Araç tanımları tek kaynakta (`dev-launcher` içinde) yaşar; araç bazlı `auto_update` ve özel dizin tercihleri her bilgisayarda ayrı saklanır. |
| Hafif bağımlılık yığını | `gpui-kit` arka plan executor'ı + sistem `git` (`ls-remote`, `GIT_TERMINAL_PROMPT=0`) | Uzak commit `SHA` kontrolünü `git ls-remote` ile yapmak hem GitHub API'nin kimliksiz 60 istek/saat sınırından kaçınır hem de ekstra HTTP/TLS (`ureq`, `tokio`) ve `libgit2` bağımlılıklarını önler. |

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
launcher-app (gpui-kit = "=0.11.0" arayüzü, zamanlayıcı)
  ├── launcher-installer (git clone/pull, cargo install, symlink, cargo clean)
  │     ├── launcher-catalog (catalog.toml, installed.json, settings.json, SHA)
  │     └── launcher-platform (OS dizinleri, önkoşullar, dosya/symlink işlemleri)
  ├── launcher-catalog
  └── launcher-platform
```

- **`crates/launcher-platform`:** İşletim sistemini (`macOS`, `Linux`, `Windows`) algılar; varsayılan `sources/`, `config/`, `bin/` ve `knowledge-bank/` yollarını üretir; önkoşulları (`git`, `cargo`, `node`, `dsh`) kontrol eder ve platforma uygun symlink/dosya işlemlerini sağlar.

- **`crates/launcher-catalog`:** `catalog.toml`, yerel `installed.json` ve `settings.json` (araç bazlı `auto_update`, özel `sources` dizini) dosyalarını yönetir; yerel ve uzak commit `SHA` değerlerini karşılaştırarak araç durumunu hesaplar.

- **`crates/launcher-installer`:** `cargo_bin`, `knowledge_repo` ve `script_tool` adaptörlerini yürütür; `git clone` / `git pull --ff-only`, `cargo install --locked --force`, symlink bağlantıları ve derleme sonrası `target/` temizliğini uygular; çıktıyı canlı log olarak iletir.

- **`crates/launcher-app`:** Tek UI katmanıdır; pencereyi çizer, filtreleri (*Tümü / Yüklü / Eksik / Güncelleme Var*), tek tık kur/güncelle aksiyonlarını, araç bazlı `auto_update` anahtarlarını, canlı logu ve Ayarlar ekranını sunar. Uzun süren I/O ve derleme işlerini `cx.background_spawn` ile arka planda çalıştırır.

Çekirdek üç crate `gpui-kit`'e bağımlı olmadığı için birim ve entegrasyon testleriyle hızlıca doğrulanır ve paralel worktree'lerde çakışmadan geliştirilir.

## 4. Kurulum ve Güncelleme Yaşam Döngüsü

---

**Her araç aynı durum ve doğrulama akışından geçer.**

1. **Önkoşul kontrolü:** `launcher-platform`, sistemde `git`, `cargo` ve ilgili araç için gerekiyorsa `node`/`dsh` komutlarının bulunup bulunmadığını doğrular.

2. **Durum yükleme:** `launcher-catalog`, `catalog.toml` tanımlarını, yerel `installed.json` (son kurulan commit `SHA`) kayıtlarını ve `settings.json` (araç bazlı `auto_update`, özel dizin) tercihlerini okur.

3. **Uzak sürüm kontrolü:** Her aracın `repo` ve `branch` (`main`) bilgisi için GitHub'daki son commit `SHA` değeri `git ls-remote` (`GIT_TERMINAL_PROMPT=0`) üzerinden sorgulanır.

4. **Durum üretme:** Yerel kurulum ve uzak `SHA` karşılaştırılarak her araç için durum belirlenir: `NotInstalled`, `UpToDate`, `UpdateAvailable` veya `CheckFailed`.

5. **Kurulum/güncelleme adaptörü:** Araç `auto_update` kapsamındaysa veya kullanıcı başlattıysa ilgili adaptör çalışır:

   - `cargo_bin`: `git clone` veya `git pull --ff-only`, ardından `cargo install --locked --force` ve varsa `post_install` komutu (`clean-skillcraft install` gibi).

   - `knowledge_repo`: `git clone` veya `git pull --ff-only`, ardından `knowledge-bank` veri dizinine ilgili klasör veya `link_subpath` (`principles/`) bağlantısı.

   - `script_tool`: `git clone` veya `git pull --ff-only`, ardından önkoşul kontrolüyle (`node`, `dsh`) aracın kendi kurulum/yenileme akışı.

6. **Temizlik:** `clean_target = true` tanımlı `cargo_bin` araçlarında kurulum biter bitmez `target/` klasörü `cargo clean` ile silinir.

7. **Kayıt:** İşlem başarılıysa yeni kurulan commit `SHA` değeri `installed.json` dosyasına yazılır; hata oluşursa araç `Failed` durumuna alınır ve log kullanıcıya gösterilir.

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

Güncel durum, kabul koşulları ve birleştirme kuralları için [decision.md](decision.md) dosyasını esas al.

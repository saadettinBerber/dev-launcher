# dev-launcher araştırma ve mimari notları

**19 Aralık 2026** · Onaylanan kararların dayandığı gözlemler, araç envanteri ve teknik yığın notları. İlgili karar kaydı: [decision.md](../decision.md).

## Mevcut araç envanteri

İncelenen 7 herkese açık (`public`) GitHub reposunun hiçbirinde şu an GitHub Releases veya `.github/workflows` release otomasyonu bulunmuyor. Kurulumlar `cargo install`, `git pull` veya symlink/script ile yapılıyor.

| Araç | GitHub Reposu | Tür | Kurulum / Derleme Detayı | Hedef Dizin (macOS gözlemi) |
|---|---|---|---|---|
| `kb` | `https://github.com/saadettinBerber/knowledge-bank` | Rust CLI + skill | `crates/cli` (`[[bin]] name = "kb"`); `cargo install --path crates/cli --locked` | `~/.cargo/bin/kb`, veri bağlantıları `~/.local/share/knowledge-bank/` |
| `notion-page` | `https://github.com/saadettinBerber/notion-styles-page` | Rust CLI + skill | Cargo paketi `notion-sayfa`, binary `notion-page`; `cargo install --locked --path .` | `~/.cargo/bin/notion-page` ve skill dizinleri (`~/.agents/skills` vb.) |
| `clean-skillcraft` | `https://github.com/saadettinBerber/clean-skillcraft` | Rust CLI + 37 skill | `[[bin]] name = "clean-skillcraft"`; `install` ve `update` alt komutları | `~/.cargo/bin/clean-skillcraft` ve `~/.agents/skills` |
| `law-of-demeter` | `https://github.com/saadettinBerber/law-of-demeter` | Rust CLI | Workspace (`resolver = "3"`, Edition `2024`); `crates/cli` (`[[bin]] name = "law-of-demeter"`) | `~/.cargo/bin/law-of-demeter` |
| `coding-principles` | `https://github.com/saadettinBerber/coding-principles` | Saf Markdown ilke reposu | Derleme adımı yok; `principles/` alt dizini `kb` içine bağlanır | `~/.local/share/knowledge-bank/coding-principles` |
| `clean-software-concerns` | `https://github.com/saadettinBerber/clean-software-concerns` | Saf Markdown bilgi reposu | Derleme adımı yok; yerelde bağımsız repo yok | `kb` veri dizinine bağlanacak |
| `dsh-bridge` | `https://github.com/saadettinBerber/dsh-bridge` | Node/DSH eklentisi + CLI | `node` ve `dsh` gerektirir; `dsh plugin --profile web add` ve `dshctl` | `~/.dsh/profiles/web` ve `~/.local/bin/dshctl` |

## Rust ve `gpui-kit` ortam gözlemleri

- **Yerel araç zinciri:** `rustc 1.99.1 (58cf8f9c3 2026-10-13)` ve `cargo 1.99.1 (5f94df478 2026-08-27)`.
- **Kanıtlanmış `gpui-kit` kurulumu (`Oku/oku-translate`):**
  - Rust Edition `2024`.
  - `gpui-kit = { version = "=0.11.0", default-features = false, features = ["component", "assets"] }`.
  - Linux hedefi için `[target.'cfg(target_os = "linux")'.dependencies]` altında `features = ["x11"]`.
  - Testler için `[dev-dependencies]` altında `features = ["component", "assets", "test-support"]`.
  - Geliştirme derlemelerinde bağımlılık hızı için `[profile.dev.package."*"] opt-level = 2`.
- **Katman kuralı:** Çekirdek crate'ler (`launcher-platform`, `launcher-catalog`, `launcher-installer`) `gpui-kit`'e bağımlı olmaz. `launcher-app` tek UI katmanıdır; uzun süren I/O ve derleme işlerini `cx.background_spawn` ile arka planda çalıştırır.

## ArtCraft Launcher inceleme notları

Kurulu `/Applications/ArtCraft Launcher.app` (`0.21.0`) incelendiğinde şu mimari tercihler gözlendi:

- **Workspace ayrımı:** `apps/artcraft-launcher`, `crates/core`, `crates/native`, `crates/ui-egui`.
- **Hafif HTTP ve TLS:** `tokio` veya `reqwest` yerine senkron `ureq` (`rustls`) kullanıyor.
- **Yardımcı crate'ler:** `serde`, `serde_json`, `toml`, `semver`, `sha2`.

**Çıkarım:** `gpui-kit` kendi arka plan iş parçacığı havuzuna (`cx.background_spawn`) ve zamanlayıcısına (`timer`) sahip olduğundan, uzak `SHA` sorguları için senkron `ureq` (`rustls` + `json`) kullanmak `tokio` bağımlılığını önler ve derleme süresini kısa tutar.

## Önerilen minimal crate yığını

| İhtiyaç | Önerilen crate / yöntem | Gerekçe |
|---|---|---|
| OS-duyarlı dizinler | `dirs` | `config`, `data_local`, `cache` ve binary dizinlerini üç işletim sisteminde tutarlı çözer. |
| GitHub API (commit SHA kontrolü) | `ureq` (`rustls`, `json`) | `tokio` gerektirmez; `cx.background_spawn` içinde doğrudan çalışır. |
| Serileştirme | `serde`, `serde_json`, `toml` | `catalog.toml`, `installed.json` ve `settings.json` için standart. |
| Hata yönetimi | `thiserror` | Çekirdek crate'lerde anlamlı domain hata tipleri. |
| Git işlemleri | Sistem `git` komutu (`GIT_TERMINAL_PROMPT=0`) | `git2` / `libgit2` C derleme yükünden kaçınır ve mevcut kullanıcı ayarlarına uyar. |

## İşletim sistemine göre varsayılan dizinler

| İşletim sistemi | Varsayılan `sources/` dizini | Varsayılan binary dizini |
|---|---|---|
| **macOS** | `~/Library/Application Support/dev-launcher/sources/<araç>` | `~/.cargo/bin` veya `~/.local/bin` |
| **Linux** | `~/.local/share/dev-launcher/sources/<araç>` | `~/.cargo/bin` veya `~/.local/bin` |
| **Windows** | `%LOCALAPPDATA%\dev-launcher\sources\<araç>` | `%USERPROFILE%\.cargo\bin` |

Launcher yalnızca kendi `sources/` dizinini yönetir; kullanıcının geliştirme klasörlerine dokunmaz.

## Taslak `catalog.toml` (`D1-saadettinBerber` için)

> **Not:** Aşağıdaki şema taslaktır; kesin alan adları ve kurulum davranışı `D1-saadettinBerber` kapsamında kilitlenecektir.

```toml
[[tool]]
id = "kb"
name = "Knowledge Bank"
repo = "saadettinBerber/knowledge-bank"
branch = "main"
kind = "cargo_bin"
crate_path = "crates/cli"
binary = "kb"
clean_target = true

[[tool]]
id = "notion-page"
name = "Notion Styles CLI"
repo = "saadettinBerber/notion-styles-page"
branch = "main"
kind = "cargo_bin"
binary = "notion-page"
clean_target = true

[[tool]]
id = "clean-skillcraft"
name = "Clean Skillcraft"
repo = "saadettinBerber/clean-skillcraft"
branch = "main"
kind = "cargo_bin"
binary = "clean-skillcraft"
post_install = ["clean-skillcraft", "install"]
clean_target = true

[[tool]]
id = "law-of-demeter"
name = "Law of Demeter"
repo = "saadettinBerber/law-of-demeter"
branch = "main"
kind = "cargo_bin"
crate_path = "crates/cli"
binary = "law-of-demeter"
clean_target = true

[[tool]]
id = "coding-principles"
name = "Coding Principles"
repo = "saadettinBerber/coding-principles"
branch = "main"
kind = "knowledge_repo"
link_subpath = "principles"

[[tool]]
id = "clean-software-concerns"
name = "Clean Software Concerns"
repo = "saadettinBerber/clean-software-concerns"
branch = "main"
kind = "knowledge_repo"

[[tool]]
id = "dsh-bridge"
name = "DSH Bridge"
repo = "saadettinBerber/dsh-bridge"
branch = "main"
kind = "script_tool"
requires = ["node", "dsh"]
```

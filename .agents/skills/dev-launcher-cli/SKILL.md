---
name: dev-launcher-cli
description: >-
  Use this skill when managing tools, catalog entries, external installation
  discovery, or settings in dev-launcher through dev-launcher-cli (without
  opening the desktop app). Covers command syntax, JSON output envelopes, exit
  codes, external detection precedence, and safe verification workflows.
---

# dev-launcher-cli

`dev-launcher-cli`, `dev-launcher` kataloğunu, yerel/harici kurulumları ve uygulama ayarlarını arayüz açmadan yönetmek için etkileşimsiz (non-interactive) CLI aracıdır.

## İkiliyi bulma

Komut `PATH` üzerinde yoksa önce depo içindeki release/debug çıktısını kontrol et:

```sh
which dev-launcher-cli || ls target/release/dev-launcher-cli target/debug/dev-launcher-cli
```

Aşağıdaki örneklerde `dev-launcher-cli` yerine gerekirse `./target/release/dev-launcher-cli` kullan.

## Genel bayraklar ve çıktı sözleşmesi

| Bayrak | Kapsam | Açıklama |
|---|---|---|
| `--json` | Global | `stdout` üzerine yalnızca `schema_version: 1` zarflı JSON yazar; canlı kurulum logları `stderr`'e `[<tool_id>] ...` olarak gider. |
| `--config-dir <PATH>` | Global | `settings.json`, `installed.json`, `user_catalog.json` ve `icons/` dizinini geçici olarak değiştirir. |
| `--sources-dir <PATH>` | Çoğu komut | Klonlanan kaynakların tutulduğu dizini yalnızca bu çalıştırma için geçersiz kılar (`config set` içinde ise `settings.json`'a kalıcı olarak yazılır). |

### JSON zarfı

Başarı:

```json
{
  "schema_version": 1,
  "ok": true,
  "command": "status",
  "data": {}
}
```

Hata:

```json
{
  "schema_version": 1,
  "ok": false,
  "error": {
    "code": "tool_not_found",
    "exit_code": 4,
    "message": "...",
    "hint": "...",
    "details": {}
  }
}
```

### Çıkış kodları

| Kod | Anlam |
|---|---|
| `0` | Başarılı |
| `1` | Çalışma, `git`, I/O, kurulum veya kısmi güncelleme hatası |
| `2` | Geçersiz argüman, doğrulama veya desteklenmeyen işlem hatası |
| `3` | Eksik önkoşul (`git`, `cargo`, `node`, `dsh`, `requires` vb.) |
| `4` | Araç katalogda bulunamadı |

## Harici kurulum algılama önceliği

Bu sırayı bilmek, sistemde zaten kurulu araçları yanlışlıkla yeniden kurmamak veya yanlış bağlamamak için kritiktir:

1. **`installed.json` kaydı:** Araç burada kayıtlıysa yönetilen kurulum sayılır (`up_to_date` / `update_available`).
2. **Manuel yol (`tool_local_paths`):** `--tool-local-path <ID>=<PATH>` tanımlıysa ve yol varsa `external (manual_path)` döner (`auto_discovery` kapalı olsa bile).
3. **Otomatik keşif (`auto_discovery = true`):**
   - `knowledge_repo`: Önce `knowledge-bank/<id>` bağlantısını (yönetilen `sources/` dışını gösteren symlink veya gerçek dizin) kontrol eder, sonra `discovery_dirs` tarar.
   - `cargo_bin` ve `custom_command`: Önce `discovery_dirs` tarar, eşleşme yoksa `binary` adını sistem ikili dizinlerinde arar.
   - `script_tool`: Yalnızca `discovery_dirs` tarar.
4. **`discovery_dirs` davranışı:** Eklenen her dizinin **yalnızca bir alt seviyesinde** `<id>` veya `<repo_slug>` klasör adını arar. İç içe geçmiş klasörleri (ör. `DSH/dsh-ecosystem/dsh-bridge`) bulmak için doğrudan üst ebeveyn dizini (`.../DSH/dsh-ecosystem`) ekle.

## Komut referansı

### 1. İnceleme ve sağlık kontrolü

```sh
dev-launcher-cli doctor [--json]
dev-launcher-cli list [--filter all|installed|missing|updates] [--search <METİN>] [--json]
dev-launcher-cli show <id> [--json]
dev-launcher-cli status [<id>] [--json]
```

- `doctor`, bozuk yapılandırmayı tolere eden tek komuttur (`LoadMode::Tolerant`); önkoşulları, sürümleri ve `load_warnings` alanını gösterir.
- `--filter updates`, uzak commit `SHA` sorgusu yapar (`git ls-remote`).

### 2. Yaşam döngüsü (kurulum / güncelleme / kaldırma)

```sh
dev-launcher-cli install <id> [--no-clean-target] [--json]
dev-launcher-cli update <id> [--no-clean-target] [--json]
dev-launcher-cli update --all [--no-clean-target] [--json]
dev-launcher-cli uninstall <id> [--remove-source] [--json]
```

- `install` ve `update`, `git` kimlik bilgilerini etkileşimsiz kullanır (`GIT_TERMINAL_PROMPT=0` vb.); token/parola saklamaz.
- `update <id>` ve `update --all`, `origin` adresi eşleşen git tabanlı harici araçları yerinde güvenli fast-forward (`git fetch` + `git merge --ff-only`, `cargo clean` ve `installed.json` yazımı olmadan) ile günceller; kirli/farklı dal/çakışma durumunda çıkış kodu `1` (`external_update_blocked`) döner. Git deposu olmayan veya `SystemBinary` harici tespitler `external_skipped` olarak atlanır.
- `uninstall <id>`, yönetilen `sources/` dışındaki harici symlink'lere dokunmaz. `--remove-source` yalnızca yönetilen `sources/<id>` klasörünü siler.

### 3. Katalog yönetimi (`tool`)

Araç türleri (`--kind`): `cargo_bin` (`cargo-bin`), `knowledge_repo` (`knowledge-repo`), `script_tool` (`script-tool`), `custom_command` (`custom-command`).

```sh
# Özel araç ekleme
dev-launcher-cli tool add \
  --id <id> \
  --name "<Ad>" \
  --repo <owner/repo|URL> \
  --kind <kind> \
  [--description "..."] \
  [--branch main] \
  [--crate-path <PATH>] \
  [--binary <NAME>] \
  [--post-install <ARG> ...] \
  [--clean-target true|false] \
  [--link-subpath <PATH>] \
  [--requires <CMD> ...] \
  [--install-command "<CMD>"] \
  [--working-dir <PATH>] \
  [--monogram <XX> | --icon <PATH>] \
  [--json]

# Gömülü (override oluşturur) veya özel araç düzenleme (en az bir alan zorunlu)
dev-launcher-cli tool edit <id> [alan bayrakları | --clear-<alan>] [--json]

# Gömülü araç override'ını varsayılana döndürme (özel araçta çıkış kodu 2)
dev-launcher-cli tool reset <id> [--json]

# Özel aracı silme (gömülü araçta çıkış kodu 2)
dev-launcher-cli tool remove <id> [--remove-source] [--json]
```

- `--post-install` ve `--requires` tekrarlanabilir (`ArgAction::Append`).
- `--monogram`, `--icon` ve `--clear-icon` birbirini dışlar.
- `tool edit` temizleme bayrakları: `--clear-crate-path`, `--clear-binary`, `--clear-post-install`, `--clear-link-subpath`, `--clear-requires`, `--clear-install-command`, `--clear-working-dir`, `--clear-icon`.

### 4. Ayarlar ve harici araç bağlama (`config`)

```sh
dev-launcher-cli config get [--json]

dev-launcher-cli config set \
  [--sources-dir <PATH> | --reset-sources-dir] \
  [--auto-update <id>=true|false ...] \
  [--check-interval <DAKİKA>] \
  [--clean-target true|false] \
  [--auto-discovery true|false] \
  [--add-discovery-dir <PATH> ...] \
  [--remove-discovery-dir <PATH> ...] \
  [--tool-local-path <id>=<PATH> ...] \
  [--clear-tool-local-path <id> ...] \
  [--json]
```

- `--check-interval 0` periyodik otomatik kontrolü kapatır.
- Birden fazla `--auto-update`, `--add-discovery-dir`, `--remove-discovery-dir`, `--tool-local-path` veya `--clear-tool-local-path` aynı komutta verilebilir.
- Varsayılan dizinler:
  - macOS: `~/Library/Application Support/dev-launcher` (`settings.json`, `installed.json`, `user_catalog.json`, `icons/`, `sources/`)
  - Linux: `~/.local/share/dev-launcher/sources` (ayar dosyaları XDG config altında)
  - Windows: `%LOCALAPPDATA%\dev-launcher\sources`

## Önerilen akış: yüklü araçları doğru bağlama

1. Mevcut durumu ve önkoşulları oku (salt okunur):
   ```sh
   dev-launcher-cli doctor --json
   dev-launcher-cli config get --json
   dev-launcher-cli list --json
   ```
2. `missing` görünen araçlar için bilgisayarda gerçekten o depoya ait repo veya ikili var mı kontrol et. Farklı bir repoyu aynı ada eşleme; gerçek repo köklerini belirle (ör. `script_tool` için `<repo>` klasörünün doğrudan üst dizini).
3. Genel tarama için `--add-discovery-dir`, tekil araç istisnası için `--tool-local-path <id>=<path>` kullan:
   ```sh
   dev-launcher-cli config set \
     --auto-discovery true \
     --add-discovery-dir "/yol/proje-koku"
   ```
4. Değişiklikten sonra doğrula:
   ```sh
   dev-launcher-cli config get
   dev-launcher-cli status
   ```
5. `Dev Launcher.app` zaten açıksa güncel `settings.json` ayarlarını yüklemesi için kullanıcıya uygulamayı yeniden açmasını hatırlat.
6. Kullanıcı açıkça istemeden yönetilen `sources/` dışındaki gerçek repo klasörlerini, ikilileri veya symlink'leri değiştirme/silme.

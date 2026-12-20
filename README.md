# dev-launcher

Cross-platform desktop launcher and CLI built with Rust and [`gpui-kit`](https://crates.io/crates/gpui-kit) to discover, install, update, and manage Git-based developer tools, CLIs, and knowledge repositories.

## Download & Install

Grab the latest installer for your platform from [GitHub Releases](https://github.com/saadettinBerber/dev-launcher/releases/latest):

| OS | Architecture | Recommended Installer | How to Install |
|---|---|---|---|
| **macOS** | Apple Silicon, Intel | `Dev-Launcher-*-apple-darwin.dmg` | Open the `.dmg` and drag **Dev Launcher** into `Applications` |
| **Windows** | `x86_64` | `Dev-Launcher-*-x86_64-setup.exe` | Run the per-user installer (adds Start Menu shortcut & uninstaller; no admin required) |
| **Linux** | Ubuntu / Debian (`x86_64`, `aarch64`) | `dev-launcher_*_{amd64,arm64}.deb` | Double-click or run `sudo apt install ./dev-launcher_*.deb` |
| **Linux** | Any distro (`x86_64`, `aarch64`) | `Dev-Launcher-*-{x86_64,aarch64}.AppImage` | Run `chmod +x Dev-Launcher-*.AppImage && ./Dev-Launcher-*.AppImage` |

### First-Run Notes

- **macOS (Gatekeeper):** Release builds are ad-hoc signed. If macOS blocks the first launch, run `xattr -cr "/Applications/Dev Launcher.app"` or open *System Settings → Privacy & Security → Open Anyway*.
- **Windows (SmartScreen):** Release builds are currently unsigned. Click **More info → Run anyway** on the SmartScreen prompt.
- **Linux (`.deb` vs `.AppImage` updates):** `.AppImage` and user-level installs can self-update in place from **Settings → About**. `.deb` installs live in `/usr/bin` (root-owned), so update them by installing the latest `.deb`.

## Features

- **Managed installations:** Installs and updates tools from any accessible Git repository (GitHub, GitLab, Bitbucket, self-hosted; `public` or `private` using your system `git` credentials) into an isolated `sources/` directory, with commit SHA update checks and optional post-build `target/` cleanup.
- **2-tier external tool detection:** Recognizes tools already installed outside `dev-launcher` without touching your existing directories:
  1. Per-tool manual local path override in Settings.
  2. Automatic discovery across well-known paths (`~/.local/share/knowledge-bank`, `~/.cargo/bin`, `PATH`) and user-configured scan directories.
- **Custom catalog editor:** Edit bundled tools or add your own (`cargo_bin`, `knowledge_repo`, `script_tool`, `custom_command`) with custom icons or monograms.
- **Desktop app + headless CLI:** Manage the same workspace from the native GUI (`launcher-app`) or non-interactively from `dev-launcher-cli` (supports `--json`).
- **Self-update:** Checks GitHub Releases with `SHA256SUMS.txt` verification and falls back to building from source when needed.
- **Cross-platform packaging (`xtask`):** Single Rust workspace crate producing release archives, macOS `.app` bundles, and Linux `.desktop` bundles.

## Supported Platforms

| OS | Architecture | Desktop Installers | Self-Update / CLI / Portable Archives |
|---|---|---|---|
| macOS | Apple Silicon (`aarch64-apple-darwin`), Intel (`x86_64-apple-darwin`) | `Dev-Launcher-*-apple-darwin.dmg` | `dev-launcher-app-*.tar.gz` (`.app`), `launcher-app-*.tar.gz`, `dev-launcher-cli-*.tar.gz` |
| Linux | `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` | `dev-launcher_*_{amd64,arm64}.deb`, `Dev-Launcher-*-{x86_64,aarch64}.AppImage` | `dev-launcher-desktop-*.tar.gz` (`.desktop` + PNG icons + install script), `launcher-app-*.tar.gz`, `dev-launcher-cli-*.tar.gz` |
| Windows | `x86_64-pc-windows-msvc` | `Dev-Launcher-*-x86_64-setup.exe` | `dev-launcher-desktop-*.zip` (`.ico` + PowerShell install script), `launcher-app-*.zip`, `dev-launcher-cli-*.zip` |

## Build & Run From Source

Prerequisites: Rust toolchain (Edition 2024) and `git`. On Linux, install the GPUI system libraries listed in [`.github/workflows/release.yml`](.github/workflows/release.yml).

```bash
# Run desktop app
cargo run --locked -p launcher-app

# Run CLI
cargo run --locked -p launcher-cli -- list

# Build release binaries and install Dev Launcher.app on macOS
cargo xtask install-app --build

# Package release archives into dist/
cargo xtask package --build --dist dist
cargo xtask checksums --dir dist
```

## Workspace Structure

- `crates/launcher-platform` — OS paths, prerequisites, symlink helpers, and external installation discovery
- `crates/launcher-catalog` — Bundled `catalog.toml`, `user_catalog.json`, `settings.json`, `installed.json`, and status evaluation
- `crates/launcher-installer` — `LauncherWorkspace`, Git sync, install adapters, live logs, and target cleanup
- `crates/launcher-self-update` — Hybrid GitHub Releases / source-build self-updater
- `crates/launcher-app` — Native `gpui-kit` desktop UI
- `crates/launcher-cli` — Headless `dev-launcher-cli`
- `crates/xtask` — Cross-platform packaging, macOS `.app` bundling, checksums, and tag verification

## Releases

Pushing a version tag matching `Cargo.toml` (for example, `v0.1.0`) triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which builds all 5 targets, generates `SHA256SUMS.txt`, and publishes a GitHub Release.

## License

This project is licensed under the [MIT License](LICENSE).

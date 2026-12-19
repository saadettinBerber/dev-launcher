# dev-launcher

Cross-platform desktop launcher and CLI built with Rust and [`gpui-kit`](https://crates.io/crates/gpui-kit) to discover, install, update, and manage Git-based developer tools, CLIs, and knowledge repositories.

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

| OS | Architecture | Release Artifacts |
|---|---|---|
| macOS | Apple Silicon (`aarch64-apple-darwin`), Intel (`x86_64-apple-darwin`) | `dev-launcher-app-*.tar.gz` (`.app`), `launcher-app-*.tar.gz`, `dev-launcher-cli-*.tar.gz` |
| Linux | `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` | `dev-launcher-desktop-*.tar.gz` (`.desktop` + icon), `launcher-app-*.tar.gz`, `dev-launcher-cli-*.tar.gz` |
| Windows | `x86_64-pc-windows-msvc` | `launcher-app-*.zip`, `dev-launcher-cli-*.zip` |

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

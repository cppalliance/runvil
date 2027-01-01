# Crates

This directory holds the workspace's Rust crates:

- `suite-payload`: `RVSUITE1` offline payload container format, SHA-256 verification, and payload-free stub extraction.
- `suite-engine`: Headless install, upgrade, PATH, launcher, service, and uninstall logic.
- `suite-installer`: Self-contained Runvil Suite offline WebView installer (`tao` + `wry`) and headless `--silent` CLI.
- `build-suite` (`cargo suite`): Stages prebuilt product artifacts into platform installers for Windows, macOS, and Linux.
- `build-xtask` (`cargo xtask tidy`): Structural workspace checks.

The `runvil.org` documentation site is built separately in Python by `site/build.py`.

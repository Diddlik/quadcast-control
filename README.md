# Tauri + Vanilla TS

This template should help get you started developing with Tauri in vanilla HTML, CSS and Typescript.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)

## Release

1. Once, add the repository secrets `TAURI_SIGNING_PRIVATE_KEY` (contents of the private updater key) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The build fails without them.
2. Push a version tag: `git tag v0.2.0 && git push origin v0.2.0`.
3. GitHub Actions (`.github/workflows/release.yml`) builds on Windows and publishes a release with the NSIS installer, the portable EXE (`*_x64-portable.exe`), the `.sig` signature files and `latest.json` for the updater.

The version in the app and the installer comes from the tag (`v0.2.0` becomes `0.2.0`). The workflow writes it into `package.json`, which `tauri.conf.json` reads.

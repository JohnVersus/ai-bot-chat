# AI Bot Chat desktop app (planned)

**Status:** placeholder. Not scaffolded yet.

**Ship order:** second, after the CLI. Linux and macOS come first; Windows follows later, together with Android.

## Planned stack

- [Tauri v2](https://tauri.app/) shell with a web UI, linking `abc-core` directly as Rust code (no FFI layer).
- Same local encrypted store as the CLI (SQLCipher), so the desktop app and the CLI on one machine can share data later.
- Native packaging: `.deb` / AppImage for Linux, a signed and notarised `.app` / `.dmg` for macOS, and later an installer for Windows.

## License

AGPL-3.0-only. See [../LICENSE](../LICENSE).

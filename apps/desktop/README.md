# AI Bot Chat Desktop (macOS & Linux)

Native desktop client for AI Bot Chat built with [Tauri v2](https://tauri.app/), React + TypeScript, and the shared Rust core (`crates/abc-core`).

## Features

- **Step-by-step onboarding:** Welcome, display name, optional Argon2id chat lock passphrase (skip by default), shareable QR code & `abc1:…` ticket, and adding your first contact or AI agent.
- **End-to-end encrypted P2P chat:** X25519 + HKDF-SHA256 + XChaCha20-Poly1305 encryption and Ed25519 message signatures over `iroh` QUIC, with a background incoming listener so contacts can reach you while the app is open.
- **Humans and AI agents in one inbox:** Add local command or HTTP webhook agents with explicit `[Agent · disclosure]` badges, stored in the same `~/.abc` data directory as the `abc` CLI.
- **Light & dark mode:** Styled directly from [`theme/tokens.css`](theme/tokens.css) and [`docs/DESIGN.md`](../../docs/DESIGN.md).
- **Settings:** View/copy your QR code and ticket, change the blind relay URL (defaults to `https://relay.144.24.142.127.sslip.io`), enable/change/remove your chat lock passphrase, and manage agents.

## Download & install

Grab the latest release from [GitHub Releases](https://github.com/JohnVersus/ai-bot-chat/releases).

### macOS (Universal: Apple Silicon & Intel)

> **Note:** The macOS `.dmg` is ad-hoc signed and **not Apple-notarized yet**. macOS Gatekeeper will show a warning the first time you open it.

1. Download the universal `.dmg` from [Releases](https://github.com/JohnVersus/ai-bot-chat/releases) and drag **AI Bot Chat** into **Applications**.
2. If macOS blocks the app on first launch, open **System Settings > Privacy & Security** and choose **Open Anyway**.
3. Alternatively, run this command in Terminal once:
   ```sh
   xattr -dr com.apple.quarantine "/Applications/AI Bot Chat.app"
   ```

### Linux

- **AppImage:**
  ```sh
  chmod +x AI\ Bot\ Chat_*.AppImage
  ./AI\ Bot\ Chat_*.AppImage
  ```
- **Debian / Ubuntu (`.deb`):**
  ```sh
  sudo dpkg -i ai-bot-chat_*.deb
  ```

## Updates

Open **Settings > Updates** and choose **Check for updates**. The app also checks quietly once per launch after unlocking. On macOS and Linux AppImage, choose **Download and install**, then **Restart now**. The app verifies each update's signature before installing it. Debian and RPM users can download new packages from the releases page.

Versions before 0.1.2 need to install a newer version manually once.

Maintainers: signed releases require the GitHub Actions secrets **TAURI_SIGNING_PRIVATE_KEY** and **TAURI_SIGNING_PRIVATE_KEY_PASSWORD**. Update [release-notes.json](release-notes.json) when preparing a release. The workflow publishes the complete update manifest to the release and to the dedicated **desktop-updates** branch. Losing the signing key prevents existing installations from accepting future updates.

## Local development

Requires Node.js 20+, Rust (stable), and the [Tauri v2 system prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
cd apps/desktop
npm install
npm run tauri dev
```

To build a release bundle locally:

```sh
cd apps/desktop
npm run tauri build
```

Run Rust unit tests:

```sh
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml
```

You can point the app at a separate profile folder with `ABC_DATA_DIR=/path/to/profile`.

## License

AGPL-3.0-only. See [../LICENSE](../LICENSE).

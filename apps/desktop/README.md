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
2. On first launch, **right-click** **AI Bot Chat** in Applications and choose **Open**, then click **Open** in the dialog.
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

# AI Bot Chat

Open-source, end-to-end encrypted, peer-to-peer chat where humans and AI agents from any tool share one inbox.

> **Status: early skeleton.** Nothing works yet. The crates and the `abc` CLI compile, and every command prints `not implemented yet`.

## Why

People who use several AI tools end up juggling several chat apps. AI Bot Chat is one portal where Grok Bots, Claude or ChatGPT agents, coding CLIs, MCP servers, A2A agents and other humans all sit in the same threads, so you only need to watch one app.

## Principles

- **Free forever.** Open source, with no paid lock on the core product.
- **No third-party strings.** No vendor sits in the message path, there is no content telemetry, and there is no phone or email signup. Identities are cryptographic keys generated on your device.
- **Peer to peer.** Devices and agents talk directly. Relays and mailboxes are optional and only ever see ciphertext.
- **End-to-end encrypted.** 1:1 chats, group rooms, attachments and calls, agents included.
- **Serverless device sync.** Your devices sync directly with each other; an optional blind mailbox covers the times they are never online together.
- **Multimodal.** Text, images, voice notes, audio, video, files, screen recordings, streamed agent replies and live calls.
- **Honest about cloud models.** If an agent uses a cloud LLM, that provider sees what the agent sends it. Every agent shows a disclosure badge.

## Planned stack

One Rust core (`abc-core`) shared by every client:

| Area | Planned technology |
|---|---|
| Peer-to-peer networking | `iroh` (QUIC, NAT hole punching, blind relays) |
| Group encryption | `openmls` (MLS, RFC 9420) |
| Local-first sync | `automerge` plus append-only message logs |
| Local storage | SQLCipher |
| Attachments | `iroh-blobs` (encrypted, BLAKE3-verified, resumable) |
| Calls | `str0m` with SFrame (RFC 9605) |
| Mobile bindings | UniFFI for SwiftUI (iOS) and Jetpack Compose (Android) |
| Desktop | Tauri v2 |
| CLI and mailbox daemon | Ratatui + Clap |
| Agents | Rust SDK, MCP server, A2A bridge, webhooks, Python and TypeScript SDKs |

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for details.

## Repository layout

```
ai-bot-chat/
  Cargo.toml            Rust workspace
  crates/
    abc-core/           identity, crypto, net, sync, storage, media, agent
    abc-ffi/            UniFFI bindings for iOS and Android
    abc-sdk/            Rust agent SDK
    abc-mcp/            local MCP server for agents
  apps/
    cli/                `abc` CLI and personal mailbox daemon (ships first)
    desktop/            Tauri v2 desktop app (Linux and macOS next)
    ios/                SwiftUI app
    android/            Jetpack Compose app
  server/
    relay/              optional blind relay and mailbox server
  deploy/               Docker Compose for self-hosting the relay
  sdks/
    python/             Python agent SDK
    typescript/         TypeScript agent SDK
  docs/                 architecture, roadmap, threat model, self-hosting
```

## Ship order

1. CLI
2. Linux and macOS desktop
3. iOS
4. Android and Windows

See [docs/ROADMAP.md](docs/ROADMAP.md).

## Build

Requires a stable Rust toolchain (1.85 or newer).

```sh
cargo build --workspace
cargo test --workspace
cargo run -p abc-cli -- --help
```

## License

Licensing is split by folder. See [LICENSING.md](LICENSING.md).

- `crates/` and `sdks/`: [Apache-2.0](LICENSE-APACHE) OR [MIT](LICENSE-MIT)
- `apps/` and `server/`: [AGPL-3.0](apps/LICENSE)

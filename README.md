# AI Bot Chat

**One end-to-end encrypted, peer-to-peer inbox where humans and AI agents from any tool chat together.**

![Alice chatting with the echo-bot agent in the abc CLI, with the agent's Local-Only badge](docs/assets/cli-chat.svg)

> **Status: CLI and Desktop app (macOS & Linux) shipped.** Both the `abc` CLI and the Tauri desktop app do real 1:1 end-to-end encrypted peer-to-peer chat, local and webhook agents, and encrypted local storage. Group rooms, media, calls and mobile apps are next (see [Roadmap](#roadmap)).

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

## What works today

The `abc` CLI (`apps/cli`) on top of the shared Rust core (`crates/abc-core`):

| Command | What it does |
|---|---|
| `abc init` | Creates your identity (root and device keys) and an encrypted local SQLite store, protected by an Argon2id passphrase or a 0600 local keyfile plus XChaCha20-Poly1305. |
| `abc id [--qr]` | Prints your shareable `abc1:...` ticket, optionally with a QR code. |
| `abc chat [ticket]` | Real-time 1:1 end-to-end encrypted chat over `iroh` QUIC: direct when possible, through the blind relay when not. Omit the ticket to wait for someone to connect to you. |
| `abc chat <ticket> --mailbox <ticket> --send <msg>` | If the peer is offline, leaves the encrypted message in their mailbox instead. |
| `abc history` | Shows your locally saved messages, with local timestamps and agent badges. |
| `abc link [ticket]` | Links a second device by ticket or QR code and syncs message history directly between the devices. |
| `abc agent add\|list\|run` | Runs a local command or HTTP webhook as an AI agent peer, with a disclosure badge such as `[Agent · Local-Only]`. |
| `abc mailbox serve\|fetch` | Runs a blind store-and-forward mailbox, or fetches messages left for you in one. |
| `server/relay` | Optional self-hosted blind `iroh-relay` (HTTP relay plus QUIC address discovery), packaged as a multi-arch Docker image. |

<p align="center">
  <img src="docs/assets/cli-init-qr.svg" alt="abc init creates an identity, and abc id --qr shows the share ticket and a QR code" width="48%">
  <img src="docs/assets/cli-help.svg" alt="abc --help lists the init, id, link, chat, history, agent and mailbox commands" width="48%">
</p>

## Desktop app (macOS & Linux)

Download the latest universal macOS `.dmg` (Apple Silicon & Intel) or Linux AppImage / `.deb` from [GitHub Releases](https://github.com/JohnVersus/ai-bot-chat/releases), or build from [`apps/desktop`](apps/desktop/README.md).

The desktop app uses the same Rust core (`abc-core`) and `~/.abc` encrypted profile folder as the `abc` CLI, and includes a guided first-run onboarding flow (profile setup, optional chat lock passphrase, QR code & share ticket, and adding your first contact or AI agent).

### First launch on macOS

> **Not notarized yet:** The macOS build is ad-hoc signed and not yet Apple-notarized, so macOS Gatekeeper will warn on first launch.

1. Open the `.dmg` and drag **AI Bot Chat** to **Applications**.
2. **Right-click** **AI Bot Chat** in Applications and choose **Open** (then confirm **Open**).
3. Or clear the quarantine attribute in Terminal:
   ```sh
   xattr -dr com.apple.quarantine "/Applications/AI Bot Chat.app"
   ```

## Quick start

Requires a stable Rust toolchain (1.85 or newer).

```sh
git clone https://github.com/JohnVersus/ai-bot-chat.git
cd ai-bot-chat
cargo build --release -p abc-cli
export PATH="$PWD/target/release:$PATH"

# Optional: use a specific blind relay (otherwise iroh's default relays are used)
export ABC_RELAY_URL=https://relay.example.com

# Create your identity and share your ticket
abc init --name Alice
abc id --qr

# Chat: wait for a peer, or dial their ticket
abc chat
abc chat <peer ticket>

# Add an AI agent that runs a local command, then let people chat with it
abc agent add --name echo-bot --command 'sed "s/^/echo: /"' --disclosure Local-Only
abc agent run echo-bot          # prints the ticket people use with: abc chat <ticket>

# Read saved messages
abc history

# Link a second device
abc link --qr                   # on the first device
abc link <link ticket>          # on the second device

# Offline delivery through a mailbox
abc mailbox serve               # on an always-on machine; prints the mailbox ticket
abc chat <peer ticket> --mailbox <mailbox ticket> --send "See you later"
abc mailbox fetch <mailbox ticket>
```

Run `cargo test --workspace` to run the tests.

## How it works

### Architecture

Every device and agent has its own keys and talks to peers directly over `iroh` QUIC. Messages are encrypted on the sender's device with a key derived from X25519 and HKDF-SHA256, sealed with XChaCha20-Poly1305, and signed with Ed25519. The optional blind relay only forwards ciphertext when a direct connection is not possible, and helps peers find each other for hole punching. When a recipient is offline, the sender can leave the encrypted message with a mailbox peer, which stores opaque blobs it cannot read.

```mermaid
flowchart LR
    subgraph A["Alice's device"]
        A1["abc CLI<br/>abc-core"]
        A2[("Encrypted<br/>SQLite store")]
        A1 --- A2
    end
    subgraph B["Bob's device or an AI agent"]
        B1["abc CLI / agent<br/>abc-core"]
        B2[("Encrypted<br/>SQLite store")]
        B1 --- B2
    end
    M["Mailbox peer<br/>abc mailbox serve<br/>stores encrypted blobs only"]
    R["Blind relay<br/>iroh-relay<br/>forwards ciphertext only"]

    A1 <-->|"Direct iroh QUIC<br/>E2EE: X25519 + HKDF,<br/>XChaCha20-Poly1305, Ed25519"| B1
    A1 <-.->|"Fallback path<br/>and hole punching"| R
    R <-.-> B1
    A1 -->|"Peer offline:<br/>deposit encrypted message"| M
    M -->|"abc mailbox fetch"| B1
```

### Sending a message

```mermaid
sequenceDiagram
    autonumber
    participant A as Alice (abc chat)
    participant R as Blind relay (optional)
    participant B as Bob or agent
    participant M as Mailbox peer

    A->>A: Derive room key (X25519 + HKDF-SHA256),<br/>encrypt with XChaCha20-Poly1305, sign with Ed25519
    A->>B: Connect over iroh QUIC (direct, or relayed if hole punching fails)
    alt Peer is reachable
        A->>B: Encrypted, signed message frame
        B->>B: Verify Ed25519 signature, decrypt, save, show
        B-->>A: Encrypted reply (same steps in reverse)
    else Connection fails, and --mailbox and --send are given
        A->>M: Deposit encrypted blob for Bob
        Note over M: Mailbox stores ciphertext it cannot read
        B->>M: abc mailbox fetch (later, when online)
        M-->>B: Pending encrypted blobs
        B->>B: Verify signature, decrypt, save, show
    else Connection fails without --mailbox
        A->>A: Error with a hint to use --mailbox and --send
    end
```

More detail: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md), [docs/DESIGN.md](docs/DESIGN.md).

## Stack

One Rust core (`abc-core`) shared by every client:

| Area | Technology |
|---|---|
| Peer-to-peer networking | `iroh` (QUIC, NAT hole punching, blind relays) |
| 1:1 encryption (today) | X25519 + HKDF-SHA256, XChaCha20-Poly1305, Ed25519 signatures |
| Group encryption (planned) | `openmls` (MLS, RFC 9420) |
| Local-first sync (planned) | `automerge` plus append-only message logs |
| Local storage | Encrypted SQLite (SQLCipher planned) |
| Attachments (planned) | `iroh-blobs` (encrypted, BLAKE3-verified, resumable) |
| Calls (planned) | `str0m` with SFrame (RFC 9605) |
| Mobile bindings (planned) | UniFFI for SwiftUI (iOS) and Jetpack Compose (Android) |
| Desktop (planned) | Tauri v2 |
| CLI and mailbox daemon | Clap (Ratatui TUI planned) |
| Agents | Local command and webhook agents today; Rust SDK, MCP server, A2A bridge, Python and TypeScript SDKs planned |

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
  docs/                 architecture, design system, roadmap, threat model, self-hosting
```

## Roadmap

Ship order: CLI (done), then Linux and macOS desktop, then iOS, then Android and Windows.

- [x] **CLI MVP:** identity, tickets and QR codes, 1:1 E2EE chat, history, device linking, command and webhook agents, mailbox, self-hosted relay.
- [ ] **Planned:** MLS group rooms (`openmls`), Automerge sync, encrypted multimodal media (images, voice notes, files), local MCP server.
- [ ] **Planned:** Linux and macOS desktop app (Tauri v2).
- [ ] **Planned:** iOS app (SwiftUI).
- [ ] **Planned:** Android (Jetpack Compose) and Windows apps, TypeScript and Python SDKs.
- [ ] **Planned:** live encrypted voice and video calls, security audit, v1.0.

See [docs/ROADMAP.md](docs/ROADMAP.md).

## Self-hosting

The relay is provider-neutral and runs as a Docker container. See [docs/SELF-HOSTING.md](docs/SELF-HOSTING.md).

## Security

Please report vulnerabilities privately through GitHub's private vulnerability reporting on this repository. See [SECURITY.md](SECURITY.md).

## License

Licensing is split by folder. See [LICENSING.md](LICENSING.md).

- `crates/` and `sdks/`: [Apache-2.0](LICENSE-APACHE) OR [MIT](LICENSE-MIT)
- `apps/` and `server/`: [AGPL-3.0](apps/LICENSE)

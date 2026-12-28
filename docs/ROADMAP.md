# Roadmap

Ship order: **CLI first, then Linux and macOS desktop, then iOS, then Android and Windows.**

The phases below follow that order. They adapt the phase plan in the [architecture and product spec](https://cursor.com/canvas/store-02a61019-d14f-4020-8c5c-0191c028f0b3/9992268b-5efc-4842-a832-a00b10608b87) to it.

## Phase 0: Repository skeleton (done)

- Cargo workspace, crate stubs, `abc` CLI stubs, license split, CI, docs and Docker deployment files.

## Phase 1: CLI MVP (shipped)

- `abc init`: create root + device identity and encrypted local SQLite store (Argon2id passphrase or 0600 local keyfile + XChaCha20-Poly1305).
- `abc id`: print shareable `abc1:...` ticket (and optional ASCII QR code).
- `abc chat [ticket]`: real-time 1:1 P2P chat over `iroh` (direct QUIC with hole punching and blind relay fallback), application-layer E2EE (X25519 + HKDF-SHA256 + XChaCha20-Poly1305) + Ed25519 signatures, local persistence.
- `abc link [ticket]`: ticket / QR-based linking of a second device with append-only history sync.
- `abc agent add|list|run`: local command pipe and HTTP webhook agent peers with explicit disclosure badges.
- `abc mailbox serve|fetch`: blind store-and-forward mailbox for opaque encrypted blobs.
- `server/relay`: embedded `iroh-relay` server with HTTP relay + QUIC address discovery (UDP 7842), multi-arch Docker image.

## Phase 2: MLS groups, Automerge CRDT sync, MCP & multimodal media (next)

- RFC 9420 MLS group rooms via `openmls` (replacing 1:1 X25519 sessions for multi-human + multi-agent rooms).
- Automerge CRDT room metadata (read receipts, reactions, edits) alongside append-only message logs.
- Encrypted multimodal attachments (images, voice notes, files) via `iroh-blobs` with EXIF stripping.
- Local MCP server (`abc-mcp`) over stdio and Streamable HTTP.
- Streamed agent replies over `iroh-gossip`, Ratatui full-screen TUI, and OS keychain integration.

## Phase 3: Linux and macOS desktop

- Tauri v2 desktop app on top of `abc-core`.
- Linux packages first, then a signed and notarised macOS build.

## Phase 4: iOS

- SwiftUI app using `abc-ffi` (UniFFI).
- Content-free APNs wake and local decryption in a Notification Service Extension.

## Phase 5: Android and Windows

- Jetpack Compose app using `abc-ffi`.
- Windows desktop build.
- UnifiedPush / FCM content-free wake on Android.
- TypeScript and Python SDKs, A2A bridge and webhooks.

## Phase 6: Calls and v1.0

- Live peer-to-peer encrypted voice and video calls (`str0m` + SFrame), including voice agents.
- Independent cryptography audit.
- Public v1.0 release.

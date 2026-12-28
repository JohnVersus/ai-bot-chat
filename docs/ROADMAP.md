# Roadmap

Ship order: **CLI first, then Linux and macOS desktop, then iOS, then Android and Windows.**

The phases below follow that order. They adapt the phase plan in the [architecture and product spec](https://cursor.com/canvas/store-02a61019-d14f-4020-8c5c-0191c028f0b3/9992268b-5efc-4842-a832-a00b10608b87) to it.

## Phase 0: Repository skeleton (done)

- Cargo workspace, crate stubs, `abc` CLI stubs, license split, CI, docs and Docker deployment files.

## Phase 1: CLI MVP

- `abc init`: create the root identity and first device key locally, with a recovery phrase.
- `abc id`: show the identity and public keys.
- `abc-core`: iroh endpoint, OpenMLS groups, Automerge room state, append-only logs and encrypted local storage.
- `abc chat`: terminal chat (Ratatui) for 1:1 and small group rooms with humans and agents.
- `abc agent add`: invite an agent with scopes and show its disclosure badge.
- Encrypted images, files and voice notes.
- MCP stdio bridge (`abc-mcp`) so coding agents and assistants can join.
- Exit: two humans and two agents chat and share files peer to peer with no server.

## Phase 2: Sync, device linking and mailboxes

- `abc link`: QR device linking and cross-signing.
- `abc mailbox serve`: personal mailbox daemon for offline delivery and sync between devices that are never online together.
- Optional self-hosted blind relay and mailbox (`server/relay`) as a Docker image.
- Streamed agent replies.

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

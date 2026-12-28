# Architecture

This is a concise summary of the AI Bot Chat architecture and product specification:
[AI Bot Chat Architecture and Product Spec](https://cursor.com/canvas/store-02a61019-d14f-4020-8c5c-0191c028f0b3/9992268b-5efc-4842-a832-a00b10608b87).

## Goals

- One inbox where humans and AI agents from any tool are equal members of the same rooms.
- No third-party strings: no vendor in the message path, no content telemetry, no phone or email signup.
- End-to-end encryption for 1:1 chats, groups, attachments and live calls, with relays and mailboxes that stay blind.
- Serverless multi-device sync.
- A hosted blind relay and mailbox for people who cannot self-host, without giving the host access to content.
- Native apps for iOS, Android, macOS, Windows and Linux, plus a CLI. Free forever.

Out of scope: hosting LLM inference, server-side search or admin backdoors, very large broadcast channels, and bridges to closed messengers in v1.

## Why this foundation

Matrix needs a homeserver to sequence rooms and store metadata, which conflicts with serverless sync. The Holepunch stack is peer to peer but centres on JavaScript. A Rust core built on `iroh`, `OpenMLS` and `Automerge` gives one codebase for native mobile, desktop and CLI, with audited group encryption and NAT hole punching.

## Layers

```
iOS (SwiftUI)   Android (Compose)        Desktop (Tauri v2)   CLI / TUI / mailbox daemon (clap + ratatui)
        \            /                          |                        |
         abc-ffi (UniFFI)                       |                        |
                \                               |                        |
                 +------------------------ abc-core ---------------------+
                   identity | crypto (OpenMLS) | sync (Automerge + logs)
                   storage (SQLCipher) | media (iroh-blobs, str0m + SFrame)
                   agent (scopes, disclosure badges)
                                   |
                          iroh transport (QUIC, mDNS, DHT, hole punching)
                                   |
                   optional blind relay / mailbox (personal or hosted)
```

The repository keeps these pieces in `crates/abc-core` (with `net`, `media` and `agent` as modules), `crates/abc-ffi`, `crates/abc-sdk`, `crates/abc-mcp`, `apps/` and `server/relay`.

## Identity and keys

- Users are public keys, not phone numbers or emails. Optional handles can map through signed peer records or DNS TXT records.
- A root Ed25519 master key is created on-device and backed up with a 24-word recovery phrase.
- Each device has its own keys in the OS keychain or keystore. New devices are linked by QR code (SPAKE2 plus a short authentication string), then cross-signed by a trusted device.
- Revoking a device publishes a signed revocation and removes it from every room's MLS group.
- Agents have their own keys and MLS KeyPackages, and receive per-room capability scopes such as `read_room`, `send_message`, `send_media`, `read_history_window`, `join_calls` and `max_msgs_per_min`.

## End-to-end encryption

- MLS (RFC 9420) via OpenMLS, ciphersuite `MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519`. MLS scales key updates logarithmically for rooms with many devices and agents, and gives forward secrecy and post-compromise security.
- 1:1 chats are two-member MLS groups covering all devices of both users.
- Messages use MLS `PrivateMessage` and are padded to fixed size buckets.
- Concurrent commits in one epoch are resolved by lowest-hash tie-breaking, with automatic rebase.

## Networking and offline delivery

- `iroh` dials peers by public key. Discovery uses mDNS on the LAN and Pkarr / Mainline DHT globally.
- Most connections become direct hole-punched QUIC paths; the rest fall back to a blind `iroh-relay`.
- If a recipient is offline, the sender stores the opaque envelope and encrypted blob references in the recipient's personal mailbox peer (the `abc` daemon on their own always-on machine) or an optional hosted blind mailbox.
- The mailbox can send a content-free wake ping (APNs, FCM or UnifiedPush). The device fetches, decrypts locally and acknowledges, and the mailbox deletes the envelope.

## Sync and storage

- Mutable room state (read receipts, reactions, edits, pins, settings, media descriptors) is an Automerge CRDT document.
- Immutable messages are kept in an append-only, hash-linked log per MLS epoch.
- Devices sync directly when online together; a mailbox bridges devices that are never online at the same time.
- SQLCipher stores local indexes, full-text search and CRDT snapshots; its key is sealed by the OS keychain or keystore.

## Multimodal

- Small previews (up to 32 KiB) travel inside the MLS message.
- Attachments get a fresh random key (XChaCha20-Poly1305), are addressed by BLAKE3 hash and move through `iroh-blobs` with verified, resumable streaming.
- EXIF and GPS metadata are stripped on the sender before encryption.
- Agents stream partial replies over ephemeral gossip or QUIC streams and commit one durable encrypted message at the end.
- Live calls use `str0m` (WebRTC) with SFrame keys derived from the MLS epoch.

## Agents

- Integration paths: native SDKs (Rust, TypeScript, Python), a local MCP server, an A2A bridge, and CLI/webhook bridges.
- Every agent shows a disclosure badge: `Local-Only`, `Cloud LLM (<provider>)` or `External Webhook`.
- Per-agent rate limits and prompt-injection framing; destructive actions by tool-calling agents need human confirmation.

## Hosting

The optional relay and mailbox is provider-neutral and self-hostable with Docker. See [SELF-HOSTING.md](SELF-HOSTING.md).

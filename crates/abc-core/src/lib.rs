//! AI Bot Chat core library.
//!
//! `abc-core` is the shared Rust core behind AI Bot Chat clients.
//!
//! Phase 1 (CLI MVP) implements:
//! - Local cryptographic identity (Ed25519 root + device keys, X25519 E2EE key,
//!   iroh peer key) encrypted at rest with Argon2id + XChaCha20-Poly1305.
//! - Shareable peer tickets and QR-friendly device-link tickets.
//! - Peer-to-peer 1:1 chat over `iroh` (QUIC with hole punching and blind relay
//!   fallback) with application-layer X25519 + HKDF-SHA256 + XChaCha20-Poly1305
//!   end-to-end encryption and Ed25519 message signatures.
//! - Encrypted local SQLite storage with an append-only message log per room.
//! - Device linking and append-only history sync between linked devices.
//! - Agent peer hooks (local command pipe or HTTP webhook) with explicit
//!   disclosure badges.
//! - Minimal blind store-and-forward mailbox protocol for offline peers.
//!
//! MLS group encryption, multimodal attachments and live calls are planned for
//! later phases (see `docs/ROADMAP.md`).

#![forbid(unsafe_code)]

pub mod agent;
pub mod crypto;
pub mod identity;
pub mod media;
pub mod net;
pub mod storage;
pub mod sync;

use thiserror::Error;

/// Version of the AI Bot Chat wire protocol implemented by this build.
pub const PROTOCOL_VERSION: u32 = 1;

/// Returns the crate version string.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Top-level error type for `abc-core`.
#[derive(Debug, Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("identity error: {0}")]
    Identity(String),
    #[error("ticket error: {0}")]
    Ticket(String),
    #[error("network error: {0}")]
    Net(String),
    #[error("agent error: {0}")]
    Agent(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_reported() {
        assert!(!version().is_empty());
    }
}

//! AI Bot Chat core library.
//!
//! `abc-core` is the shared Rust core behind every AI Bot Chat client: the CLI
//! and personal mailbox daemon, the Tauri desktop apps, and (through
//! [`abc-ffi`]) the native iOS and Android apps. It also backs the agent SDK.
//!
//! Design goals from the architecture spec:
//!
//! - Humans and AI agents are first-class, equal members of the same rooms.
//! - No third party sits in the message path: traffic is peer to peer, and any
//!   relay or mailbox only ever sees ciphertext.
//! - End-to-end encryption for 1:1 chats, group rooms, attachments and calls.
//! - Serverless multi-device sync, with an optional blind mailbox for offline
//!   delivery.
//!
//! Planned building blocks (not wired in yet): `iroh` for peer-to-peer QUIC,
//! `openmls` for RFC 9420 group encryption, `automerge` for CRDT state,
//! SQLCipher for local storage, `iroh-blobs` for encrypted attachments and
//! `str0m` with SFrame for calls.
//!
//! Everything here is a stub until the CLI MVP work begins.
//!
//! [`abc-ffi`]: https://github.com/JohnVersus/ai-bot-chat/tree/main/crates/abc-ffi

#![forbid(unsafe_code)]

pub mod agent;
pub mod crypto;
pub mod identity;
pub mod media;
pub mod net;
pub mod storage;
pub mod sync;

/// Version of the AI Bot Chat wire protocol implemented by this build.
///
/// Peers and agents can compare this value to check that they speak the same
/// protocol version.
pub const PROTOCOL_VERSION: u32 = 0;

/// Returns the crate version string.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_reported() {
        assert!(!version().is_empty());
    }
}

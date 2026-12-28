//! `abc-relay`: the optional blind relay and mailbox server.
//!
//! AI Bot Chat works peer to peer without any server. This optional service
//! helps in two cases:
//!
//! - **Relay**: when NAT hole punching fails (roughly 10% of networks), it
//!   forwards end-to-end encrypted QUIC frames between peers.
//! - **Mailbox**: it holds opaque encrypted envelopes and blobs for devices
//!   that are offline, and can send content-free wake pings. Envelopes are
//!   deleted after acknowledgement or after a time-to-live (14 days by
//!   default).
//!
//! The server never holds message keys and cannot read messages, attachments,
//! room names or membership. It can be run by anyone: on a personal VPS, a home
//! server, or as the project's free hosted option. It is provider-neutral and
//! ships as a multi-arch Docker image (see `deploy/`).
//!
//! This is a stub.

#![forbid(unsafe_code)]

fn main() {
    println!("abc-relay: not implemented yet");
}

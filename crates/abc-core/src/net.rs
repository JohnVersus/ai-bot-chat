//! Peer-to-peer networking.
//!
//! Built on `iroh`, which dials peers by public key (`NodeId`) instead of IP
//! address.
//!
//! - Discovery: mDNS on the local network, Pkarr / Mainline DHT globally.
//! - NAT hole punching gives a direct QUIC path in most networks; the rest fall
//!   back to a blind `iroh-relay` that only forwards encrypted QUIC frames.
//! - `iroh-gossip` carries ephemeral traffic such as typing indicators and
//!   streamed agent tokens, which never enter the durable room log.
//! - Offline delivery goes to the recipient's personal mailbox peer or an
//!   optional hosted blind mailbox, which stores only opaque envelopes.

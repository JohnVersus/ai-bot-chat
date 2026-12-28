//! End-to-end encryption.
//!
//! Group encryption uses Messaging Layer Security (MLS, RFC 9420) through
//! OpenMLS, with the mandatory-to-implement ciphersuite
//! `MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519`.
//!
//! - 1:1 chats are modelled as two-member MLS groups spanning every device of
//!   both users.
//! - Every human device and every agent is a leaf in the MLS ratchet tree.
//! - Messages use MLS `PrivateMessage` (encrypted sender and content) and are
//!   padded to fixed power-of-two size buckets before they reach a relay or
//!   mailbox.
//! - Without a central delivery service, concurrent commits in the same epoch
//!   are resolved by deterministic lowest-hash tie-breaking; losing peers
//!   rebase and re-propose.
//! - Removing a member advances the epoch, so the removed peer cannot read
//!   later messages (forward secrecy and post-compromise security).

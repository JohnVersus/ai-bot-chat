//! Serverless multi-device sync.
//!
//! Each device keeps a full local copy of its rooms and works offline.
//!
//! - Mutable room state (read receipts, reactions, edits, pins, settings and
//!   media descriptors) lives in an Automerge CRDT document per room.
//! - Immutable chat messages live in an append-only, hash-linked log per MLS
//!   epoch, which keeps CRDT memory overhead low over years of history.
//! - Devices that are online together exchange Automerge sync messages and
//!   missing log entries directly over iroh QUIC. When their online windows
//!   never overlap, a personal or hosted blind mailbox holds encrypted deltas.

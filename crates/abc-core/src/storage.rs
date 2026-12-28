//! Local encrypted storage.
//!
//! - SQLCipher (AES-256) stores decrypted message indexes, full-text search
//!   (FTS5) and CRDT snapshots on the device.
//! - The database key is sealed by the OS keychain (macOS/iOS), Android
//!   Keystore or Linux Secret Service, and is never written in plaintext.
//! - Encrypted media blobs stay in a content-addressed local cache with
//!   configurable LRU eviction and can be re-fetched from the user's own peers.

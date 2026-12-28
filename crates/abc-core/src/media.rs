//! Multimodal content: attachments, streaming and calls.
//!
//! Every media type follows the same rule: encryption, thumbnailing, waveform
//! extraction and metadata stripping happen on the sender's device before any
//! byte leaves it.
//!
//! - **Inline previews** (up to 32 KiB): BlurHash, tiny WebP thumbnails and
//!   voice-note waveforms travel inside the MLS message.
//! - **Attachments**: each file gets a fresh random key
//!   (XChaCha20-Poly1305); the ciphertext is addressed by its BLAKE3 hash and
//!   transferred with `iroh-blobs` verified, resumable streaming.
//! - **Privacy hygiene**: EXIF/GPS/camera tags are stripped before encryption,
//!   and decoders are sandboxed with strict size limits.
//! - **Calls**: `str0m` (pure-Rust WebRTC) with SFrame (RFC 9605) keys derived
//!   from the room's current MLS epoch.

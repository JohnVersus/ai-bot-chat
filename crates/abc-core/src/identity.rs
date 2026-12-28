//! Identity and keys.
//!
//! Users are identified by cryptographic public keys, never by phone numbers or
//! email addresses.
//!
//! - **Root master key** (Ed25519): generated on-device at onboarding and backed
//!   up with a 24-word recovery phrase. No server ever receives a copy.
//! - **Per-device subkeys**: every phone, laptop and CLI gets its own Ed25519 +
//!   X25519 keys, kept in the OS keychain, Secure Enclave or Android Keystore.
//! - **Cross-signing**: a trusted device vouches for a new device during QR
//!   pairing (SPAKE2 plus a short authentication string).
//! - **Revocation**: revoking a lost device publishes a signed revocation and
//!   triggers an MLS Remove commit in every room.
//! - **Agents**: each agent owns its own Ed25519 identity and MLS KeyPackage.

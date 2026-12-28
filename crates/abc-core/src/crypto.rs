//! Application-layer end-to-end encryption and at-rest encryption.
//!
//! In addition to iroh's QUIC TLS 1.3 transport encryption, every chat message
//! is encrypted at the application layer with XChaCha20-Poly1305 using a shared
//! key derived from X25519 ECDH + HKDF-SHA256, and signed by the sender's
//! Ed25519 device key.
//!
//! Group MLS (RFC 9420 via OpenMLS) is planned for a later phase; this module
//! provides the 1:1 E2EE and encrypted local storage primitives for the CLI MVP.

use argon2::Argon2;
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use hkdf::Hkdf;
use rand::RngCore;
use sha2::Sha256;
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519Secret};

use crate::{Error, Result};

/// Size in bytes of symmetric keys used for XChaCha20-Poly1305.
pub const KEY_LEN: usize = 32;
/// Size in bytes of an XChaCha20-Poly1305 nonce.
pub const NONCE_LEN: usize = 24;
/// Size in bytes of the Argon2id salt.
pub const SALT_LEN: usize = 16;

/// Derives a 32-byte symmetric key from a passphrase and salt using Argon2id.
pub fn derive_key_from_passphrase(
    passphrase: &str,
    salt: &[u8; SALT_LEN],
) -> Result<[u8; KEY_LEN]> {
    let mut out = [0u8; KEY_LEN];
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut out)
        .map_err(|e| Error::Crypto(format!("argon2 key derivation failed: {e}")))?;
    Ok(out)
}

/// Derives a 32-byte shared E2EE key for a 1:1 room using X25519 ECDH + HKDF-SHA256.
pub fn derive_peer_key(
    my_secret: &[u8; 32],
    peer_pub: &[u8; 32],
    room_id: &str,
) -> Result<[u8; KEY_LEN]> {
    let secret = X25519Secret::from(*my_secret);
    let peer = X25519PublicKey::from(*peer_pub);
    let shared = secret.diffie_hellman(&peer);

    let hk = Hkdf::<Sha256>::new(Some(b"ai-bot-chat/e2ee/v1"), shared.as_bytes());
    let mut okm = [0u8; KEY_LEN];
    hk.expand(room_id.as_bytes(), &mut okm)
        .map_err(|e| Error::Crypto(format!("hkdf expand failed: {e}")))?;
    Ok(okm)
}

/// Computes a deterministic 1:1 room ID from two public endpoint ID strings.
pub fn room_id_for_pair(a: &str, b: &str) -> String {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"abc-room-v1:");
    hasher.update(lo.as_bytes());
    hasher.update(b":");
    hasher.update(hi.as_bytes());
    format!("dm-{}", &hasher.finalize().to_hex()[..24])
}

/// Encrypts plaintext with XChaCha20-Poly1305 and associated data aad.
/// Returns (nonce, ciphertext).
pub fn encrypt_aead(
    key: &[u8; KEY_LEN],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<([u8; NONCE_LEN], Vec<u8>)> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|e| Error::Crypto(format!("aead encrypt failed: {e}")))?;
    Ok((nonce_bytes, ciphertext))
}

/// Decrypts ciphertext with XChaCha20-Poly1305 and associated data aad.
pub fn decrypt_aead(
    key: &[u8; KEY_LEN],
    nonce_bytes: &[u8; NONCE_LEN],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let nonce = XNonce::from_slice(nonce_bytes);
    cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|e| Error::Crypto(format!("aead decrypt failed: {e}")))
}

/// Encrypts a blob for local at-rest storage: nonce || ciphertext.
pub fn seal_blob(key: &[u8; KEY_LEN], plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    let (nonce, ct) = encrypt_aead(key, plaintext, aad)?;
    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypts a blob produced by seal_blob.
pub fn open_blob(key: &[u8; KEY_LEN], blob: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    if blob.len() < NONCE_LEN + 16 {
        return Err(Error::Crypto("encrypted blob too short".into()));
    }
    let mut nonce = [0u8; NONCE_LEN];
    nonce.copy_from_slice(&blob[..NONCE_LEN]);
    decrypt_aead(key, &nonce, &blob[NONCE_LEN..], aad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peer_e2ee_roundtrip() {
        let mut a_sec = [0u8; 32];
        let mut b_sec = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut a_sec);
        rand::rngs::OsRng.fill_bytes(&mut b_sec);

        let a_pub = X25519PublicKey::from(&X25519Secret::from(a_sec)).to_bytes();
        let b_pub = X25519PublicKey::from(&X25519Secret::from(b_sec)).to_bytes();

        let room = room_id_for_pair("peer-a", "peer-b");
        assert_eq!(room, room_id_for_pair("peer-b", "peer-a"));

        let k_ab = derive_peer_key(&a_sec, &b_pub, &room).unwrap();
        let k_ba = derive_peer_key(&b_sec, &a_pub, &room).unwrap();
        assert_eq!(k_ab, k_ba);

        let (nonce, ct) = encrypt_aead(&k_ab, b"hello secret", room.as_bytes()).unwrap();
        let pt = decrypt_aead(&k_ba, &nonce, &ct, room.as_bytes()).unwrap();
        assert_eq!(pt, b"hello secret");

        assert!(decrypt_aead(&k_ba, &nonce, &ct, b"wrong-room").is_err());
    }

    #[test]
    fn passphrase_seal_open() {
        let salt = [7u8; SALT_LEN];
        let key = derive_key_from_passphrase("correct horse battery staple", &salt).unwrap();
        let blob = seal_blob(&key, b"sensitive", b"ctx").unwrap();
        assert_eq!(open_blob(&key, &blob, b"ctx").unwrap(), b"sensitive");

        let bad_key = derive_key_from_passphrase("wrong", &salt).unwrap();
        assert!(open_blob(&bad_key, &blob, b"ctx").is_err());
    }
}

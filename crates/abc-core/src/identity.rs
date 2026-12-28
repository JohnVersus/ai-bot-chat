//! Local cryptographic identity, encrypted keyfile, and shareable tickets.
//!
//! Each device holds:
//! - A root Ed25519 keypair (shared across linked devices belonging to the same
//!   human identity).
//! - A per-device Ed25519 signing keypair and device ID.
//! - An iroh SecretKey (peer network identity).
//! - An X25519 static secret key for application-layer E2EE.
//! - A 32-byte local storage encryption key for the SQLite message store.
//!
//! The identity file (identity.enc.json) is encrypted with XChaCha20-Poly1305
//! using a key derived from the user's passphrase via Argon2id (or a local
//! random keyfile fallback when initialized with --no-passphrase).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use iroh::SecretKey as IrohSecretKey;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519Secret};

use crate::crypto::{self, KEY_LEN, SALT_LEN};
use crate::{Error, Result};

const TICKET_PREFIX: &str = "abc1:";
const LINK_PREFIX: &str = "abclink1:";
const IDENTITY_FILE: &str = "identity.enc.json";
const LOCAL_KEY_FILE: &str = "local.key";

/// Full local identity held in memory after unlocking.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Identity {
    pub display_name: String,
    pub device_id: String,
    pub root_secret: [u8; 32],
    pub device_secret: [u8; 32],
    pub iroh_secret: [u8; 32],
    pub e2ee_secret: [u8; 32],
    pub storage_key: [u8; KEY_LEN],
}

#[derive(Debug, Serialize, Deserialize)]
struct EncryptedIdentityFile {
    version: u32,
    kdf: String,
    salt_b64: String,
    ciphertext_b64: String,
}

/// Shareable peer ticket printed by abc id and accepted by abc chat <ticket>.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShareTicket {
    pub endpoint_id: String,
    pub root_pub_hex: String,
    pub device_pub_hex: String,
    pub e2ee_pub_hex: String,
    pub display_name: String,
    pub relay_url: Option<String>,
    #[serde(default)]
    pub direct_addrs: Vec<SocketAddr>,
    #[serde(default)]
    pub is_agent: bool,
    #[serde(default)]
    pub agent_disclosure: Option<String>,
}

/// Short-lived ticket used by abc link to pair a second device and sync history.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LinkTicket {
    pub endpoint_id: String,
    pub root_pub_hex: String,
    pub relay_url: Option<String>,
    #[serde(default)]
    pub direct_addrs: Vec<SocketAddr>,
    pub pairing_secret_hex: String,
}

impl Identity {
    /// Generates a brand-new root and device identity.
    pub fn generate(display_name: impl Into<String>) -> Self {
        let mut root_secret = [0u8; 32];
        let mut device_secret = [0u8; 32];
        let mut iroh_secret = [0u8; 32];
        let mut e2ee_secret = [0u8; 32];
        let mut storage_key = [0u8; KEY_LEN];
        let mut rng = rand::rngs::OsRng;
        rng.fill_bytes(&mut root_secret);
        rng.fill_bytes(&mut device_secret);
        rng.fill_bytes(&mut iroh_secret);
        rng.fill_bytes(&mut e2ee_secret);
        rng.fill_bytes(&mut storage_key);

        Self {
            display_name: display_name.into(),
            device_id: uuid::Uuid::new_v4().to_string(),
            root_secret,
            device_secret,
            iroh_secret,
            e2ee_secret,
            storage_key,
        }
    }

    /// Creates a linked device identity that shares root_secret and display_name
    /// with the primary device while using fresh per-device keys.
    pub fn generate_linked(root_secret: [u8; 32], display_name: impl Into<String>) -> Self {
        let mut id = Self::generate(display_name);
        id.root_secret = root_secret;
        id
    }

    pub fn iroh_secret_key(&self) -> IrohSecretKey {
        IrohSecretKey::from_bytes(&self.iroh_secret)
    }

    pub fn endpoint_id(&self) -> iroh::EndpointId {
        self.iroh_secret_key().public()
    }

    pub fn root_verifying_key(&self) -> VerifyingKey {
        SigningKey::from_bytes(&self.root_secret).verifying_key()
    }

    pub fn device_signing_key(&self) -> SigningKey {
        SigningKey::from_bytes(&self.device_secret)
    }

    pub fn device_verifying_key(&self) -> VerifyingKey {
        self.device_signing_key().verifying_key()
    }

    pub fn e2ee_public_bytes(&self) -> [u8; 32] {
        X25519PublicKey::from(&X25519Secret::from(self.e2ee_secret)).to_bytes()
    }

    /// Signs payload with this device's Ed25519 signing key.
    pub fn sign(&self, payload: &[u8]) -> [u8; 64] {
        self.device_signing_key().sign(payload).to_bytes()
    }

    /// Verifies a signature against a hex-encoded Ed25519 public key.
    pub fn verify_signature(pub_hex: &str, payload: &[u8], sig_bytes: &[u8]) -> Result<()> {
        let pub_raw = hex::decode(pub_hex)
            .map_err(|e| Error::Crypto(format!("invalid public key hex: {e}")))?;
        let pub_arr: [u8; 32] = pub_raw
            .try_into()
            .map_err(|_| Error::Crypto("invalid public key length".into()))?;
        let vk = VerifyingKey::from_bytes(&pub_arr)
            .map_err(|e| Error::Crypto(format!("invalid ed25519 key: {e}")))?;
        let sig_arr: [u8; 64] = sig_bytes
            .try_into()
            .map_err(|_| Error::Crypto("invalid signature length".into()))?;
        let sig = Signature::from_bytes(&sig_arr);
        vk.verify(payload, &sig)
            .map_err(|e| Error::Crypto(format!("signature verification failed: {e}")))
    }

    /// Builds a ShareTicket for this identity.
    pub fn share_ticket(
        &self,
        relay_url: Option<String>,
        direct_addrs: Vec<SocketAddr>,
        is_agent: bool,
        agent_disclosure: Option<String>,
    ) -> ShareTicket {
        ShareTicket {
            endpoint_id: self.endpoint_id().to_string(),
            root_pub_hex: hex::encode(self.root_verifying_key().to_bytes()),
            device_pub_hex: hex::encode(self.device_verifying_key().to_bytes()),
            e2ee_pub_hex: hex::encode(self.e2ee_public_bytes()),
            display_name: self.display_name.clone(),
            relay_url,
            direct_addrs,
            is_agent,
            agent_disclosure,
        }
    }

    /// Saves the encrypted identity to data_dir/identity.enc.json.
    pub fn save(&self, data_dir: &Path, passphrase: Option<&str>) -> Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let mut salt = [0u8; SALT_LEN];
        rand::rngs::OsRng.fill_bytes(&mut salt);

        let (kdf, key) = match passphrase {
            Some(pass) => (
                "argon2id".to_string(),
                crypto::derive_key_from_passphrase(pass, &salt)?,
            ),
            None => {
                let mut local_key = [0u8; KEY_LEN];
                rand::rngs::OsRng.fill_bytes(&mut local_key);
                let key_path = data_dir.join(LOCAL_KEY_FILE);
                std::fs::write(&key_path, hex::encode(local_key))?;
                restrict_permissions(&key_path);
                ("local-keyfile".to_string(), local_key)
            }
        };

        let plaintext = serde_json::to_vec(self)?;
        let blob = crypto::seal_blob(&key, &plaintext, b"abc-identity-v1")?;

        let enc = EncryptedIdentityFile {
            version: 1,
            kdf,
            salt_b64: URL_SAFE_NO_PAD.encode(salt),
            ciphertext_b64: URL_SAFE_NO_PAD.encode(blob),
        };
        let path = data_dir.join(IDENTITY_FILE);
        std::fs::write(&path, serde_json::to_vec_pretty(&enc)?)?;
        restrict_permissions(&path);
        Ok(())
    }

    /// Loads and decrypts the identity from data_dir/identity.enc.json.
    pub fn load(data_dir: &Path, passphrase: Option<&str>) -> Result<Self> {
        let path = data_dir.join(IDENTITY_FILE);
        if !path.exists() {
            return Err(Error::Identity(format!(
                "no identity found in {} (run abc init first)",
                data_dir.display()
            )));
        }
        let raw = std::fs::read(&path)?;
        let enc: EncryptedIdentityFile = serde_json::from_slice(&raw)?;

        let key = match enc.kdf.as_str() {
            "argon2id" => {
                let pass = passphrase.ok_or_else(|| {
                    Error::Identity(
                        "passphrase required to unlock identity (pass --passphrase or set ABC_PASSPHRASE)"
                            .into(),
                    )
                })?;
                let salt_vec = URL_SAFE_NO_PAD
                    .decode(&enc.salt_b64)
                    .map_err(|e| Error::Identity(format!("invalid salt: {e}")))?;
                let salt: [u8; SALT_LEN] = salt_vec
                    .try_into()
                    .map_err(|_| Error::Identity("invalid salt length".into()))?;
                crypto::derive_key_from_passphrase(pass, &salt)?
            }
            "local-keyfile" => {
                let key_hex = std::fs::read_to_string(data_dir.join(LOCAL_KEY_FILE))
                    .map_err(|e| Error::Identity(format!("missing local.key: {e}")))?;
                let bytes = hex::decode(key_hex.trim())
                    .map_err(|e| Error::Identity(format!("invalid local.key: {e}")))?;
                bytes
                    .try_into()
                    .map_err(|_| Error::Identity("invalid local.key length".into()))?
            }
            other => {
                return Err(Error::Identity(format!("unsupported kdf: {other}")));
            }
        };

        let blob = URL_SAFE_NO_PAD
            .decode(&enc.ciphertext_b64)
            .map_err(|e| Error::Identity(format!("invalid ciphertext: {e}")))?;
        let plaintext = crypto::open_blob(&key, &blob, b"abc-identity-v1")?;
        let id: Identity = serde_json::from_slice(&plaintext)?;
        Ok(id)
    }

    /// Returns true if an identity file exists in data_dir.
    pub fn exists(data_dir: &Path) -> bool {
        data_dir.join(IDENTITY_FILE).exists()
    }
}

impl ShareTicket {
    pub fn encode(&self) -> Result<String> {
        let json = serde_json::to_vec(self)?;
        Ok(format!("{TICKET_PREFIX}{}", URL_SAFE_NO_PAD.encode(json)))
    }

    pub fn decode(s: &str) -> Result<Self> {
        let body = s
            .trim()
            .strip_prefix(TICKET_PREFIX)
            .ok_or_else(|| Error::Ticket(format!("ticket must start with {TICKET_PREFIX}")))?;
        let json = URL_SAFE_NO_PAD
            .decode(body)
            .map_err(|e| Error::Ticket(format!("invalid ticket base64: {e}")))?;
        serde_json::from_slice(&json)
            .map_err(|e| Error::Ticket(format!("invalid ticket payload: {e}")))
    }

    pub fn e2ee_pub_bytes(&self) -> Result<[u8; 32]> {
        let raw = hex::decode(&self.e2ee_pub_hex)
            .map_err(|e| Error::Ticket(format!("invalid e2ee_pub_hex: {e}")))?;
        raw.try_into()
            .map_err(|_| Error::Ticket("invalid e2ee_pub length".into()))
    }

    pub fn endpoint_addr(&self) -> Result<iroh::EndpointAddr> {
        let id: iroh::EndpointId = self
            .endpoint_id
            .parse()
            .map_err(|e| Error::Ticket(format!("invalid endpoint_id: {e}")))?;
        let mut addr = iroh::EndpointAddr::new(id);
        if let Some(ref relay) = self.relay_url {
            let url: iroh::RelayUrl = relay
                .parse()
                .map_err(|e| Error::Ticket(format!("invalid relay_url: {e}")))?;
            addr = addr.with_relay_url(url);
        }
        for sock in &self.direct_addrs {
            addr = addr.with_ip_addr(*sock);
        }
        Ok(addr)
    }
}

impl LinkTicket {
    pub fn encode(&self) -> Result<String> {
        let json = serde_json::to_vec(self)?;
        Ok(format!("{LINK_PREFIX}{}", URL_SAFE_NO_PAD.encode(json)))
    }

    pub fn decode(s: &str) -> Result<Self> {
        let body = s
            .trim()
            .strip_prefix(LINK_PREFIX)
            .ok_or_else(|| Error::Ticket(format!("link ticket must start with {LINK_PREFIX}")))?;
        let json = URL_SAFE_NO_PAD
            .decode(body)
            .map_err(|e| Error::Ticket(format!("invalid link ticket base64: {e}")))?;
        serde_json::from_slice(&json)
            .map_err(|e| Error::Ticket(format!("invalid link ticket payload: {e}")))
    }

    pub fn pairing_secret(&self) -> Result<[u8; 32]> {
        let raw = hex::decode(&self.pairing_secret_hex)
            .map_err(|e| Error::Ticket(format!("invalid pairing_secret_hex: {e}")))?;
        raw.try_into()
            .map_err(|_| Error::Ticket("invalid pairing_secret length".into()))
    }

    pub fn endpoint_addr(&self) -> Result<iroh::EndpointAddr> {
        let id: iroh::EndpointId = self
            .endpoint_id
            .parse()
            .map_err(|e| Error::Ticket(format!("invalid endpoint_id: {e}")))?;
        let mut addr = iroh::EndpointAddr::new(id);
        if let Some(ref relay) = self.relay_url {
            let url: iroh::RelayUrl = relay
                .parse()
                .map_err(|e| Error::Ticket(format!("invalid relay_url: {e}")))?;
            addr = addr.with_relay_url(url);
        }
        for sock in &self.direct_addrs {
            addr = addr.with_ip_addr(*sock);
        }
        Ok(addr)
    }
}

/// Returns the default data directory (~/.abc).
pub fn default_data_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".abc")
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_save_load_passphrase_and_local_keyfile() {
        let dir1 = std::env::temp_dir().join(format!("abc-id-test-{}", uuid::Uuid::new_v4()));
        let id = Identity::generate("Alice");
        id.save(&dir1, Some("my-secret-pass")).unwrap();
        let loaded = Identity::load(&dir1, Some("my-secret-pass")).unwrap();
        assert_eq!(loaded.endpoint_id(), id.endpoint_id());
        assert_eq!(loaded.storage_key, id.storage_key);
        assert!(Identity::load(&dir1, Some("wrong")).is_err());
        let _ = std::fs::remove_dir_all(&dir1);

        let dir2 = std::env::temp_dir().join(format!("abc-id-test-{}", uuid::Uuid::new_v4()));
        id.save(&dir2, None).unwrap();
        let loaded2 = Identity::load(&dir2, None).unwrap();
        assert_eq!(loaded2.endpoint_id(), id.endpoint_id());
        let _ = std::fs::remove_dir_all(&dir2);
    }

    #[test]
    fn share_ticket_roundtrip() {
        let id = Identity::generate("Bob");
        let t = id.share_ticket(
            Some("https://relay.example.com".into()),
            vec![],
            false,
            None,
        );
        let encoded = t.encode().unwrap();
        let decoded = ShareTicket::decode(&encoded).unwrap();
        assert_eq!(t, decoded);
    }
}

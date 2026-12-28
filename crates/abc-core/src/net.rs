//! Peer-to-peer networking over iroh (QUIC + hole punching + blind relay).
//!
//! Defines three ALPN protocols:
//! - abc/chat/1: real-time 1:1 E2EE chat (X25519 + XChaCha20-Poly1305 + Ed25519).
//! - abc/link/1: encrypted device linking and append-only history sync.
//! - abc/mailbox/1: blind store-and-forward of encrypted blobs for offline peers.

use iroh::{endpoint::presets, Endpoint, EndpointAddr, RelayMode, RelayUrl};
use iroh_relay::RelayMap;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::crypto::{self, NONCE_LEN};
use crate::identity::{Identity, ShareTicket};
use crate::storage::{MailboxBlob, StoredMessage};
use crate::sync::LinkBundle;
use crate::{Error, Result};

/// ALPN for 1:1 E2EE chat streams.
pub const ALPN_CHAT: &[u8] = b"abc/chat/1";
/// ALPN for device linking and history sync.
pub const ALPN_LINK: &[u8] = b"abc/link/1";
/// ALPN for blind mailbox deposit and fetch.
pub const ALPN_MAILBOX: &[u8] = b"abc/mailbox/1";

const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

/// Wire frames exchanged on an abc/chat/1 bidirectional stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChatFrame {
    Hello {
        ticket: ShareTicket,
    },
    Message {
        msg_id: String,
        room_id: String,
        sender_id: String,
        sender_name: String,
        is_agent: bool,
        agent_disclosure: Option<String>,
        timestamp_ms: i64,
        nonce_hex: String,
        ciphertext_hex: String,
        signature_hex: String,
    },
}

/// Wire frames exchanged on an abc/link/1 stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LinkFrame {
    Request {
        device_id: String,
        proof_blob_hex: String,
    },
    Response {
        bundle_blob_hex: String,
    },
}

/// Wire frames exchanged on an abc/mailbox/1 stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MailboxFrame {
    Deposit {
        blob: MailboxBlob,
    },
    Fetch {
        recipient_id: String,
    },
    AckDelete {
        recipient_id: String,
        msg_ids: Vec<String>,
    },
    Ok,
    Batch {
        items: Vec<MailboxBlob>,
    },
    Err {
        message: String,
    },
}

/// Binds an iroh Endpoint for identity, optionally pointing at a custom
/// relay URL (falls back to iroh's default relays when custom_relay is None).
pub async fn bind_endpoint(
    identity: &Identity,
    custom_relay: Option<&str>,
    alpns: Vec<Vec<u8>>,
) -> Result<Endpoint> {
    let relay_mode = match custom_relay {
        Some(url_str) => {
            let url: RelayUrl = url_str
                .parse()
                .map_err(|e| Error::Net(format!("invalid relay url '{url_str}': {e}")))?;
            RelayMode::Custom(RelayMap::from_iter([url]))
        }
        None => RelayMode::Default,
    };

    let endpoint = Endpoint::builder(presets::N0)
        .secret_key(identity.iroh_secret_key())
        .alpns(alpns)
        .relay_mode(relay_mode)
        .bind()
        .await
        .map_err(|e| Error::Net(format!("failed to bind iroh endpoint: {e}")))?;

    Ok(endpoint)
}

/// Builds a ShareTicket populated with the endpoint's live relay URL and
/// direct socket addresses.
pub fn live_share_ticket(
    identity: &Identity,
    endpoint: &Endpoint,
    is_agent: bool,
    agent_disclosure: Option<String>,
) -> ShareTicket {
    let addr = endpoint.addr();
    let relay_url = addr.relay_urls().next().map(|u| u.to_string());
    let direct_addrs = addr.ip_addrs().copied().collect();
    identity.share_ticket(relay_url, direct_addrs, is_agent, agent_disclosure)
}

/// Writes a length-prefixed JSON frame.
pub async fn write_frame<W, T>(writer: &mut W, frame: &T) -> Result<()>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let data = serde_json::to_vec(frame)?;
    if data.len() > MAX_FRAME_BYTES {
        return Err(Error::Net("frame exceeds max size".into()));
    }
    let len = (data.len() as u32).to_be_bytes();
    writer.write_all(&len).await?;
    writer.write_all(&data).await?;
    writer.flush().await?;
    Ok(())
}

/// Reads a length-prefixed JSON frame, returning Ok(None) on clean EOF.
pub async fn read_frame<R, T>(reader: &mut R) -> Result<Option<T>>
where
    R: AsyncRead + Unpin,
    T: for<'de> Deserialize<'de>,
{
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(Error::Io(e)),
    }
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(Error::Net("incoming frame exceeds max size".into()));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;
    let frame = serde_json::from_slice(&buf)?;
    Ok(Some(frame))
}

/// Builds an app-layer E2EE + signed ChatFrame::Message.
pub fn build_encrypted_message(
    identity: &Identity,
    peer: &ShareTicket,
    body: &str,
    is_agent: bool,
    agent_disclosure: Option<String>,
) -> Result<(ChatFrame, StoredMessage)> {
    let my_id = identity.endpoint_id().to_string();
    let room_id = crypto::room_id_for_pair(&my_id, &peer.endpoint_id);
    let peer_e2ee = peer.e2ee_pub_bytes()?;
    let shared_key = crypto::derive_peer_key(&identity.e2ee_secret, &peer_e2ee, &room_id)?;

    let msg_id = uuid::Uuid::new_v4().to_string();
    let timestamp_ms = chrono::Utc::now().timestamp_millis();
    let aad = format!("{room_id}:{msg_id}:{my_id}:{timestamp_ms}");
    let (nonce, ciphertext) = crypto::encrypt_aead(&shared_key, body.as_bytes(), aad.as_bytes())?;

    let mut sig_input = Vec::with_capacity(aad.len() + NONCE_LEN + ciphertext.len());
    sig_input.extend_from_slice(aad.as_bytes());
    sig_input.extend_from_slice(&nonce);
    sig_input.extend_from_slice(&ciphertext);
    let signature = identity.sign(&sig_input);

    let frame = ChatFrame::Message {
        msg_id: msg_id.clone(),
        room_id: room_id.clone(),
        sender_id: my_id.clone(),
        sender_name: identity.display_name.clone(),
        is_agent,
        agent_disclosure: agent_disclosure.clone(),
        timestamp_ms,
        nonce_hex: hex::encode(nonce),
        ciphertext_hex: hex::encode(ciphertext),
        signature_hex: hex::encode(signature),
    };

    let stored = StoredMessage {
        msg_id,
        room_id,
        sender_id: my_id,
        sender_name: identity.display_name.clone(),
        is_agent,
        agent_disclosure,
        timestamp_ms,
        body: body.to_string(),
    };

    Ok((frame, stored))
}

/// Verifies and decrypts an incoming ChatFrame::Message.
pub fn decrypt_incoming_message(
    identity: &Identity,
    peer: &ShareTicket,
    frame: &ChatFrame,
) -> Result<StoredMessage> {
    let ChatFrame::Message {
        msg_id,
        room_id,
        sender_id,
        sender_name,
        is_agent,
        agent_disclosure,
        timestamp_ms,
        nonce_hex,
        ciphertext_hex,
        signature_hex,
    } = frame
    else {
        return Err(Error::Crypto("expected ChatFrame::Message".into()));
    };

    let nonce_raw =
        hex::decode(nonce_hex).map_err(|e| Error::Crypto(format!("invalid nonce hex: {e}")))?;
    let nonce: [u8; NONCE_LEN] = nonce_raw
        .try_into()
        .map_err(|_| Error::Crypto("invalid nonce length".into()))?;
    let ciphertext = hex::decode(ciphertext_hex)
        .map_err(|e| Error::Crypto(format!("invalid ciphertext hex: {e}")))?;
    let sig_bytes = hex::decode(signature_hex)
        .map_err(|e| Error::Crypto(format!("invalid signature hex: {e}")))?;

    let aad = format!("{room_id}:{msg_id}:{sender_id}:{timestamp_ms}");
    let mut sig_input = Vec::with_capacity(aad.len() + NONCE_LEN + ciphertext.len());
    sig_input.extend_from_slice(aad.as_bytes());
    sig_input.extend_from_slice(&nonce);
    sig_input.extend_from_slice(&ciphertext);
    Identity::verify_signature(&peer.device_pub_hex, &sig_input, &sig_bytes)?;

    let peer_e2ee = peer.e2ee_pub_bytes()?;
    let shared_key = crypto::derive_peer_key(&identity.e2ee_secret, &peer_e2ee, room_id)?;
    let pt = crypto::decrypt_aead(&shared_key, &nonce, &ciphertext, aad.as_bytes())?;
    let body =
        String::from_utf8(pt).map_err(|e| Error::Crypto(format!("message is not utf-8: {e}")))?;

    Ok(StoredMessage {
        msg_id: msg_id.clone(),
        room_id: room_id.clone(),
        sender_id: sender_id.clone(),
        sender_name: sender_name.clone(),
        is_agent: *is_agent,
        agent_disclosure: agent_disclosure.clone(),
        timestamp_ms: *timestamp_ms,
        body,
    })
}

/// Encrypts a LinkBundle with the pairing secret for abc link.
pub fn seal_link_bundle(pairing_secret: &[u8; 32], bundle: &LinkBundle) -> Result<String> {
    let pt = serde_json::to_vec(bundle)?;
    let blob = crypto::seal_blob(pairing_secret, &pt, b"abc-link-bundle-v1")?;
    Ok(hex::encode(blob))
}

/// Decrypts a LinkBundle received during abc link.
pub fn open_link_bundle(pairing_secret: &[u8; 32], hex_blob: &str) -> Result<LinkBundle> {
    let blob = hex::decode(hex_blob)
        .map_err(|e| Error::Crypto(format!("invalid link bundle hex: {e}")))?;
    let pt = crypto::open_blob(pairing_secret, &blob, b"abc-link-bundle-v1")?;
    Ok(serde_json::from_slice(&pt)?)
}

/// Connects to a mailbox peer and deposits an opaque encrypted blob.
pub async fn mailbox_deposit(
    endpoint: &Endpoint,
    mailbox_addr: EndpointAddr,
    blob: MailboxBlob,
) -> Result<()> {
    let conn = endpoint
        .connect(mailbox_addr, ALPN_MAILBOX)
        .await
        .map_err(|e| Error::Net(format!("mailbox connect failed: {e}")))?;
    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| Error::Net(format!("mailbox stream open failed: {e}")))?;
    write_frame(&mut send, &MailboxFrame::Deposit { blob }).await?;
    let res = match read_frame::<_, MailboxFrame>(&mut recv).await? {
        Some(MailboxFrame::Ok) => Ok(()),
        Some(MailboxFrame::Err { message }) => Err(Error::Net(message)),
        other => Err(Error::Net(format!("unexpected mailbox reply: {other:?}"))),
    };
    let _ = send.finish();
    res
}

/// Connects to a mailbox peer, fetches pending blobs for recipient_id, and
/// acknowledges deletion.
pub async fn mailbox_fetch(
    endpoint: &Endpoint,
    mailbox_addr: EndpointAddr,
    recipient_id: &str,
) -> Result<Vec<MailboxBlob>> {
    let conn = endpoint
        .connect(mailbox_addr, ALPN_MAILBOX)
        .await
        .map_err(|e| Error::Net(format!("mailbox connect failed: {e}")))?;
    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| Error::Net(format!("mailbox stream open failed: {e}")))?;
    write_frame(
        &mut send,
        &MailboxFrame::Fetch {
            recipient_id: recipient_id.to_string(),
        },
    )
    .await?;
    let items = match read_frame::<_, MailboxFrame>(&mut recv).await? {
        Some(MailboxFrame::Batch { items }) => items,
        Some(MailboxFrame::Err { message }) => return Err(Error::Net(message)),
        other => return Err(Error::Net(format!("unexpected mailbox reply: {other:?}"))),
    };
    if !items.is_empty() {
        let msg_ids = items.iter().map(|i| i.msg_id.clone()).collect();
        write_frame(
            &mut send,
            &MailboxFrame::AckDelete {
                recipient_id: recipient_id.to_string(),
                msg_ids,
            },
        )
        .await?;
        let _ = read_frame::<_, MailboxFrame>(&mut recv).await?;
    }
    let _ = send.finish();
    Ok(items)
}

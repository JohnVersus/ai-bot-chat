//! Append-only history sync between linked devices.
//!
//! Each device maintains an append-only message log keyed by msg_id. During
//! abc link (and subsequent syncs), devices exchange their message logs and
//! merge them idempotently. Automerge CRDT room metadata is planned for Phase 2.

use serde::{Deserialize, Serialize};

use crate::identity::ShareTicket;
use crate::storage::{Store, StoredMessage};
use crate::Result;

/// Bundle sent from an existing trusted device to a newly linked device.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkBundle {
    pub root_secret: [u8; 32],
    pub display_name: String,
    pub messages: Vec<StoredMessage>,
    pub peers: Vec<ShareTicket>,
}

/// Summary of a history sync merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncStats {
    pub messages_added: usize,
    pub peers_merged: usize,
}

/// Merges incoming messages and peer tickets into store idempotently.
pub fn merge_bundle(
    store: &Store,
    messages: &[StoredMessage],
    peers: &[ShareTicket],
) -> Result<SyncStats> {
    let mut messages_added = 0;
    for msg in messages {
        if store.save_message(msg)? {
            messages_added += 1;
        }
    }
    for peer in peers {
        store.save_peer(peer)?;
    }
    Ok(SyncStats {
        messages_added,
        peers_merged: peers.len(),
    })
}

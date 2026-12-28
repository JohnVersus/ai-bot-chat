//! Encrypted local SQLite storage for messages, peers, agents, and mailbox blobs.
//!
//! Message contents and peer tickets are encrypted at rest with
//! XChaCha20-Poly1305 using the identity's storage_key before being written to
//! SQLite (store.db).

use std::path::Path;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::crypto::{self, KEY_LEN};
use crate::identity::ShareTicket;
use crate::Result;

const DB_FILE: &str = "store.db";

/// A decrypted chat message stored in the append-only room log.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoredMessage {
    pub msg_id: String,
    pub room_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub is_agent: bool,
    pub agent_disclosure: Option<String>,
    pub timestamp_ms: i64,
    pub body: String,
}

/// An opaque encrypted blob held by a personal mailbox for an offline recipient.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MailboxBlob {
    pub msg_id: String,
    pub recipient_id: String,
    pub sender_id: String,
    pub created_at_ms: i64,
    pub payload: Vec<u8>,
}

/// Encrypted local store backed by SQLite.
pub struct Store {
    conn: Connection,
    storage_key: [u8; KEY_LEN],
}

impl Store {
    /// Opens (or creates) data_dir/store.db using storage_key for at-rest encryption.
    pub fn open(data_dir: &Path, storage_key: [u8; KEY_LEN]) -> Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        let path = data_dir.join(DB_FILE);
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS messages (
                msg_id TEXT PRIMARY KEY,
                room_id TEXT NOT NULL,
                timestamp_ms INTEGER NOT NULL,
                blob BLOB NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_messages_room_ts ON messages(room_id, timestamp_ms);
            CREATE TABLE IF NOT EXISTS peers (
                endpoint_id TEXT PRIMARY KEY,
                blob BLOB NOT NULL
            );
            CREATE TABLE IF NOT EXISTS mailbox_blobs (
                msg_id TEXT PRIMARY KEY,
                recipient_id TEXT NOT NULL,
                sender_id TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL,
                payload BLOB NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_mailbox_recipient ON mailbox_blobs(recipient_id, created_at_ms);
            ",
        )?;
        Ok(Self { conn, storage_key })
    }

    /// Appends a message to the local encrypted log (idempotent by msg_id).
    /// Returns true if a new row was inserted.
    pub fn save_message(&self, msg: &StoredMessage) -> Result<bool> {
        let pt = serde_json::to_vec(msg)?;
        let blob = crypto::seal_blob(&self.storage_key, &pt, msg.msg_id.as_bytes())?;
        let changed = self.conn.execute(
            "INSERT OR IGNORE INTO messages (msg_id, room_id, timestamp_ms, blob) VALUES (?1, ?2, ?3, ?4)",
            params![msg.msg_id, msg.room_id, msg.timestamp_ms, blob],
        )?;
        Ok(changed > 0)
    }

    /// Lists all messages in room_id ordered chronologically.
    pub fn list_room_messages(&self, room_id: &str) -> Result<Vec<StoredMessage>> {
        let mut stmt = self.conn.prepare(
            "SELECT msg_id, blob FROM messages WHERE room_id = ?1 ORDER BY timestamp_ms ASC, msg_id ASC",
        )?;
        let rows = stmt.query_map(params![room_id], |row| {
            let msg_id: String = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            Ok((msg_id, blob))
        })?;
        let mut out = Vec::new();
        for item in rows {
            let (msg_id, blob) = item?;
            let pt = crypto::open_blob(&self.storage_key, &blob, msg_id.as_bytes())?;
            out.push(serde_json::from_slice(&pt)?);
        }
        Ok(out)
    }

    /// Lists all messages across all rooms ordered chronologically (for device sync).
    pub fn list_all_messages(&self) -> Result<Vec<StoredMessage>> {
        let mut stmt = self
            .conn
            .prepare("SELECT msg_id, blob FROM messages ORDER BY timestamp_ms ASC, msg_id ASC")?;
        let rows = stmt.query_map([], |row| {
            let msg_id: String = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            Ok((msg_id, blob))
        })?;
        let mut out = Vec::new();
        for item in rows {
            let (msg_id, blob) = item?;
            let pt = crypto::open_blob(&self.storage_key, &blob, msg_id.as_bytes())?;
            out.push(serde_json::from_slice(&pt)?);
        }
        Ok(out)
    }

    /// Saves or updates a known peer's ShareTicket.
    pub fn save_peer(&self, ticket: &ShareTicket) -> Result<()> {
        let pt = serde_json::to_vec(ticket)?;
        let blob = crypto::seal_blob(&self.storage_key, &pt, ticket.endpoint_id.as_bytes())?;
        self.conn.execute(
            "INSERT OR REPLACE INTO peers (endpoint_id, blob) VALUES (?1, ?2)",
            params![ticket.endpoint_id, blob],
        )?;
        Ok(())
    }

    /// Lists all known peer tickets.
    pub fn list_peers(&self) -> Result<Vec<ShareTicket>> {
        let mut stmt = self.conn.prepare("SELECT endpoint_id, blob FROM peers")?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            Ok((id, blob))
        })?;
        let mut out = Vec::new();
        for item in rows {
            let (id, blob) = item?;
            let pt = crypto::open_blob(&self.storage_key, &blob, id.as_bytes())?;
            out.push(serde_json::from_slice(&pt)?);
        }
        Ok(out)
    }

    /// Stores an opaque encrypted mailbox blob for an offline recipient.
    pub fn deposit_mailbox_blob(&self, blob: &MailboxBlob) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO mailbox_blobs (msg_id, recipient_id, sender_id, created_at_ms, payload) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                blob.msg_id,
                blob.recipient_id,
                blob.sender_id,
                blob.created_at_ms,
                blob.payload
            ],
        )?;
        Ok(())
    }

    /// Fetches all pending mailbox blobs for recipient_id.
    pub fn fetch_mailbox_blobs(&self, recipient_id: &str) -> Result<Vec<MailboxBlob>> {
        let mut stmt = self.conn.prepare(
            "SELECT msg_id, recipient_id, sender_id, created_at_ms, payload FROM mailbox_blobs WHERE recipient_id = ?1 ORDER BY created_at_ms ASC",
        )?;
        let rows = stmt.query_map(params![recipient_id], |row| {
            Ok(MailboxBlob {
                msg_id: row.get(0)?,
                recipient_id: row.get(1)?,
                sender_id: row.get(2)?,
                created_at_ms: row.get(3)?,
                payload: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Deletes acknowledged mailbox blobs for recipient_id.
    pub fn delete_mailbox_blobs(&self, recipient_id: &str, msg_ids: &[String]) -> Result<usize> {
        let mut total = 0;
        for id in msg_ids {
            total += self.conn.execute(
                "DELETE FROM mailbox_blobs WHERE recipient_id = ?1 AND msg_id = ?2",
                params![recipient_id, id],
            )?;
        }
        Ok(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_store_roundtrip() {
        let dir = std::env::temp_dir().join(format!("abc-store-test-{}", uuid::Uuid::new_v4()));
        let key = [42u8; KEY_LEN];
        let store = Store::open(&dir, key).unwrap();

        let msg = StoredMessage {
            msg_id: "m1".into(),
            room_id: "r1".into(),
            sender_id: "s1".into(),
            sender_name: "Alice".into(),
            is_agent: false,
            agent_disclosure: None,
            timestamp_ms: 1000,
            body: "top secret message".into(),
        };
        assert!(store.save_message(&msg).unwrap());
        assert!(!store.save_message(&msg).unwrap());

        let list = store.list_room_messages("r1").unwrap();
        assert_eq!(list, vec![msg]);

        let raw_db = std::fs::read(dir.join(DB_FILE)).unwrap();
        assert!(!raw_db.windows(18).any(|w| w == b"top secret message"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

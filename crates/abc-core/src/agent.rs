//! Agents as first-class room members.
//!
//! - Agents join through a short-lived invite that names the peer, the room and
//!   the requested permission scopes.
//! - A signed capability manifest grants per-room scopes such as `read_room`,
//!   `send_message`, `send_media`, `read_history_window`, `join_calls` and
//!   `max_msgs_per_min`.
//! - Every agent carries a disclosure badge: `Local-Only`,
//!   `Cloud LLM (<provider>)` or `External Webhook`. A cloud model provider
//!   sees whatever an agent forwards to it, so this is shown to users plainly.
//! - Peers enforce per-agent rate limits (default 20 messages and 5 blobs per
//!   minute).
//! - Content from other peers handed to an agent is wrapped with sender
//!   identity and untrusted-data framing to limit prompt injection.

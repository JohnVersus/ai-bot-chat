//! Local MCP server for AI Bot Chat.
//!
//! `abc-mcp` will let MCP clients (Claude Code, Cursor, Grok Bots and other
//! assistants) take part in AI Bot Chat rooms through a local
//! [Model Context Protocol] server over stdio or Streamable HTTP.
//!
//! Planned surface:
//!
//! - Rooms exposed as MCP resources.
//! - Tools such as `send_message`, `read_room` and `upload_media`.
//! - Images, audio and files passed as MCP content blocks, encrypted by the
//!   core before they leave the machine.
//! - Messages from other peers wrapped with sender identity and untrusted-data
//!   framing before they are handed to the model.
//!
//! Later, an A2A bridge and a local webhook bridge will sit alongside this
//! crate.
//!
//! [Model Context Protocol]: https://modelcontextprotocol.io/

#![forbid(unsafe_code)]

/// Planned MCP tool names.
/// Returns the wire protocol version of the linked core.
pub fn protocol_version() -> u32 {
    abc_core::PROTOCOL_VERSION
}

pub const TOOLS: [&str; 3] = ["send_message", "read_room", "upload_media"];

#[cfg(test)]
mod tests {
    #[test]
    fn planned_tools_are_listed() {
        assert!(super::TOOLS.contains(&"send_message"));
    }
}

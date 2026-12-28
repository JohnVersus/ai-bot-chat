//! Rust agent SDK for AI Bot Chat.
//!
//! The SDK lets an AI agent embed `abc-core` and join rooms as its own
//! peer-to-peer, end-to-end encrypted member, on equal footing with humans.
//!
//! Planned surface:
//!
//! - Accept an invite and publish the agent's MLS KeyPackage and disclosure
//!   (`Local-Only`, `Cloud LLM (<provider>)` or `External Webhook`).
//! - Read and send text, stream partial replies, and upload or download
//!   encrypted attachments.
//! - Respect the per-room capability scopes granted by the human.
//!
//! The Python and TypeScript SDKs in `sdks/` will wrap this crate.

#![forbid(unsafe_code)]

pub use abc_core;

/// Disclosure an agent declares about where the content it receives is processed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disclosure {
    /// The agent's model runs locally; content does not leave the machine.
    LocalOnly,
    /// The agent forwards content to a cloud model provider.
    CloudLlm,
    /// The agent is reached through an external webhook.
    ExternalWebhook,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disclosures_are_distinct() {
        assert_ne!(Disclosure::LocalOnly, Disclosure::CloudLlm);
    }
}

//! UniFFI bindings for AI Bot Chat.
//!
//! `abc-ffi` will expose `abc-core` to the native mobile apps: SwiftUI on iOS
//! and Jetpack Compose on Android, using [UniFFI] to generate the Swift and
//! Kotlin bindings from this crate.
//!
//! The desktop apps (Tauri) and the CLI link `abc-core` directly and do not
//! need this layer.
//!
//! UniFFI is not added yet; this crate currently only re-exports the core
//! protocol version so the workspace builds.
//!
//! [UniFFI]: https://github.com/mozilla/uniffi-rs

#![forbid(unsafe_code)]

/// Returns the protocol version implemented by the linked core.
pub fn protocol_version() -> u32 {
    abc_core::PROTOCOL_VERSION
}

#[cfg(test)]
mod tests {
    #[test]
    fn reports_core_protocol_version() {
        assert_eq!(super::protocol_version(), abc_core::PROTOCOL_VERSION);
    }
}

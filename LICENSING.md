# Licensing

AI Bot Chat uses different licenses for its reusable libraries and for its applications and server, so the protocol can be adopted widely while hosted or white-labeled versions of the apps and relay stay open.

| Path | License | License files |
|---|---|---|
| `crates/` (abc-core, abc-ffi, abc-sdk, abc-mcp) | Apache-2.0 OR MIT | [`crates/LICENSE-APACHE`](crates/LICENSE-APACHE), [`crates/LICENSE-MIT`](crates/LICENSE-MIT), plus a copy in each crate |
| `sdks/` (python, typescript) | Apache-2.0 OR MIT | [`sdks/LICENSE-APACHE`](sdks/LICENSE-APACHE), [`sdks/LICENSE-MIT`](sdks/LICENSE-MIT), plus a copy in each SDK |
| `apps/` (cli, desktop, ios, android) | AGPL-3.0-only | [`apps/LICENSE`](apps/LICENSE) |
| `server/` (relay) | AGPL-3.0-only | [`server/LICENSE`](server/LICENSE) |
| `deploy/` and documentation | Follow the component they describe; documentation text is available under Apache-2.0 OR MIT | |

## What this means

- **Libraries and SDKs (Apache-2.0 OR MIT).** Anyone, including other agent frameworks and commercial products, can embed the protocol and build agents on it under either license, at their choice.
- **Apps and relay server (AGPL-3.0).** If someone runs a modified version of an app or of the relay/mailbox server as a network service, they must offer the modified source to its users. This keeps hosted versions open.
- **No relicensing agreement.** Contributions are accepted under the license of the folder they touch. There is no contributor license agreement that would allow relicensing the project as closed source.

Each crate also declares its license in its `Cargo.toml` (`license = "Apache-2.0 OR MIT"` or `license = "AGPL-3.0-only"`).

The full license texts are at the repository root: [LICENSE-APACHE](LICENSE-APACHE) and [LICENSE-MIT](LICENSE-MIT). The AGPL-3.0 text is in [apps/LICENSE](apps/LICENSE) and [server/LICENSE](server/LICENSE).

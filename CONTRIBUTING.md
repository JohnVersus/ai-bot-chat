# Contributing

Thanks for your interest in AI Bot Chat. The project is at the skeleton stage, so the design in [`docs/`](docs/) may still change.

## Ground rules

- Keep the **no third-party strings** principle: no vendor in the message path, no content telemetry, no analytics that include message content, and no phone or email signup.
- Relays and mailboxes must stay blind: they only ever handle ciphertext.
- Keep the shared logic in the Rust core so every client behaves the same way.

## Development

Install a stable Rust toolchain (1.85 or newer), then from the repository root:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI runs the same checks on Ubuntu and macOS.

## Pull requests

1. Open an issue first for anything larger than a small fix.
2. Keep changes focused and add tests where it makes sense.
3. Update the docs in `docs/` when behaviour or design changes.

## Licensing of contributions

By contributing, you agree that your contribution is licensed under the license of the folder it changes: Apache-2.0 OR MIT for `crates/` and `sdks/`, and AGPL-3.0 for `apps/` and `server/`. See [LICENSING.md](LICENSING.md).

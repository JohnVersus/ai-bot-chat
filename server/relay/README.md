# abc-relay

Optional blind relay and encrypted mailbox server for AI Bot Chat.

**Status:** stub. The binary prints `abc-relay: not implemented yet`.

- **Relay:** forwards end-to-end encrypted QUIC frames when two peers cannot connect directly.
- **Mailbox:** holds opaque encrypted envelopes and blobs while a recipient's devices are offline, and deletes them after acknowledgement or a time-to-live.

The server never has message keys and cannot read content. It is provider-neutral: run it on any VPS, home server or container host. A Dockerfile for `linux/amd64` and `linux/arm64` is in this folder, and a Compose file is in [`deploy/`](../../deploy/docker-compose.yml). See [docs/SELF-HOSTING.md](../../docs/SELF-HOSTING.md).

## License

AGPL-3.0-only. See [LICENSE](LICENSE).

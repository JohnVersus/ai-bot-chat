# syntax=docker/dockerfile:1

# Multi-stage build for the AI Bot Chat blind relay and mailbox server.
# Builds natively for linux/amd64 and linux/arm64 (for example Oracle Cloud
# Ampere A1). Build from the repository root:
#
#   docker buildx build --platform linux/amd64,linux/arm64 -f server/relay/Dockerfile .
#
# The server is a stub for now; ports and paths below are placeholders.

# ---- Build stage -----------------------------------------------------------
# No --platform pin: each target platform is built in its own (native or
# emulated) stage, so the same file works for amd64 and arm64.
FROM rust:1-bookworm AS builder

WORKDIR /build

# Copy only the workspace manifests and Rust sources the relay needs.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/cli ./apps/cli
COPY server ./server

RUN --mount=type=cache,target=/usr/local/cargo/registry     --mount=type=cache,target=/build/target     cargo build --release --locked -p abc-relay     && cp target/release/abc-relay /abc-relay

# ---- Runtime stage ---------------------------------------------------------
FROM debian:bookworm-slim AS runtime

RUN apt-get update     && apt-get install -y --no-install-recommends ca-certificates     && rm -rf /var/lib/apt/lists/*     && groupadd --system --gid 10001 abc     && useradd --system --uid 10001 --gid abc --home-dir /data --no-create-home --shell /usr/sbin/nologin abc     && mkdir -p /data     && chown abc:abc /data

COPY --from=builder /abc-relay /usr/local/bin/abc-relay

# Mailbox storage for opaque encrypted envelopes and blobs.
VOLUME ["/data"]
ENV ABC_RELAY_DATA_DIR=/data

# Placeholder ports: TCP 443 for the relay's HTTPS/WebSocket endpoint and
# UDP 443 for QUIC. Adjust once the relay protocol is implemented.
EXPOSE 443/tcp 443/udp

USER abc:abc

ENTRYPOINT ["/usr/local/bin/abc-relay"]

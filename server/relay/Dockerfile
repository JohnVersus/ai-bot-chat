# syntax=docker/dockerfile:1

# Multi-stage build for the AI Bot Chat blind relay server (embeds iroh-relay).
# Builds natively for linux/amd64 and linux/arm64 (e.g. Oracle Cloud Ampere A1).
#
#   docker buildx build --platform linux/amd64,linux/arm64 -f server/relay/Dockerfile .

FROM rust:1-bookworm AS builder

RUN apt-get update     && apt-get install -y --no-install-recommends cmake     && rm -rf /var/lib/apt/lists/*

WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/cli ./apps/cli
COPY server ./server

RUN --mount=type=cache,target=/usr/local/cargo/registry     --mount=type=cache,target=/build/target     cargo build --release --locked -p abc-relay     && cp target/release/abc-relay /abc-relay

FROM debian:bookworm-slim AS runtime

RUN apt-get update     && apt-get install -y --no-install-recommends ca-certificates     && rm -rf /var/lib/apt/lists/*     && groupadd --system --gid 10001 abc     && useradd --system --uid 10001 --gid abc --home-dir /data --no-create-home --shell /usr/sbin/nologin abc     && mkdir -p /data     && chown abc:abc /data

COPY --from=builder /abc-relay /usr/local/bin/abc-relay

VOLUME ["/data"]
ENV ABC_RELAY_HTTP_ADDR=0.0.0.0:8080     ABC_RELAY_QUIC_ADDR=0.0.0.0:7842     ABC_RELAY_ENABLE_QUIC=true     RUST_LOG=info

# 8080/tcp: iroh HTTP/WebSocket relay (behind Traefik / reverse proxy on 443/tcp)
# 7842/udp: iroh QUIC address discovery (mapped directly on host)
EXPOSE 8080/tcp 7842/udp

USER abc:abc

ENTRYPOINT ["/usr/local/bin/abc-relay"]

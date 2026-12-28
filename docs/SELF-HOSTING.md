# Self-hosting the relay

AI Bot Chat works peer to peer without any server. The optional `abc-relay` server embeds `iroh-relay` so peers can connect when NAT hole punching fails and discover their external QUIC address. It only ever forwards encrypted frames.

The server is **provider-neutral**: it is a plain Docker container that runs on any Linux host, VPS or container platform. The notes below use an Oracle Cloud VPS with Coolify as one example.

## Ports

| Port | Protocol | Purpose |
|---|---|---|
| 8080 (behind reverse proxy on 443) | TCP | iroh HTTP/WebSocket relay (`/relay`, `/ping`, `/generate_204`) |
| 7842 | UDP | iroh QUIC address discovery (mapped directly on the host) |

## Images

[`server/relay/Dockerfile`](../server/relay/Dockerfile) is a multi-stage build that produces a small Debian slim runtime image running as a non-root user (uid 10001). It builds for `linux/amd64` and `linux/arm64`.

```sh
docker build -f server/relay/Dockerfile -t abc-relay:local .
docker buildx build --platform linux/amd64,linux/arm64 -f server/relay/Dockerfile -t abc-relay:local .
```

## Docker Compose

```sh
docker compose -f deploy/docker-compose.yml up -d --build
docker compose -f deploy/docker-compose.yml logs -f
```

## Oracle Cloud firewall (Security List + iptables)

Both layers must allow the ports:

1. **Oracle Cloud VCN Security List (or NSG):** add ingress rules for `0.0.0.0/0`:
   - TCP `443` (handled by Traefik for HTTPS)
   - UDP `7842` (QUIC address discovery, forwarded directly to `abc-relay`)
2. **Host `iptables`** (Oracle images ship with a catch-all `REJECT` rule):

```sh
sudo iptables -L INPUT -n --line-numbers
# Insert before the REJECT line (replace 6 with the line number of REJECT):
sudo iptables -I INPUT 6 -m state --state NEW -p udp --dport 7842 -j ACCEPT
sudo netfilter-persistent save
```

## Coolify

1. Create a Dockerfile application from `JohnVersus/ai-bot-chat` with Dockerfile location `/server/relay/Dockerfile` and base directory `/`.
2. Set exposed port to `8080` and assign your HTTPS domain (e.g. `https://relay.johnversus.dev`). Traefik terminates HTTPS on TCP 443 and proxies WebSocket/HTTP to container port `8080`.
3. Add a port mapping for UDP QUIC address discovery: `7842:7842/udp`.
4. Add a DNS-only (grey cloud) A record in Cloudflare pointing `relay.johnversus.dev` to the VPS IP.

## Later: Cloudflare-backed mailbox and media

A later option may store offline mailbox envelopes and encrypted media on Cloudflare (Durable Objects + R2). It would be optional and would still only hold ciphertext. The self-hosted Docker relay stays the provider-neutral default.

# Self-hosting the relay and mailbox

AI Bot Chat works peer to peer without any server. The optional `abc-relay` server helps when two peers cannot connect directly (NAT fallback) and holds encrypted envelopes for devices that are offline. It only ever handles ciphertext.

The server is **provider-neutral**: it is a plain Docker container that runs on any Linux host, VPS or container platform. The notes below use an Oracle Cloud VPS as one example.

> **Status:** `abc-relay` is a stub. The ports and settings here are placeholders and may change once the relay protocol is implemented.

## Images

[`server/relay/Dockerfile`](../server/relay/Dockerfile) is a multi-stage build that produces a small Debian slim runtime image running as a non-root user (uid 10001). It builds for `linux/amd64` and `linux/arm64`.

Build from the repository root:

```sh
# Local architecture
docker build -f server/relay/Dockerfile -t abc-relay:local .

# Both architectures (needs buildx; arm64 on an amd64 host uses emulation)
docker buildx build --platform linux/amd64,linux/arm64 -f server/relay/Dockerfile -t abc-relay:local .
```

## Docker Compose

```sh
docker compose -f deploy/docker-compose.yml up -d --build
docker compose -f deploy/docker-compose.yml logs -f
```

[`deploy/docker-compose.yml`](../deploy/docker-compose.yml) publishes:

| Host port | Container port | Protocol | Purpose (placeholder) |
|---|---|---|---|
| 443 | 443 | TCP | Relay HTTPS / WebSocket endpoint |
| 443 | 443 | UDP | QUIC for relayed peer connections |

Mailbox data is kept in the `relay-data` volume mounted at `/data`. The container runs read-only, drops all Linux capabilities and sets `no-new-privileges`.

If port 443 on the host is already used by a reverse proxy, map a different host port, for example `"8443:443/tcp"`. Remember that HTTP reverse proxies do not forward UDP, so the UDP port must be published directly.

## Ports: cloud firewall and host firewall

Both layers must allow the ports. Opening one but not the other is a common reason a relay is unreachable.

### Oracle Cloud security list (or network security group)

In the Oracle Cloud console, open **Networking > Virtual Cloud Networks**, select the VCN of the instance, then its **subnet**, and edit the **Security List** (or the instance's **Network Security Group**). Add ingress rules:

| Source | Protocol | Destination port | Description |
|---|---|---|---|
| 0.0.0.0/0 (and ::/0 if IPv6 is enabled) | TCP | 443 | Relay TCP endpoint |
| 0.0.0.0/0 (and ::/0 if IPv6 is enabled) | UDP | 443 | Relay QUIC endpoint |

Use the ports you actually publish if you changed the mapping.

### Host firewall (iptables)

Oracle's Ubuntu and Oracle Linux images ship with restrictive `iptables` rules that reject incoming traffic other than SSH, even when the security list allows it. Add rules **before** the final `REJECT` rule.

Check the current rules and find the reject line number:

```sh
sudo iptables -L INPUT -n --line-numbers
```

Insert the allow rules (replace `6` with the line number of the `REJECT` rule, or a line just before it):

```sh
sudo iptables -I INPUT 6 -m state --state NEW -p tcp --dport 443 -j ACCEPT
sudo iptables -I INPUT 6 -m state --state NEW -p udp --dport 443 -j ACCEPT
```

Make them persistent:

```sh
# Ubuntu / Debian
sudo apt-get install -y iptables-persistent
sudo netfilter-persistent save

# Oracle Linux
sudo service iptables save   # or: sudo iptables-save | sudo tee /etc/sysconfig/iptables
```

If the host uses `ufw`, `firewalld` or `nftables` instead, open the same TCP and UDP ports there.

Check from another machine:

```sh
nc -vz <server-ip> 443          # TCP
nc -vzu <server-ip> 443         # UDP (not always conclusive)
```

## Coolify

[Coolify](https://coolify.io/) can deploy the relay from this GitHub repository.

1. In Coolify, create a new resource from the `JohnVersus/ai-bot-chat` repository (a GitHub App or deploy key is needed while the repository is private).
2. Choose **Docker Compose** as the build pack and set the Compose file location to `/deploy/docker-compose.yml`. Alternatively, choose **Dockerfile**, set the Dockerfile location to `/server/relay/Dockerfile` and the base directory to `/`, and add the port mappings and the `/data` volume yourself.
3. If you use Coolify's proxy (Traefik), note that it handles HTTP/HTTPS on TCP 80/443 and does not proxy UDP. Either let the Compose port mappings publish the ports directly on the host, or give the relay its own hostname only for the TCP endpoint and publish UDP separately.
4. Enable automatic deploys from the branch if you want updates on every push.
5. Open the ports in the cloud security list and the host firewall as described above.

On an ARM64 server (for example Oracle Cloud Ampere A1), the image builds natively for `linux/arm64`; no extra configuration is needed.

## Later: Cloudflare-backed mailbox and media

A later option may store mailbox envelopes and encrypted media on Cloudflare, using Durable Objects for mailbox state and R2 for encrypted blobs. It would be optional and would still only hold ciphertext. The self-hosted Docker relay stays the provider-neutral default.

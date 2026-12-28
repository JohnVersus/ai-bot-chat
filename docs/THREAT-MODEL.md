# Threat Model

Short summary. The full table is in the [architecture and product spec](https://cursor.com/canvas/store-02a61019-d14f-4020-8c5c-0191c028f0b3/9992268b-5efc-4842-a832-a00b10608b87).

## Assets

Message and attachment content, room names and membership, identity and device keys, and local history.

## Adversaries

| Adversary | Can see or do | Cannot see or do | Main mitigations |
|---|---|---|---|
| Hosted blind relay / mailbox | Peer IP addresses, connection timing, encrypted packet and blob sizes, wake frequency | Message text, attachments, thumbnails, room names, membership keys | MLS `PrivateMessage`, padding to size buckets, per-file random keys, deletion after acknowledgement or TTL |
| Network observer (ISP, Wi-Fi) | QUIC/UDP flows and rough bandwidth | Payloads, sender identity, file hashes | TLS 1.3 inside QUIC; optional relay routing to hide peer IPs from contacts |
| Malicious or compromised agent | Content in rooms it was granted, within its history window | Other rooms, impersonating humans, escalating scopes, reading other epochs after removal | Per-room scopes, rate limits, MLS Remove and epoch rotation, prompt-injection framing |
| Stolen device | If unlocked: local history, acting as that device until revoked | Extracting the offline root key, signing new devices, reading messages after revocation | Hardware-backed keys, biometric lock, remote revocation with MLS epoch advance |
| Malicious media file | Parser exploits, decompression bombs, EXIF GPS leaks | Running code in the core, leaking sender location | EXIF stripping before upload, sandboxed decoders, size limits, MIME sniffing |
| Cloud LLM provider | Everything an agent using that provider forwards to it | Rooms without that agent, rooms with local-only models | Mandatory disclosure badges, consent before sending media to cloud agents |

## Out of scope

- Protecting content from a recipient or agent that the user chose to share it with.
- Hiding that two peers communicate at all from a global network observer.
- Compromised operating systems.

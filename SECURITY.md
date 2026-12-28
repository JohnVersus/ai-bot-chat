# Security Policy

## No third-party strings

AI Bot Chat is designed so that no third party can read your messages:

- Messages, attachments and calls are end-to-end encrypted on the sender's device. Relays and mailboxes only forward or store ciphertext.
- Traffic is peer to peer. A relay is used only when a direct connection fails, and it cannot decrypt what it forwards.
- There is no content telemetry, no analytics on message content, and no phone number or email signup.
- Private keys are generated on the device and kept in the OS keychain or keystore. Recovery phrases never leave the user's control.
- Push notifications carry only an empty wake signal, never message content, sender or metadata.

**Known limit:** if you add an agent that uses a cloud model (for example Grok, Claude, ChatGPT or Gemini), that provider sees whatever the agent sends it. AI Bot Chat shows a disclosure badge for every agent so this is visible.

See [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md) for the full threat model.

## Reporting a vulnerability

Please do **not** open a public issue for security problems.

Report vulnerabilities privately to: **<security contact placeholder: address to be added before the repository is made public>**

Until a contact address is published, use GitHub's private vulnerability reporting on this repository if it is enabled.

Please include:

- A description of the issue and its impact
- Steps to reproduce, or a proof of concept
- The affected component and version or commit

We will acknowledge reports as soon as we can and keep you updated on the fix. Please give us reasonable time to release a fix before disclosing publicly.

## Supported versions

The project has no releases yet. Once releases begin, this section will list which versions receive security fixes.

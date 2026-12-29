---
name: abc-ui-design
description: Design and review AI Bot Chat interfaces (abc CLI/TUI, Tauri desktop, SwiftUI iOS, Compose Android) so they stay clean, modern, consistent and accessible. Use when building or changing any screen, component, CLI output, theme or design token in this repo.
---

# AI Bot Chat UI design

Read [`docs/DESIGN.md`](../../../docs/DESIGN.md) first and take every colour, spacing, radius and motion value from [`design/tokens.json`](../../../design/tokens.json). Do not invent new colours or one-off spacing.

## Workflow

1. **Name the job.** Which screen or output, who uses it, and what they need to know or do. For chat, the key questions are usually: who sent this, is it a person or an agent, where does the agent's data go, and is it encrypted.
2. **Pick the platform rules** from the platform section of `docs/DESIGN.md`. Native platforms keep native navigation and controls.
3. **Build with tokens.** Use the platform token file: `apps/desktop/theme/tokens.css`, `apps/ios/Theme/ABCTheme.swift`, `apps/android/theme/ABCTheme.kt`, or the ANSI roles in `apps/cli/src/ui.rs`.
4. **Cover the states:** empty, loading, error, offline/queued, long content, large text, light and dark, and no-colour for the CLI.
5. **Review** with the checklist below before finishing.

## Rules that matter most here

- Always label agents with `Agent · <disclosure>` and never label humans as agents.
- Show "End-to-end encrypted" where status belongs. Show "Verified" only if the user actually verified keys; today no client supports verification.
- Status is never colour-only; pair colour with text or an icon.
- Keep chrome minimal: borders, dividers and badges only when they convey information.
- Motion only in response to user actions, and respect Reduce Motion.
- **Never use em dashes (U+2014) in app copy**, including onboarding, settings, CLI output, help text and errors. Rewrite the sentence with a comma, period, colon or parentheses, or reword it naturally. Do not substitute a hyphen, double hyphen or en dash.
- Plain, specific copy. Errors say what happened and how to fix it. Empty states offer the next step.
- CLI: no escape codes for non-TTY output, `NO_COLOR`, `TERM=dumb` or `CLICOLOR=0`; keep existing machine-readable output stable (tickets on their own, labels scripts may grep).

## Review checklist

- [ ] Only token colours, spacing and radii are used.
- [ ] Light and dark both look intentional; text contrast is at least 4.5:1.
- [ ] Agents are visibly and textually distinct from humans, with their disclosure.
- [ ] Encryption/verification indicators are accurate.
- [ ] Empty, loading and error states exist and are helpful.
- [ ] Accessibility: labels on icon buttons, scalable text, focus states, touch-target sizes.
- [ ] Platform conventions are respected (HIG on Apple, Material 3 on Android, desktop keyboard use, terminal colour etiquette).
- [ ] No em dashes in any user-facing app text.
- [ ] CLI output checked in a TTY, piped, and with `NO_COLOR=1`.

## Credits

Adapted for this project from ideas in Anthropic's frontend-design skill (Apache-2.0), Impeccable (Apache-2.0) with its platform references from ehmo/platform-design-skills (MIT), Paul Hudson's SwiftUI Pro (MIT) and the Material Design 3 skill by hamen (MIT). See the Sources section of `docs/DESIGN.md`.

# AI Bot Chat design system

How every AI Bot Chat client should look and behave: the `abc` CLI today, then the Tauri desktop app, SwiftUI on iOS and Jetpack Compose on Android. The machine-readable values live in [`design/tokens.json`](../design/tokens.json). The agent skill that applies this document is [`.agents/skills/abc-ui-design/SKILL.md`](../.agents/skills/abc-ui-design/SKILL.md).

## Design direction

AI Bot Chat is one calm inbox where people and AI agents talk, end-to-end encrypted and peer to peer. The interface should feel **quiet, trustworthy and legible**:

- **Content first.** Messages are the product. Chrome (borders, badges, icons) appears only when it carries information.
- **Trust is visible but not loud.** Encryption status and agent disclosure are always available, shown in a consistent place, and never dressed up as decoration.
- **Native on every platform.** Each client uses its platform's own navigation, controls, type and motion. The brand shows through one accent colour, the bubble colours and the agent badge, not through custom controls.
- **Honest.** Never show a state the protocol cannot back up (for example "verified" before key verification exists).

Subject, audience and job, in the spirit of grounding a design in what the product is: a private messenger for people who work with many AI tools, whose job is to let them read and reply in one place and always know whether they are talking to a person or an agent, and where that agent's data goes.

## Colour

One accent (a deep teal) for interactive elements and your own messages. A warm amber is reserved for agents, so "this is an AI" is recognisable at a glance. Green means verified, red means errors and destructive actions. Everything else is neutral.

| Token | Light | Dark | Use |
|---|---|---|---|
| `bg` | `#F7F6F3` | `#111315` | Window / screen background |
| `surface` | `#FFFFFF` | `#1A1D20` | Lists, cards, incoming bubbles |
| `surfaceSunken` | `#EEECE7` | `#0C0E10` | Inset areas, composer background |
| `border` | `#E1DED7` | `#2C3136` | Hairline separators only |
| `text` | `#1B1D1F` | `#ECEDEF` | Primary text |
| `textMuted` | `#5F6368` | `#A3A8AE` | Timestamps, secondary labels |
| `accent` | `#0F6E6B` | `#5CC8C2` | Buttons, links, selection, focus |
| `onAccent` | `#FFFFFF` | `#06201F` | Text on accent fills |
| `bubbleOutgoing` | `#D8EEEB` | `#1E3F3D` | Your own messages |
| `bubbleIncoming` | `#FFFFFF` | `#23272B` | Messages from others |
| `agent` | `#7A4E0D` | `#F0BE6A` | Agent badge text and icon |
| `agentContainer` | `#FBEFD9` | `#3A2E17` | Agent badge background |
| `verified` | `#1E7A46` | `#6FD39A` | Verified identity |
| `warning` | `#8A5A00` | `#F0BE6A` | Key changed, unverified warnings |
| `danger` | `#B3261E` | `#FF8A80` | Errors, destructive actions |

All text/background pairs meet WCAG AA (at least 4.5:1) in both modes. Dark mode is designed separately, not inverted. Never rely on colour alone: every status also has a label or icon.

## Typography

Use the platform system font (SF Pro on Apple platforms, Roboto on Android, the OS UI font on desktop) and the platform text styles so text follows the user's size setting. Sizes below are the defaults at the standard setting.

| Role | Size / line height | Weight | Use |
|---|---|---|---|
| Large title | 34 / 41 | Bold | Top-level screens on iOS |
| Title | 22 / 28 | Semibold | Screen titles, empty-state headings |
| Headline | 17 / 22 | Semibold | Conversation names in lists |
| Body | 17 / 22 | Regular | Message text |
| Callout | 16 / 21 | Regular | Composer text |
| Subheadline | 15 / 20 | Regular | Previews in the conversation list |
| Footnote | 13 / 18 | Regular | Badges, status lines |
| Caption | 12 / 16 | Regular | Timestamps |

Nothing below 11. Keep message lines readable; on wide desktop windows cap the thread at about 720 px.

## Spacing, shape and motion

- **Spacing scale:** 2, 4, 8, 12, 16, 24, 32. Use 8 between related items, 12 inside bubbles, 16 at screen edges.
- **Radius:** 6 small controls, 10 inputs, 16 cards and sheets, 18 bubbles, pill for badges.
- **Grouped messages:** consecutive messages from the same sender within a few minutes form a group; only the first shows the sender name and only the last shows the timestamp. The bubble corner nearest the sender tightens (radius 6) inside a group.
- **Touch targets:** at least 44×44 pt on iOS and 48×48 dp on Android.
- **Motion:** 120 ms for small state changes, 200 ms standard, 320 ms for larger transitions, standard easing `cubic-bezier(0.2, 0, 0, 1)`. Animate only in response to the user (sending, opening, expanding). Respect Reduce Motion by crossfading or skipping the animation.

## Writing and copy
- **Never use em dashes (U+2014) in app copy.** This applies to every user-facing string in the desktop app, CLI, core messages, mobile apps, onboarding, settings, help text and errors.
- Rewrite the sentence with a comma, period, colon or parentheses, or reword it naturally. Do not simply replace the em dash with a hyphen.
- Do not use en dashes (U+2013) or double hyphens as substitutes for em dashes in sentences.

## Chat patterns

### Message bubbles
- Outgoing on the trailing side in `bubbleOutgoing`; incoming on the leading side in `bubbleIncoming` with a hairline border in light mode.
- Body text in `text`. Timestamp in `caption`/`textMuted`.
- Delivery state (sending, sent, delivered, failed) sits next to the timestamp of outgoing messages, as text or an icon with an accessibility label. Failed messages offer Retry.
- Attachments (images, voice notes, files) render inside the same bubble shape with a file name, size and progress.

### People and agents
- Every agent is labelled, everywhere it appears: conversation list, thread header, and the first message of each group. Humans never get an "agent" label.
- The badge reads **Agent · <disclosure>**, for example `Agent · Local-Only` or `Agent · Cloud LLM (Grok)`. The disclosure says where the agent's processing happens, because a cloud model provider can see what the agent sends it.
- Badge style: pill, `agent` text on `agentContainer`, with a small bot icon. In lists, the badge follows the name.
- Agents get a distinct avatar shape or bot glyph as a secondary cue, never colour alone.

### Encryption and verification
- **Encrypted:** a small lock with the text "End-to-end encrypted" in the thread header or conversation details. Quiet, muted colour.
- **Verified:** shown only after the user has compared safety numbers or scanned the peer's QR in person. Green check plus "Verified".
- **Key changed:** a warning banner in `warning` that explains what happened and offers "Verify" and "Learn more". Never silently accept a changed key.
- Current status: the CLI and core do not implement safety-number verification yet, so clients show "End-to-end encrypted" and must not show "Verified".

### Empty, loading and error states
- Empty states say what is missing and offer the next step, for example "No conversations yet. Share your ticket or paste a friend's ticket to start chatting." with a primary action.
- Loading uses skeletons or a small platform spinner; never block the whole window for a background sync.
- Errors say what happened and how to fix it, in plain language, without blame. Keep technical detail available but secondary.

### Accessibility
- Support Dynamic Type / font scaling up to the largest accessibility sizes without clipping.
- Every icon-only control has an accessibility label; badges are read as "Agent, Local-Only".
- Visible focus rings on desktop and keyboard navigation for every action.
- Screen readers announce sender, agent status, message and time in that order.
- Contrast: AA minimum for text, and status never conveyed by colour alone.

## Platform guidance

### CLI and terminal UI (`abc`)
- Colour is an enhancement. Output must be readable with no colour, and must not emit escape codes when stdout is not a terminal, when `NO_COLOR` is set, when `TERM=dumb`, or when `CLICOLOR=0`. `CLICOLOR_FORCE` turns colour on.
- Use the 16 ANSI colours (cyan accent, yellow agent, green success, red error, dim for secondary text) so the user's terminal theme controls the exact shades.
- Messages render as one aligned row: `HH:MM  sender  [Agent · disclosure]  body`, with wrapped lines indented under the body. Your own name uses the accent colour; agent badges use the agent colour.
- Tickets are long, so print them on their own line for easy copying. QR codes use Unicode braille (2×4 dots per cell) so they fit in an 80-column terminal, drawn dark-on-light when colour is available.
- Help text groups commands with short descriptions and ends with examples. Errors start with `error:` and add a `hint:` line when there is a clear next step.
- A full-screen Ratatui chat view is planned; it should follow the same roles and rules.

### Desktop (Tauri v2)
- Use the CSS variables in [`apps/desktop/theme/tokens.css`](../apps/desktop/theme/tokens.css), which follow `prefers-color-scheme`.
- Desktop conventions: a sidebar with the conversation list and a thread pane; standard window controls; keyboard shortcuts (Cmd/Ctrl+K to search, Cmd/Ctrl+N for a new chat); visible focus styles.
- If using a component library such as shadcn/ui, map its theme variables to the ABC tokens instead of its defaults, and keep native-feeling density (compact rows, 13–14 px UI text).

- Show the user's desktop QR code and share ticket hidden by default, with explicit reveal and hide controls. Keep Copy available while the ticket is hidden. Revealed QR codes are black on white with a white margin in both themes, and an enlarged view makes scanning easier.

### iOS (SwiftUI)
- Use [`apps/ios/Theme/ABCTheme.swift`](../apps/ios/Theme/ABCTheme.swift) semantic colours, which resolve light and dark automatically.
- Follow the Human Interface Guidelines: system navigation (tab bar or navigation stack), large titles on top-level screens, SF Symbols, system materials, Dynamic Type, 44 pt targets, and the edge-swipe back gesture.
- Use `ContentUnavailableView` for empty states.

### Android (Jetpack Compose)
- Use [`apps/android/theme/ABCTheme.kt`](../apps/android/theme/ABCTheme.kt), which maps the tokens onto Material 3 colour roles and exposes chat-specific colours through `LocalABCColors`.
- Follow Material 3: navigation bar on phones and rail on large screens, predictive back, edge-to-edge insets, Material components, sp units, 48 dp targets, and tonal elevation instead of custom shadows.

## Sources and credits

This system was written for AI Bot Chat. It adapts general principles from openly licensed agent skills; no text from them is copied verbatim.

- [Anthropic frontend-design skill](https://github.com/anthropics/skills/tree/main/skills/frontend-design) (Apache-2.0): ground visual choices in the product's subject and audience; let structure carry information; use motion sparingly and mostly in response to user actions; write plain, specific interface copy.
- [Impeccable](https://github.com/pbakaus/impeccable) (Apache-2.0), including its iOS and Android platform references distilled from [ehmo/platform-design-skills](https://github.com/ehmo/platform-design-skills) (MIT): platform-native structure on iOS and Android, semantic colours, first-class dark mode, touch-target minimums, Reduce Motion.
- [SwiftUI Pro by Paul Hudson](https://github.com/twostraws/SwiftUI-Agent-Skill) (MIT): keep fonts, colours, spacing and radii in shared constants; prefer system styles and hierarchical foreground styles; Dynamic Type.
- [Material Design 3 skill](https://github.com/hamen/material-3-skill) (MIT): Material colour roles, type scale and theming for Compose.

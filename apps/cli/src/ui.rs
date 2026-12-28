//! Terminal presentation for abc: colours, message rows, tickets, QR codes and errors.
//!
//! Follows docs/DESIGN.md. Colour is only an enhancement: nothing here emits escape
//! codes when the stream is not a terminal, when NO_COLOR is set (non-empty), when
//! TERM=dumb, or when CLICOLOR=0. CLICOLOR_FORCE (non-empty, not "0") forces colour.

use std::io::{IsTerminal, Write};

use abc_core::storage::StoredMessage;
use qrcode::{Color as QrColor, EcLevel, QrCode};

/// Visual role of a piece of text. Mapped to the 16 ANSI colours so the user's
/// terminal theme chooses the exact shades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Interactive or emphasised brand colour (also used for your own name).
    Accent,
    /// Secondary information: timestamps, labels, hints.
    Muted,
    /// Agent badges and agent names.
    Agent,
    /// Success and "end-to-end encrypted" markers.
    Ok,
    /// Problems that need attention but are not failures.
    Warn,
    /// Errors.
    Danger,
    /// Names of other people.
    Strong,
}

impl Role {
    fn sgr(self) -> &'static str {
        match self {
            Role::Accent => "36",
            Role::Muted => "2",
            Role::Agent => "33",
            Role::Ok => "32",
            Role::Warn => "33",
            Role::Danger => "31",
            Role::Strong => "1",
        }
    }
}

/// Decide whether a stream may receive ANSI colour codes.
pub fn color_enabled(is_terminal: bool) -> bool {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    if set("NO_COLOR").is_some() {
        return false;
    }
    if std::env::var_os("TERM").is_some_and(|t| t == "dumb") {
        return false;
    }
    if set("CLICOLOR_FORCE").is_some_and(|v| v != "0") {
        return true;
    }
    if std::env::var_os("CLICOLOR").is_some_and(|v| v == "0") {
        return false;
    }
    is_terminal
}

/// Colour settings for stdout and stderr, resolved once at start-up.
#[derive(Debug, Clone, Copy)]
pub struct Ui {
    pub out_color: bool,
    pub err_color: bool,
    pub out_terminal: bool,
}

impl Ui {
    pub fn detect() -> Self {
        let out_terminal = std::io::stdout().is_terminal();
        Ui {
            out_color: color_enabled(out_terminal),
            err_color: color_enabled(std::io::stderr().is_terminal()),
            out_terminal,
        }
    }

    /// Colour text for stdout.
    pub fn paint(&self, role: Role, text: &str) -> String {
        paint(self.out_color, role, text)
    }

    /// Print a line to stdout.
    pub fn line(&self, text: &str) {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{text}");
    }

    /// A success line with a green tick on colour terminals.
    pub fn success(&self, text: &str) {
        self.line(&format!("{} {text}", self.paint(Role::Ok, "✓")));
    }

    /// A muted status line.
    pub fn status(&self, text: &str) {
        self.line(&self.paint(Role::Muted, text));
    }

    /// "label   value" with the label padded and muted.
    pub fn field(&self, label: &str, value: &str) -> String {
        format!(
            "{}  {value}",
            self.paint(Role::Muted, &format!("{label:<12}"))
        )
    }

    /// Print a labelled block with a long value (a ticket) on its own indented line,
    /// so it is easy to select and copy.
    pub fn ticket_block(&self, label: &str, ticket: &str) {
        self.line(&self.paint(Role::Muted, label));
        self.line(&format!("  {ticket}"));
    }

    /// Print an error and, when known, a hint with the next step.
    pub fn error(&self, err: &abc_core::Error) {
        let mut e = std::io::stderr().lock();
        let label = paint(self.err_color, Role::Danger, "error:");
        let _ = writeln!(e, "{label} {}", clean_error(err));
        if let Some(hint) = hint_for(err) {
            let hint_label = paint(self.err_color, Role::Accent, "hint:");
            let _ = writeln!(e, "{hint_label}  {hint}");
        }
    }
}

pub fn paint(enabled: bool, role: Role, text: &str) -> String {
    if enabled && !text.is_empty() {
        format!("\x1b[{}m{text}\x1b[0m", role.sgr())
    } else {
        text.to_string()
    }
}

/// Human wording for core errors: drop the internal category prefix where the
/// message already explains itself.
fn clean_error(err: &abc_core::Error) -> String {
    let s = err.to_string();
    for prefix in [
        "identity error: ",
        "ticket error: ",
        "network error: ",
        "agent error: ",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    s
}

/// Suggest the next step for common failures.
pub fn hint_for(err: &abc_core::Error) -> Option<&'static str> {
    let s = err.to_string();
    if s.contains("no identity found") {
        Some("create one with 'abc init --name <your name>' (add --data-dir if you use a custom folder)")
    } else if s.contains("identity already exists") {
        Some("use the existing identity, pick another --data-dir, or pass --force to replace it (this deletes the old keys)")
    } else if s.contains("passphrase required") {
        Some("pass --passphrase <passphrase> or set ABC_PASSPHRASE")
    } else if s.contains("ticket must start with") || s.contains("invalid ticket") {
        Some("copy the whole ticket from 'abc id' on the other side; it starts with abc1:")
    } else if s.contains("link ticket must start with") || s.contains("invalid link ticket") {
        Some("copy the whole link ticket shown by 'abc link' on your trusted device; it starts with abclink1:")
    } else if s.contains("could not connect to peer") {
        Some("make sure the peer is running 'abc chat' or 'abc agent run', or send offline with --mailbox <ticket> --send <message>")
    } else if s.contains("not found") && s.contains("agent") {
        Some("list configured agents with 'abc agent list'")
    } else if s.contains("specify either --command") {
        Some("example: abc agent add --name echo-bot --command cat --disclosure Local-Only")
    } else {
        None
    }
}

/// Width of a string in terminal columns (combining marks count 0, wide glyphs 2).
pub fn display_width(s: &str) -> usize {
    s.chars().map(char_width).sum()
}

fn char_width(c: char) -> usize {
    let u = c as u32;
    if u < 0x20 || (0x7f..0xa0).contains(&u) {
        return 0;
    }
    // Combining marks and zero-width characters.
    if (0x300..0x370).contains(&u) || (0x200b..0x2010).contains(&u) || u == 0xfe0f || u == 0xfe0e {
        return 0;
    }
    let wide = (0x1100..=0x115f).contains(&u)
        || (0x2e80..=0xa4cf).contains(&u)
        || (0xac00..=0xd7a3).contains(&u)
        || (0xf900..=0xfaff).contains(&u)
        || (0xfe30..=0xfe4f).contains(&u)
        || (0xff00..=0xff60).contains(&u)
        || (0xffe0..=0xffe6).contains(&u)
        || (0x1f300..=0x1faff).contains(&u)
        || (0x20000..=0x3fffd).contains(&u);
    if wide {
        2
    } else {
        1
    }
}

/// Terminal width in columns, if it can be discovered without unsafe code.
pub fn terminal_columns() -> Option<usize> {
    if let Some(cols) = std::env::var("COLUMNS")
        .ok()
        .and_then(|c| c.trim().parse::<usize>().ok())
        .filter(|c| *c > 0)
    {
        return Some(cols);
    }
    let out = std::process::Command::new("stty")
        .arg("size")
        .stdin(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .nth(1)?
        .parse::<usize>()
        .ok()
        .filter(|c| *c > 0)
}

const NAME_COL: usize = 14;

fn local_time(ms: i64, fmt: &str) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|dt| dt.with_timezone(&chrono::Local).format(fmt).to_string())
        .unwrap_or_else(|| "--:--".into())
}

fn local_day(ms: i64) -> Option<chrono::NaiveDate> {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|dt| dt.with_timezone(&chrono::Local).date_naive())
}

/// Badge text for an agent, e.g. "[Agent · Local-Only]".
pub fn agent_badge(disclosure: Option<&str>) -> String {
    match disclosure.map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => format!("[Agent · {d}]"),
        None => "[Agent]".to_string(),
    }
}

/// Render one message as an aligned row, wrapping long bodies under the text column:
///
///     11:53  John            hello there
///     11:53  echo-bot        [Agent · Local-Only]  echo:hello there
pub fn format_message(
    ui: &Ui,
    msg: &StoredMessage,
    me: Option<&str>,
    width: Option<usize>,
) -> String {
    let time = local_time(msg.timestamp_ms, "%H:%M");
    let mine = me.is_some_and(|m| m == msg.sender_id);
    let name_role = if msg.is_agent {
        Role::Agent
    } else if mine {
        Role::Accent
    } else {
        Role::Strong
    };

    let name = msg.sender_name.replace(['\n', '\r'], " ");
    let name_w = display_width(&name);
    let mut head = format!("{}  ", ui.paint(Role::Muted, &time));
    let mut col = 7;
    if name_w <= NAME_COL {
        head.push_str(&ui.paint(name_role, &name));
        head.push_str(&" ".repeat(NAME_COL - name_w + 2));
        col += NAME_COL + 2;
    } else {
        head.push_str(&ui.paint(name_role, &name));
        head.push_str("  ");
        col += name_w + 2;
    }
    if msg.is_agent {
        let badge = agent_badge(msg.agent_disclosure.as_deref());
        col += display_width(&badge) + 2;
        head.push_str(&ui.paint(Role::Agent, &badge));
        head.push_str("  ");
    }

    let body = msg.body.trim_end_matches(['\n', '\r']);
    let avail = width.map(|w| w.saturating_sub(col).max(8));
    let mut lines = Vec::new();
    for raw in body.split('\n') {
        let raw = raw.trim_end_matches('\r');
        match avail {
            Some(a) => lines.extend(wrap(raw, a)),
            None => lines.push(raw.to_string()),
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    let indent = " ".repeat(col);
    let mut out = head;
    for (i, l) in lines.iter().enumerate() {
        if i > 0 {
            out.push('\n');
            out.push_str(&indent);
        }
        out.push_str(l);
    }
    out
}

/// Greedy word wrap by display width; words longer than width are split.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0;
    for word in text.split(' ') {
        let ww = display_width(word);
        if cur_w > 0 && cur_w + 1 + ww > width {
            lines.push(std::mem::take(&mut cur));
            cur_w = 0;
        }
        if ww > width {
            for c in word.chars() {
                let cw = char_width(c);
                if cur_w + cw > width && cur_w > 0 {
                    lines.push(std::mem::take(&mut cur));
                    cur_w = 0;
                }
                cur.push(c);
                cur_w += cw;
            }
            continue;
        }
        if cur_w > 0 {
            cur.push(' ');
            cur_w += 1;
        }
        cur.push_str(word);
        cur_w += ww;
    }
    lines.push(cur);
    lines
}

/// Prints messages in order, adding a muted day heading when the date changes
/// and the history is not all from today.
pub struct MessagePrinter {
    last_day: Option<chrono::NaiveDate>,
    show_days: bool,
    me: Option<String>,
    width: Option<usize>,
}

impl MessagePrinter {
    pub fn new(ui: &Ui, me: Option<String>, msgs: &[StoredMessage]) -> Self {
        let today = chrono::Local::now().date_naive();
        let show_days = msgs
            .iter()
            .filter_map(|m| local_day(m.timestamp_ms))
            .any(|d| d != today);
        MessagePrinter {
            last_day: None,
            show_days,
            me,
            width: if ui.out_terminal {
                terminal_columns()
            } else {
                None
            },
        }
    }

    /// For live chats: never print day headings, wrap only on terminals.
    pub fn live(ui: &Ui, me: Option<String>) -> Self {
        MessagePrinter {
            last_day: None,
            show_days: false,
            me,
            width: if ui.out_terminal {
                terminal_columns()
            } else {
                None
            },
        }
    }

    pub fn print(&mut self, ui: &Ui, msg: &StoredMessage) {
        if self.show_days {
            if let Some(day) = local_day(msg.timestamp_ms) {
                if self.last_day != Some(day) {
                    let today = chrono::Local::now().date_naive();
                    let label = if day == today {
                        format!("Today · {}", day.format("%-d %b %Y"))
                    } else {
                        day.format("%a · %-d %b %Y").to_string()
                    };
                    if self.last_day.is_some() {
                        ui.line("");
                    }
                    ui.line(&ui.paint(Role::Muted, &format!("── {label} ──")));
                    self.last_day = Some(day);
                }
            }
        }
        ui.line(&format_message(ui, msg, self.me.as_deref(), self.width));
    }
}

/// Render a QR code with Unicode braille (2x4 dots per cell), which is about half
/// the width of half-block rendering and fits an 80-column terminal.
///
/// With colour, the code is drawn dark-on-light (black dots on white) so it scans
/// whatever the terminal theme is. Without colour, dots mark the light modules,
/// which suits the common dark terminal background.
pub fn qr_braille(data: &str, color: bool) -> Option<String> {
    let code = QrCode::with_error_correction_level(data.as_bytes(), EcLevel::L).ok()?;
    let w = code.width();
    let modules = code.to_colors();
    let quiet = 2usize;
    let size = w + quiet * 2;
    // Dark module? Outside the code is the light quiet zone.
    let dark = |x: usize, y: usize| -> bool {
        if x < quiet || y < quiet || x >= w + quiet || y >= w + quiet {
            return false;
        }
        modules[(y - quiet) * w + (x - quiet)] == QrColor::Dark
    };
    // Braille dot bit for (column 0..2, row 0..4).
    const BITS: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
    let mut out = String::new();
    let mut y = 0;
    while y < size {
        let mut line = String::new();
        let mut x = 0;
        while x < size {
            let mut bits = 0u8;
            for (dx, col) in BITS.iter().enumerate() {
                for (dy, bit) in col.iter().enumerate() {
                    let (px, py) = (x + dx, y + dy);
                    let is_dark = px < size && py < size && dark(px, py);
                    // Colour: dots = dark modules. No colour: dots = light modules.
                    let dot = if color { is_dark } else { !is_dark };
                    if dot {
                        bits |= bit;
                    }
                }
            }
            line.push(char::from_u32(0x2800 + bits as u32).unwrap_or(' '));
            x += 2;
        }
        if color {
            out.push_str("\x1b[30;47m");
            out.push_str(&line);
            out.push_str("\x1b[0m");
        } else {
            out.push_str(line.trim_end());
        }
        out.push('\n');
        y += 4;
    }
    Some(out)
}

/// Width in columns of the braille QR for data, if it can be encoded.
pub fn qr_width(data: &str) -> Option<usize> {
    let code = QrCode::with_error_correction_level(data.as_bytes(), EcLevel::L).ok()?;
    Some((code.width() + 4).div_ceil(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(name: &str, body: &str, agent: bool) -> StoredMessage {
        StoredMessage {
            msg_id: "m1".into(),
            room_id: "r1".into(),
            sender_id: "sender".into(),
            sender_name: name.into(),
            is_agent: agent,
            agent_disclosure: agent.then(|| "Local-Only".to_string()),
            timestamp_ms: 1_767_000_000_000,
            body: body.into(),
        }
    }

    fn plain() -> Ui {
        Ui {
            out_color: false,
            err_color: false,
            out_terminal: false,
        }
    }

    #[test]
    fn message_rows_align_and_badge_agents() {
        let ui = plain();
        let human = format_message(&ui, &msg("John", "hello", false), None, None);
        let agent = format_message(&ui, &msg("echo-bot", "hi", true), None, None);
        assert!(human.ends_with("  John            hello"), "{human}");
        assert!(
            agent.ends_with("  echo-bot        [Agent · Local-Only]  hi"),
            "{agent}"
        );
        assert!(!human.contains('\x1b'));
    }

    #[test]
    fn long_bodies_wrap_under_the_text_column() {
        let ui = plain();
        let m = msg(
            "John",
            "one two three four five six seven eight nine ten",
            false,
        );
        let out = format_message(&ui, &m, None, Some(40));
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines.len() > 1, "{out}");
        for l in &lines[1..] {
            assert!(l.starts_with(&" ".repeat(23)), "{out}");
        }
        for l in &lines {
            assert!(display_width(l) <= 40, "{out}");
        }
    }

    #[test]
    fn multiline_bodies_keep_their_lines() {
        let ui = plain();
        let out = format_message(&ui, &msg("John", "first\nsecond", false), None, None);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[1].starts_with(&" ".repeat(23)) && lines[1].ends_with("second"));
    }

    #[test]
    fn paint_adds_codes_only_when_enabled() {
        assert_eq!(paint(false, Role::Agent, "x"), "x");
        assert_eq!(paint(true, Role::Agent, "x"), "\x1b[33mx\x1b[0m");
    }

    #[test]
    fn braille_qr_is_compact() {
        let data = format!("abc1:{}", "A".repeat(680));
        let qr = qr_braille(&data, false).unwrap();
        let width = qr.lines().map(display_width).max().unwrap();
        assert!(width <= 80, "qr width {width}");
        assert_eq!(Some(width), qr_width(&data));
    }
}

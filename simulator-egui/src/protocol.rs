//! The protocol inspector's log: raw wire events from the host turned into
//! lines paired with their `ok`/`error:N`, named realtime commands and
//! controller messages (the Svelte app's `inspector.ts`). Pairing follows
//! GRBL: every `\n` or `\r` the RX buffer accepts ends a line (an empty one
//! too), and each line gets exactly one `ok` or `error:N`, in order.

use std::collections::VecDeque;

use bf_sim_host::inspector::{Wire, WireEvent};

use crate::format::stamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Line,
    Realtime,
    Status,
    Message,
    Overflow,
    Event,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: u64,
    pub kind: EntryKind,
    /// Simulated clock in ms when the request, message or event happened.
    pub at: f64,
    /// What crossed the wire, made printable (`\n`, `\x85`).
    pub text: String,
    /// Realtime command name, e.g. `Feed hold`.
    pub label: Option<String>,
    /// The `ok`, `error:N` or status report that answered it.
    pub response: Option<String>,
    pub responded_at: Option<f64>,
    pub error: bool,
    /// For a line: its number, counting line ends accepted since the app started.
    pub line: Option<u64>,
}

impl Entry {
    fn new(kind: EntryKind, at: f64, text: impl Into<String>) -> Self {
        Entry {
            id: 0,
            kind,
            at,
            text: text.into(),
            label: None,
            response: None,
            responded_at: None,
            error: false,
            line: None,
        }
    }

    fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }
}

/// The name of a byte GRBL handles outside the RX buffer (GRBL 1.1
/// `config.h`), or `None` for a byte buffered as part of a line.
pub fn realtime_name(byte: u8) -> Option<String> {
    let name = match byte {
        0x3f => "Status report",
        0x21 => "Feed hold",
        0x7e => "Cycle start",
        0x18 => "Soft reset",
        0x84 => "Safety door",
        0x85 => "Jog cancel",
        0x90 => "Feed 100%",
        0x91 => "Feed +10%",
        0x92 => "Feed −10%",
        0x93 => "Feed +1%",
        0x94 => "Feed −1%",
        0x95 => "Rapid 100%",
        0x96 => "Rapid 50%",
        0x97 => "Rapid 25%",
        0x99 => "Spindle 100%",
        0x9a => "Spindle +10%",
        0x9b => "Spindle −10%",
        0x9c => "Spindle +1%",
        0x9d => "Spindle −1%",
        0x9e => "Spindle stop",
        0xa0 => "Flood toggle",
        0xa1 => "Mist toggle",
        // Other bytes from 0x80 up are dropped by GRBL's serial ISR.
        0x80.. => return Some(format!("Ignored 0x{byte:02X}")),
        _ => return None,
    };
    Some(name.to_string())
}

/// Bytes as text, with control and non-ASCII bytes escaped.
pub fn printable(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    for &byte in bytes {
        match byte {
            b'\n' => text.push_str("\\n"),
            b'\r' => text.push_str("\\r"),
            b'\t' => text.push_str("\\t"),
            b'\\' => text.push_str("\\\\"),
            0x20..0x7f => text.push(byte as char),
            _ => text.push_str(&format!("\\x{byte:02X}")),
        }
    }
    text
}

fn is_response(line: &str) -> bool {
    line == "ok"
        || line
            .strip_prefix("error:")
            .is_some_and(|code| !code.is_empty() && code.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Debug)]
pub struct ProtocolLog {
    /// Oldest first, at most `capacity`.
    pub entries: VecDeque<Entry>,
    capacity: usize,
    next_id: u64,
    /// The line GRBL is buffering: accepted bytes since the last `\n`/`\r`.
    line: Vec<u8>,
    line_at: f64,
    /// Controller output not yet ended by `\n`.
    output: Vec<u8>,
    /// Lines and `?`s waiting for an answer, oldest first.
    waiting_lines: VecDeque<u64>,
    waiting_status: Vec<u64>,
}

impl Default for ProtocolLog {
    fn default() -> Self {
        Self::new(2000)
    }
}

impl ProtocolLog {
    pub fn new(capacity: usize) -> Self {
        ProtocolLog {
            entries: VecDeque::new(),
            capacity,
            next_id: 0,
            line: Vec::new(),
            line_at: 0.0,
            output: Vec::new(),
            waiting_lines: VecDeque::new(),
            waiting_status: Vec::new(),
        }
    }

    pub fn apply(&mut self, events: &[WireEvent]) {
        for WireEvent { at, event, .. } in events {
            let at = *at;
            match event {
                Wire::Received {
                    bytes,
                    dropped,
                    lines_before,
                } => self.received(at, bytes, *dropped, *lines_before),
                Wire::Sent { bytes } => self.sent(at, bytes),
                Wire::State { from, to } => {
                    self.add(Entry::new(
                        EntryKind::Event,
                        at,
                        format!("State {from} → {to}"),
                    ));
                }
                Wire::Note { text } => {
                    self.add(Entry::new(EntryKind::Event, at, text.clone()));
                }
                Wire::Fault { text } => {
                    self.add(
                        Entry::new(EntryKind::Event, at, format!("Fault injected: {text}"))
                            .error(true),
                    );
                }
            }
        }
    }

    /// Events were lost between batches, so pairing starts over.
    pub fn gap(&mut self, at: f64) {
        self.forget();
        self.add(Entry::new(
            EntryKind::Event,
            at,
            "Log fell behind; earlier events were dropped",
        ));
    }

    /// Empties the log; lines still waiting for an answer stay paired.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    fn received(&mut self, at: f64, bytes: &[u8], dropped: u32, lines_before: u64) {
        let mut line = lines_before;
        // The RX buffer filled during this chunk, so its last `dropped`
        // buffered bytes never reached GRBL.
        let buffered_total = bytes
            .iter()
            .filter(|&&b| realtime_name(b).is_none())
            .count();
        let kept = buffered_total.saturating_sub(dropped as usize);
        let mut lost = Vec::new();
        let mut buffered = 0;
        for &byte in bytes {
            if let Some(label) = realtime_name(byte) {
                let kind = if byte == b'?' {
                    EntryKind::Status
                } else {
                    EntryKind::Realtime
                };
                let id = self.add(Entry::new(kind, at, printable(&[byte])).label(label));
                if byte == b'?' {
                    self.waiting_status.push(id);
                }
                continue;
            }
            buffered += 1;
            if buffered > kept {
                lost.push(byte);
            } else if byte == b'\n' || byte == b'\r' {
                let mut text = std::mem::take(&mut self.line);
                let started = if text.is_empty() { at } else { self.line_at };
                text.push(byte);
                line += 1;
                let mut entry = Entry::new(EntryKind::Line, started, printable(&text));
                entry.line = Some(line);
                let id = self.add(entry);
                self.waiting_lines.push_back(id);
            } else {
                if self.line.is_empty() {
                    self.line_at = at;
                }
                self.line.push(byte);
            }
        }
        if !lost.is_empty() {
            let text = format!(
                "RX buffer overflow: {} bytes lost: {}",
                lost.len(),
                printable(&lost)
            );
            self.add(Entry::new(EntryKind::Overflow, at, text).error(true));
        }
    }

    fn sent(&mut self, at: f64, bytes: &[u8]) {
        for &byte in bytes {
            if byte != b'\n' {
                self.output.push(byte);
                continue;
            }
            if self.output.last() == Some(&b'\r') {
                self.output.pop();
            }
            let line = printable(&std::mem::take(&mut self.output));
            if !line.is_empty() {
                self.message(at, line);
            }
        }
    }

    fn message(&mut self, at: f64, line: String) {
        if is_response(&line) {
            let error = line != "ok";
            match self.waiting_lines.pop_front() {
                None => {
                    self.add(
                        Entry::new(EntryKind::Message, at, line)
                            .label("No line waiting")
                            .error(true),
                    );
                }
                Some(id) => {
                    if !self.respond(id, at, &line, error) {
                        // Its line was cleared or scrolled out of the log.
                        self.add(Entry::new(EntryKind::Message, at, line).error(error));
                    }
                }
            }
        } else if line.starts_with('<') && line.ends_with('>') {
            // GRBL answers several `?`s sent before its report with one report.
            let waiting = std::mem::take(&mut self.waiting_status);
            let mut answered = false;
            for id in waiting {
                answered |= self.respond(id, at, &line, false);
            }
            if !answered {
                let mut entry = Entry::new(EntryKind::Status, at, "");
                entry.response = Some(line);
                self.add(entry);
            }
        } else {
            if line.starts_with("Grbl ") {
                // A reset or power-up empties GRBL's buffers: those lines never get an answer.
                let waiting: Vec<_> = self.waiting_lines.drain(..).collect();
                for id in waiting {
                    self.respond(id, at, "(flushed by reset)", false);
                }
                self.forget();
            }
            let error = line.starts_with("ALARM:");
            self.add(Entry::new(EntryKind::Message, at, line).error(error));
        }
    }

    fn forget(&mut self) {
        self.line.clear();
        self.waiting_lines.clear();
        self.waiting_status.clear();
    }

    fn add(&mut self, mut entry: Entry) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        entry.id = id;
        self.entries.push_back(entry);
        while self.entries.len() > self.capacity {
            self.entries.pop_front();
        }
        id
    }

    /// Records an answer; false if the entry has already scrolled out of the log.
    fn respond(&mut self, id: u64, at: f64, response: &str, error: bool) -> bool {
        let Some(first) = self.entries.front().map(|entry| entry.id) else {
            return false;
        };
        let Some(entry) = id
            .checked_sub(first)
            .and_then(|index| self.entries.get_mut(index as usize))
            .filter(|entry| entry.id == id)
        else {
            return false;
        };
        entry.response = Some(response.to_string());
        entry.responded_at = Some(at);
        entry.error = error;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Time,
    Out,
    In,
    Realtime,
    Error,
    Muted,
    Event,
}

/// One entry as the log shows it; export uses the same text.
pub fn segments(entry: &Entry) -> Vec<(String, Tone)> {
    let mut parts = vec![(format!("{}  ", stamp(entry.at)), Tone::Time)];
    let answer = |parts: &mut Vec<(String, Tone)>, tone: Tone| match &entry.response {
        None => parts.push(("  … waiting".into(), Tone::Muted)),
        Some(response) => {
            parts.push(("  ← ".into(), Tone::Muted));
            parts.push((response.clone(), tone));
            if let Some(at) = entry.responded_at.filter(|&at| at >= entry.at) {
                parts.push((format!(" ({} ms)", (at - entry.at).round()), Tone::Muted));
            }
        }
    };
    let label = entry.label.as_deref().unwrap_or_default();
    match entry.kind {
        EntryKind::Line => {
            parts.push(("→ ".into(), Tone::Muted));
            parts.push((entry.text.clone(), Tone::Out));
            answer(&mut parts, if entry.error { Tone::Error } else { Tone::In });
        }
        EntryKind::Realtime => {
            parts.push(("→ ".into(), Tone::Muted));
            parts.push((format!("[{label}] {}", entry.text), Tone::Realtime));
        }
        EntryKind::Status if !entry.text.is_empty() => {
            parts.push(("→ ".into(), Tone::Muted));
            parts.push((format!("[{label}] {}", entry.text), Tone::Realtime));
            answer(&mut parts, Tone::Muted);
        }
        EntryKind::Status => {
            parts.push(("← ".into(), Tone::Muted));
            parts.push((entry.response.clone().unwrap_or_default(), Tone::Muted));
        }
        EntryKind::Message => {
            parts.push(("← ".into(), Tone::Muted));
            let tone = if entry.error { Tone::Error } else { Tone::In };
            parts.push((entry.text.clone(), tone));
            if entry.label.is_some() {
                parts.push((format!("  ({label})"), Tone::Error));
            }
        }
        EntryKind::Overflow => {
            parts.push(("✕ ".into(), Tone::Error));
            parts.push((entry.text.clone(), Tone::Error));
        }
        EntryKind::Event => {
            parts.push(("• ".into(), Tone::Event));
            parts.push((entry.text.clone(), Tone::Event));
        }
    }
    parts
}

pub fn line_text(entry: &Entry) -> String {
    segments(entry).into_iter().map(|(text, _)| text).collect()
}

/// Entry types the log can show or hide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    Lines,
    Realtime,
    Status,
    Messages,
    Events,
}

pub const FILTER_KINDS: [(FilterKind, &str); 5] = [
    (FilterKind::Lines, "Lines"),
    (FilterKind::Realtime, "Realtime"),
    (FilterKind::Status, "Status reports"),
    (FilterKind::Messages, "Messages"),
    (FilterKind::Events, "Events"),
];

#[derive(Debug, Clone)]
pub struct Filter {
    /// Shown, indexed like [`FILTER_KINDS`].
    pub kinds: [bool; 5],
    pub search: String,
}

impl Default for Filter {
    /// Status reports are noise most of the time, so they start hidden.
    fn default() -> Self {
        Filter {
            kinds: [true, true, false, true, true],
            search: String::new(),
        }
    }
}

fn filter_kind(kind: EntryKind) -> Option<FilterKind> {
    match kind {
        EntryKind::Line => Some(FilterKind::Lines),
        EntryKind::Realtime => Some(FilterKind::Realtime),
        EntryKind::Status => Some(FilterKind::Status),
        EntryKind::Message => Some(FilterKind::Messages),
        EntryKind::Event => Some(FilterKind::Events),
        // An overflow is always an error worth seeing.
        EntryKind::Overflow => None,
    }
}

impl Filter {
    pub fn shows(&self, entry: &Entry) -> bool {
        if let Some(kind) = filter_kind(entry.kind) {
            let index = FILTER_KINDS.iter().position(|(k, _)| *k == kind);
            if index.is_some_and(|index| !self.kinds[index]) {
                return false;
            }
        }
        let search = self.search.trim().to_lowercase();
        search.is_empty() || line_text(entry).to_lowercase().contains(&search)
    }
}

/// The log as text, one line per entry shown.
pub fn export_text<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> String {
    entries
        .into_iter()
        .map(|entry| format!("{}\n", line_text(entry)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(at: f64, event: Wire) -> WireEvent {
        WireEvent { seq: 0, at, event }
    }

    fn received(at: f64, bytes: &[u8], dropped: u32, lines_before: u64) -> WireEvent {
        event(
            at,
            Wire::Received {
                bytes: bytes.to_vec(),
                dropped,
                lines_before,
            },
        )
    }

    fn sent(at: f64, bytes: &[u8]) -> WireEvent {
        event(
            at,
            Wire::Sent {
                bytes: bytes.to_vec(),
            },
        )
    }

    #[test]
    fn lines_pair_with_their_answers_in_order() {
        let mut log = ProtocolLog::default();
        log.apply(&[
            received(1.0, b"G21\nG1X5\n", 0, 0),
            sent(3.0, b"ok\r\n"),
            sent(5.0, b"error:20\r\n"),
        ]);
        let lines: Vec<_> = log.entries.iter().map(line_text).collect();
        assert_eq!(
            lines,
            [
                "0:00:00.001  → G21\\n  ← ok (2 ms)",
                "0:00:00.001  → G1X5\\n  ← error:20 (4 ms)",
            ]
        );
        assert!(log.entries[1].error);
        assert_eq!(log.entries[1].line, Some(2));
    }

    #[test]
    fn realtime_bytes_status_reports_and_overflow_are_named() {
        let mut log = ProtocolLog::default();
        log.apply(&[
            received(0.0, b"?!G1X1\n", 2, 0),
            sent(1.0, b"<Hold:0|MPos:0.000,0.000,0.000>\r\n"),
        ]);
        let kinds: Vec<_> = log.entries.iter().map(|entry| entry.kind).collect();
        assert_eq!(
            kinds,
            [EntryKind::Status, EntryKind::Realtime, EntryKind::Overflow]
        );
        assert_eq!(
            log.entries[0].response.as_deref(),
            Some("<Hold:0|MPos:0.000,0.000,0.000>")
        );
        assert_eq!(
            log.entries[2].text,
            "RX buffer overflow: 2 bytes lost: 1\\n"
        );
    }

    #[test]
    fn a_banner_flushes_waiting_lines() {
        let mut log = ProtocolLog::default();
        log.apply(&[
            received(0.0, b"G4P10\n", 0, 0),
            sent(2.0, b"\r\nGrbl 1.1h ['$' for help]\r\n"),
            sent(3.0, b"ok\r\n"),
        ]);
        assert_eq!(
            log.entries[0].response.as_deref(),
            Some("(flushed by reset)")
        );
        let last = log.entries.back().unwrap();
        assert_eq!(last.label.as_deref(), Some("No line waiting"));
    }

    #[test]
    fn filters_hide_status_reports_and_search_the_text() {
        let mut log = ProtocolLog::default();
        log.apply(&[
            received(0.0, b"?G21\n", 0, 0),
            event(
                0.0,
                Wire::Fault {
                    text: "alarm 1".into(),
                },
            ),
        ]);
        let mut filter = Filter::default();
        let shown = |filter: &Filter| log.entries.iter().filter(|e| filter.shows(e)).count();
        assert_eq!(shown(&filter), 2);
        filter.search = "ALARM".into();
        assert_eq!(shown(&filter), 1);
        assert!(
            export_text(log.entries.iter().filter(|e| filter.shows(e)))
                .contains("Fault injected: alarm 1")
        );
    }
}

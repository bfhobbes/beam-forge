//! Text formats shared by the panels (the Svelte app's `format.ts`).

use bf_sim_host::machine::Speed;

pub const SPEEDS: [(Speed, &str); 4] = [
    (Speed::X1, "1x"),
    (Speed::X10, "10x"),
    (Speed::X100, "100x"),
    (Speed::Instant, "Instant"),
];

/// A coordinate as GRBL reports it, e.g. `12.500`.
pub fn coordinate(value: f64) -> String {
    // -0 prints as 0.
    format!("{:.3}", value + 0.0)
}

/// Simulated clock as `h:mm:ss.s`.
pub fn clock(ms: f64) -> String {
    let tenths = (ms.max(0.0) / 100.0).floor() as u64;
    let hours = tenths / 36_000;
    let minutes = (tenths / 600) % 60;
    let seconds = (tenths % 600) as f64 / 10.0;
    format!("{hours}:{minutes:02}:{seconds:04.1}")
}

/// Simulated clock to the millisecond, as `h:mm:ss.mmm`.
pub fn stamp(ms: f64) -> String {
    let whole = ms.max(0.0).floor() as u64;
    let hours = whole / 3_600_000;
    let minutes = (whole / 60_000) % 60;
    let seconds = (whole / 1000) % 60;
    let millis = whole % 1000;
    format!("{hours}:{minutes:02}:{seconds:02}.{millis:03}")
}

/// A whole, non-negative number typed by the user, or `None`.
pub fn whole_number(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    trimmed.parse().ok()
}

/// A TCP port typed by the user (1 to 65535), or `None`.
pub fn parse_port(text: &str) -> Option<u16> {
    whole_number(text)
        .and_then(|port| u16::try_from(port).ok())
        .filter(|&port| port >= 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_and_stamps_match_the_svelte_app() {
        assert_eq!(clock(0.0), "0:00:00.0");
        assert_eq!(clock(3_723_456.0), "1:02:03.4");
        assert_eq!(stamp(3_723_456.7), "1:02:03.456");
        assert_eq!(coordinate(-0.0), "0.000");
        assert_eq!(coordinate(12.5), "12.500");
    }

    #[test]
    fn ports_and_numbers_are_validated() {
        assert_eq!(parse_port(" 23232 "), Some(23232));
        assert_eq!(parse_port("0"), None);
        assert_eq!(parse_port("65536"), None);
        assert_eq!(parse_port("12a"), None);
        assert_eq!(whole_number("-1"), None);
        assert_eq!(whole_number("64"), Some(64));
    }
}

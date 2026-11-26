use std::fmt::Write;

use serde::{Deserialize, Serialize};

/// What a clock counts. Times are milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockFace {
    /// Up from this time: a call, a recording.
    Since(u64),
    /// Down to this time: a timer, an event.
    Until(u64),
    /// Stopped at this many milliseconds: a paused stopwatch.
    Frozen(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ClockFormat {
    /// `0:42`, `12:03`, `1:04:09`.
    #[default]
    Timer,
    /// `In 5 min`, `2 min ago`, `Now`.
    Relative,
}

impl ClockFace {
    /// The span the clock shows at `now_ms`, and whether it is in the future.
    pub fn span(self, now_ms: u64) -> (u64, bool) {
        match self {
            Self::Since(start) => (now_ms.saturating_sub(start), false),
            Self::Until(end) => (end.saturating_sub(now_ms), true),
            Self::Frozen(elapsed) => (elapsed, false),
        }
    }

    pub fn ticks(self) -> bool {
        !matches!(self, Self::Frozen(_))
    }

    /// Append what the clock reads at `now_ms` to `out`.
    pub fn write_into(self, format: ClockFormat, now_ms: u64, out: &mut String) {
        let (span, ahead) = self.span(now_ms);
        match format {
            ClockFormat::Timer => timer(span, out),
            ClockFormat::Relative => relative(span, ahead, out),
        }
    }
}

fn timer(span_ms: u64, out: &mut String) {
    let seconds = span_ms / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let _ = match hours {
        0 => write!(out, "{minutes}:{seconds:02}"),
        _ => write!(out, "{hours}:{minutes:02}:{seconds:02}"),
    };
}

fn relative(span_ms: u64, ahead: bool, out: &mut String) {
    let minutes = span_ms / 60_000;
    let (amount, unit) = match minutes {
        0 => {
            out.push_str("Now");
            return;
        }
        1..60 => (minutes, "min"),
        _ => (minutes / 60, "h"),
    };
    let _ = match ahead {
        true => write!(out, "In {amount} {unit}"),
        false => write!(out, "{amount} {unit} ago"),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(face: ClockFace, format: ClockFormat, now_ms: u64) -> String {
        let mut out = String::new();
        face.write_into(format, now_ms, &mut out);
        out
    }

    #[test]
    fn timers_read_like_a_stopwatch() {
        for (since, expected) in [(42_000, "0:42"), (723_000, "12:03"), (3_849_000, "1:04:09")] {
            assert_eq!(
                read(ClockFace::Since(0), ClockFormat::Timer, since),
                expected
            );
        }
        assert_eq!(
            read(ClockFace::Until(22_000), ClockFormat::Timer, 0),
            "0:22"
        );
    }

    #[test]
    fn relative_clocks_read_as_words() {
        assert_eq!(
            read(ClockFace::Until(300_000), ClockFormat::Relative, 0),
            "In 5 min"
        );
        assert_eq!(
            read(ClockFace::Since(0), ClockFormat::Relative, 7_200_000),
            "2 h ago"
        );
        assert_eq!(
            read(ClockFace::Until(10_000), ClockFormat::Relative, 0),
            "Now"
        );
    }
}

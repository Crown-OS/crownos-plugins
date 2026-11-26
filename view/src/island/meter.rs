use serde::{Deserialize, Serialize};

/// How full a ring or a scrubber is. The timed forms move by themselves;
/// times are milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Meter {
    /// ∈ [0, 1].
    Fixed(f32),
    /// Empty at `from`, full at `to`: a track that plays.
    Filling { from: u64, to: u64 },
    /// Full at `from`, empty at `to`: a timer.
    Draining { from: u64, to: u64 },
}

impl Meter {
    pub fn moves(self) -> bool {
        !matches!(self, Self::Fixed(_))
    }

    pub fn at(self, now_ms: u64) -> f32 {
        let fraction = |from: u64, to: u64| match to.saturating_sub(from) {
            0 => 1.0,
            span => now_ms.saturating_sub(from).min(span) as f32 / span as f32,
        };
        match self {
            Self::Fixed(value) => value,
            Self::Filling { from, to } => fraction(from, to),
            Self::Draining { from, to } => 1.0 - fraction(from, to),
        }
        .clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_meters_follow_the_clock() {
        let filling = Meter::Filling {
            from: 1_000,
            to: 5_000,
        };
        assert_eq!(filling.at(0), 0.0);
        assert_eq!(filling.at(2_000), 0.25);
        assert_eq!(filling.at(9_000), 1.0);
        let draining = Meter::Draining {
            from: 1_000,
            to: 5_000,
        };
        assert_eq!(draining.at(2_000), 0.75);
        assert_eq!(Meter::Fixed(3.0).at(0), 1.0);
    }
}

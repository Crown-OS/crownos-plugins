//! The parts of a live activity, after Apple's Dynamic Island: a chip in the
//! bar (compact or minimal) and a panel behind it (expanded), each made of
//! [`Region`]s. The host owns the look; a region only places content.

mod clock;
mod meter;
mod node;
mod profile;

use serde::{Deserialize, Serialize};

pub use clock::{ClockFace, ClockFormat};
pub use meter::Meter;
pub use node::{IslandNode, RoundButtonSize};
pub use profile::{IslandError, MAX_GAP, MAX_REGION_NODES, Region, validate};

/// The marks every host draws in the system's own art. Any other mark name
/// is drawn as the Lucide icon of that name.
pub const SYSTEM_MARKS: &[&str] = &[
    "sparkles",
    "stopwatch",
    "timer",
    "music",
    "terminal",
    "download",
    "check",
    "cross",
    "alert",
    "hand",
    "microphone",
    "camera",
    "screen",
    "coffee",
    "call",
    "webcam",
    "mirror",
    "external-display",
    "phone",
    "claude",
];

/// A text role. The host sets the size and weight of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextRole {
    /// A large numeral: a countdown, a distance.
    Display,
    Title,
    Subtitle,
    Caption,
}

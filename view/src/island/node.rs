use serde::{Deserialize, Serialize};

use crate::{
    NodeId, Style, Tone,
    island::{ClockFace, ClockFormat, Meter},
};

/// A part that only a live activity can hold. The host draws each one in
/// the island's own look, so two plugins' activities always match.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IslandNode {
    /// The activity's logo: a system mark by name (see
    /// [`SYSTEM_MARKS`](crate::island::SYSTEM_MARKS)), or else the Lucide
    /// icon of that name.
    Mark { name: String, tone: Tone },
    /// A clock that the host keeps current. The plugin does not send it again
    /// each second.
    Clock {
        style: Vec<Style>,
        face: ClockFace,
        format: ClockFormat,
    },
    /// A circular gauge: a charge, a transfer, a timer.
    Ring { meter: Meter, tone: Tone },
    /// A track position with the elapsed and remaining time. Dragging it sends
    /// [`UiEvent::Change`](crate::UiEvent::Change) with the new fraction.
    Scrubber {
        id: NodeId,
        meter: Meter,
        duration_ms: u64,
    },
    /// A circular icon button. A `selected` button is filled white, as a
    /// microphone that is on.
    RoundButton {
        id: NodeId,
        icon: String,
        tone: Tone,
        size: RoundButtonSize,
        selected: bool,
    },
    /// A person: a picture, or the initials when there is no picture.
    Avatar {
        src: Option<String>,
        initials: String,
    },
    /// Album art or a document preview, in a rounded square.
    Artwork { src: String },
    /// Audio levels that move by themselves while the activity is live.
    Bars { tone: Tone },
    /// A status dot. A `pulse` dot beats, as a recording light.
    Dot { tone: Tone, pulse: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RoundButtonSize {
    #[default]
    Regular,
    Large,
}

impl IslandNode {
    pub fn is_interactive(&self) -> bool {
        matches!(self, Self::Scrubber { .. } | Self::RoundButton { .. })
    }

    /// The image path the node shows, if any.
    pub fn image_source(&self) -> Option<&str> {
        match self {
            Self::Avatar { src, .. } => src.as_deref(),
            Self::Artwork { src } => Some(src),
            _ => None,
        }
    }

    pub const fn name(&self) -> &'static str {
        match self {
            Self::Mark { .. } => "mark",
            Self::Clock { .. } => "clock",
            Self::Ring { .. } => "ring",
            Self::Scrubber { .. } => "scrubber",
            Self::RoundButton { .. } => "round_button",
            Self::Avatar { .. } => "avatar",
            Self::Artwork { .. } => "artwork",
            Self::Bars { .. } => "bars",
            Self::Dot { .. } => "dot",
        }
    }
}

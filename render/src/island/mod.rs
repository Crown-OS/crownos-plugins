//! A live activity's island parts as crownui views. The host supplies the
//! tint, the time, the marks and the images; every part takes the rest of
//! its look from here, so two plugins' activities always match.

mod arc;
mod clock;
mod media;
mod motion;
mod ring;
mod round_button;
mod scrubber;

use std::time::{SystemTime, UNIX_EPOCH};

use crownplugin_view::{Tone, island::IslandNode};
use view::{AnyView, Cx, Styled, View};

use crate::nodes::Builder;

/// The size of a part in the chip, and in the panel.
#[derive(Clone, Copy)]
struct Scale {
    compact: f32,
    expanded: f32,
}

impl Scale {
    const fn of(self, compact: bool) -> f32 {
        match compact {
            true => self.compact,
            false => self.expanded,
        }
    }
}

const MARK: Scale = Scale {
    compact: 18.0,
    expanded: 24.0,
};

pub fn epoch_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

pub fn part(builder: &Builder, cx: &mut Cx, part: &IslandNode) -> AnyView {
    let compact = builder.resolver.compact();
    match part {
        IslandNode::Mark { name, tone } => builder
            .resolver
            .mark(name, *tone, cx)
            .unwrap_or_else(|| glyph(builder, name, MARK.of(compact), *tone)),
        IslandNode::Clock {
            style,
            face,
            format,
        } => clock::clock(builder, *face, *format, style),
        IslandNode::Ring { meter, tone } => ring::ring(builder, *meter, *tone, compact),
        IslandNode::Scrubber {
            id,
            meter,
            duration_ms,
        } => scrubber::scrubber(builder, cx, *id, *meter, *duration_ms),
        IslandNode::RoundButton {
            id,
            icon,
            tone,
            size,
            selected,
        } => round_button::round_button(builder, *id, icon, *tone, *size, *selected),
        IslandNode::Avatar { src, initials } => {
            media::avatar(builder, cx, src.as_deref(), initials, compact)
        }
        IslandNode::Artwork { src } => media::artwork(builder, cx, src, compact),
        IslandNode::Bars { tone } => motion::bars(builder, *tone, compact),
        IslandNode::Dot { tone, pulse } => motion::dot(builder, *tone, *pulse),
    }
}

/// The Lucide icon `name` in the ink of `tone`, `size` across.
fn glyph(builder: &Builder, name: &str, size: f32, tone: Tone) -> AnyView {
    let body = crownplugin_view::lucide(name)
        .or_else(|| crownplugin_view::lucide(crate::nodes::FALLBACK_ICON))
        .unwrap_or_default();
    widgets::icon(blinc_icons::to_svg(body, size), builder.palette.tone(tone))
        .size(size)
        .shrink(0.0)
        .boxed()
}

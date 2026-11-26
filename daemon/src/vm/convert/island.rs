//! The island parts a live activity's regions may hold.

use crownplugin_view::{
    Style,
    island::{ClockFace, ClockFormat, IslandNode, Meter, RoundButtonSize},
};
use mlua::Table;

use super::{Converter, error, tone};
use crate::{util::epoch, vm::image_roots::ImageRoots};

pub const KINDS: [&str; 9] = [
    "mark",
    "clock",
    "ring",
    "scrubber",
    "round_button",
    "avatar",
    "artwork",
    "bars",
    "dot",
];

pub fn part(
    converter: &mut Converter,
    table: &Table,
    kind: &str,
    style: Vec<Style>,
    roots: &ImageRoots,
) -> mlua::Result<IslandNode> {
    let string = |field: &str| -> mlua::Result<String> {
        Ok(table.get::<Option<String>>(field)?.unwrap_or_default())
    };
    let millis = |field: &str| -> mlua::Result<Option<u64>> {
        Ok(table
            .get::<Option<f64>>(field)?
            .map(|value| value.max(0.0) as u64))
    };
    let image = |field: &str| -> mlua::Result<Option<String>> {
        table
            .get::<Option<String>>(field)?
            .map(|src| roots.resolve(&src).map_err(error))
            .transpose()
    };
    Ok(match kind {
        "mark" => IslandNode::Mark {
            name: string("name")?,
            tone: tone(&string("tone")?),
        },
        "clock" => IslandNode::Clock {
            style,
            face: match (millis("since")?, millis("until")?, millis("frozen")?) {
                (Some(since), None, None) => ClockFace::Since(since),
                (None, Some(until), None) => ClockFace::Until(until),
                (None, None, Some(frozen)) => ClockFace::Frozen(frozen),
                _ => {
                    return Err(error(
                        "ui.clock takes exactly one of `since`, `until` or `frozen`",
                    ));
                }
            },
            format: match string("format")?.as_str() {
                "relative" => ClockFormat::Relative,
                _ => ClockFormat::Timer,
            },
        },
        "ring" => IslandNode::Ring {
            meter: meter(table)?,
            tone: tone(&string("tone")?),
        },
        "scrubber" => {
            let duration_ms = millis("duration")?.unwrap_or(0);
            let position_ms = millis("position")?.unwrap_or(0).min(duration_ms);
            let meter = match (table.get::<Option<bool>>("playing")?, duration_ms) {
                (_, 0) => Meter::Fixed(0.0),
                (Some(true), duration) => {
                    let from = epoch::millis().saturating_sub(position_ms);
                    Meter::Filling {
                        from,
                        to: from + duration,
                    }
                }
                (_, duration) => Meter::Fixed(position_ms as f32 / duration as f32),
            };
            IslandNode::Scrubber {
                id: converter.handler(table, "on_seek")?,
                meter,
                duration_ms,
            }
        }
        "round_button" => IslandNode::RoundButton {
            id: converter.handler(table, "on_click")?,
            icon: string("icon")?,
            tone: tone(&string("tone")?),
            size: match string("size")?.as_str() {
                "large" => RoundButtonSize::Large,
                _ => RoundButtonSize::Regular,
            },
            selected: table.get::<Option<bool>>("selected")?.unwrap_or(false),
        },
        "avatar" => IslandNode::Avatar {
            src: image("src")?,
            initials: string("initials")?.chars().take(2).collect(),
        },
        "artwork" => IslandNode::Artwork {
            src: image("src")?.unwrap_or_default(),
        },
        "bars" => IslandNode::Bars {
            tone: tone(&string("tone")?),
        },
        "dot" => IslandNode::Dot {
            tone: tone(&string("tone")?),
            pulse: table.get::<Option<bool>>("pulse")?.unwrap_or(false),
        },
        other => return Err(error(format!("unknown island part `{other}`"))),
    })
}

/// `value` for a fixed meter, or `from` and `to` (and `drain`) for one that
/// moves with the clock.
fn meter(table: &Table) -> mlua::Result<Meter> {
    let at = |field: &str| -> mlua::Result<Option<u64>> {
        Ok(table
            .get::<Option<f64>>(field)?
            .map(|value| value.max(0.0) as u64))
    };
    Ok(match (at("from")?, at("to")?) {
        (Some(from), Some(to)) if table.get::<Option<bool>>("drain")? == Some(true) => {
            Meter::Draining { from, to }
        }
        (Some(from), Some(to)) => Meter::Filling { from, to },
        _ => Meter::Fixed(
            table
                .get::<Option<f32>>("value")?
                .unwrap_or(0.0)
                .clamp(0.0, 1.0),
        ),
    })
}

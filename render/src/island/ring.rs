use std::f32::consts::{FRAC_PI_2, TAU};

use crownplugin_view::{Tone, island::Meter};
use geometry::{CornerRadii, Point, Rect};
use graphics::{DrawCommand, Paint, Stroke};
use semantics::Role;
use view::{AnyView, Semantic, Styled, View};
use widgets::canvas;

use super::{Scale, arc::arc_path};
use crate::{nodes::Builder, style::tone_color};

/// In the panel, a ring is as wide as a large round button, so a regular
/// one sits inside it: a transfer's stop.
const DIAMETER: Scale = Scale {
    compact: 18.0,
    expanded: 44.0,
};
const STROKE_RATIO: f32 = 0.12;
const TRACK_ALPHA: f32 = 0.25;

/// A gauge that fills clockwise from 12 o'clock.
pub fn ring(builder: &Builder, meter: Meter, tone: Tone, compact: bool) -> AnyView {
    let (now, theme, tint) = (builder.now, builder.palette.theme, builder.palette.tint);
    let diameter = DIAMETER.of(compact);
    canvas(move |runtime, size, list| {
        let fraction = match meter.moves() {
            true => meter.at(now.get(runtime)),
            false => meter.at(0),
        };
        let color = theme.with(runtime, |theme| tone_color(theme, tint, tone));
        let across = size.width.min(size.height);
        let width = (across * STROKE_RATIO).max(1.5);
        let track = Rect::from_xywh(width / 2.0, width / 2.0, across - width, across - width);
        list.stroke(
            track,
            CornerRadii::uniform(track.size.width / 2.0),
            width,
            color.with_alpha_factor(TRACK_ALPHA),
        );
        if fraction > 0.0 {
            let center = Point::new(across / 2.0, across / 2.0);
            list.push(DrawCommand::StrokePath(
                arc_path(center, (across - width) / 2.0, -FRAC_PI_2, TAU * fraction),
                Stroke::rounded(width),
                Paint::solid(color),
            ));
        }
    })
    .size(diameter)
    .shrink(0.0)
    .role(Role::ProgressBar)
    .boxed()
}

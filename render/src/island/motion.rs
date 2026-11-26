//! Parts that move by themselves. Each one is a repeating transition, which
//! the render thread plays, so it costs the UI thread no frames.

use crownplugin_view::Tone;
use motion::Curve;
use view::{AnyView, Styled, View};
use widgets::{hstack, vstack};

use super::Scale;
use crate::nodes::Builder;

/// Each bar jumps to full and falls back over its own period, so together
/// they read as live audio.
const BAR_PERIODS_MS: [u64; 5] = [430, 610, 370, 520, 470];
const BAR_FLOOR: f32 = 0.3;
const BAR_WIDTH: f32 = 3.0;
const BAR_GAP: f32 = 2.0;
const BAR_HEIGHT: Scale = Scale {
    compact: 12.0,
    expanded: 18.0,
};

const DOT: f32 = 8.0;
const PULSE_MS: u64 = 1000;
const PULSE_FLOOR: f32 = 0.35;

pub fn bars(builder: &Builder, tone: Tone, compact: bool) -> AnyView {
    let height = BAR_HEIGHT.of(compact);
    let bars: Vec<AnyView> = BAR_PERIODS_MS
        .iter()
        .map(|&period| {
            vstack(())
                .w(BAR_WIDTH)
                .h(height)
                .rounded(BAR_WIDTH / 2.0)
                .bg(builder.palette.tone(tone))
                .scale_y(BAR_FLOOR)
                .enter(|style| style.scale_y(1.0))
                .transition(Curve::ease_out(period).repeating())
                .boxed()
        })
        .collect();
    hstack(bars)
        .gap(BAR_GAP)
        .h(height)
        .items_center()
        .shrink(0.0)
        .boxed()
}

pub fn dot(builder: &Builder, tone: Tone, pulse: bool) -> AnyView {
    let dot = vstack(())
        .size(DOT)
        .shrink(0.0)
        .rounded(DOT / 2.0)
        .bg(builder.palette.tone(tone));
    match pulse {
        true => dot
            .opacity(PULSE_FLOOR)
            .enter(|style| style.opacity(1.0))
            .transition(Curve::ease_out(PULSE_MS).repeating())
            .boxed(),
        false => dot.boxed(),
    }
}

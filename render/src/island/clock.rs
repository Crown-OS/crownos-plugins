use crownplugin_view::{
    Style,
    island::{ClockFace, ClockFormat},
};
use view::{AnyView, Styled, bind};
use widgets::text;

use crate::nodes::Builder;

/// A clock that reads the host's time, so it moves without a new tree.
pub fn clock(builder: &Builder, face: ClockFace, format: ClockFormat, style: &[Style]) -> AnyView {
    let (now, theme) = (builder.now, builder.palette.theme);
    let reading = bind(move |runtime| {
        let mut out = String::new();
        let now = match face.ticks() {
            true => now.get(runtime),
            false => 0,
        };
        face.write_into(format, now, &mut out);
        out
    });
    let element = text(reading)
        .text_color(bind(move |runtime| {
            theme.with(runtime, |theme| theme.text.primary)
        }))
        .shrink(0.0);
    builder.style(element, style)
}

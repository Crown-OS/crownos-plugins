use crownplugin_view::{NodeId, Tone, UiEvent, island::RoundButtonSize};
use geometry::{BLACK, WHITE};
use semantics::Role;
use view::{AnyView, Listeners, Semantic, Styled, View, bind};
use widgets::hstack;
use windowing::CursorIcon;

use crate::{nodes::Builder, style::tone_color};

const GLYPH_RATIO: f32 = 0.45;
/// A plain button is the ink at this strength over the island.
const PLAIN_FILL_ALPHA: f32 = 0.18;

const fn diameter(size: RoundButtonSize) -> f32 {
    match size {
        RoundButtonSize::Regular => 36.0,
        RoundButtonSize::Large => 44.0,
    }
}

/// A circular icon button: a plain one is a soft disc, a toned one is filled
/// with its tone, and a selected one is white.
pub fn round_button(
    builder: &Builder,
    id: NodeId,
    icon: &str,
    tone: Tone,
    size: RoundButtonSize,
    selected: bool,
) -> AnyView {
    let (theme, tint) = (builder.palette.theme, builder.palette.tint);
    let fill = bind(move |runtime| {
        theme.with(runtime, |theme| match (selected, tone) {
            (true, _) => WHITE,
            (false, Tone::Neutral) => theme.text.primary.with_alpha_factor(PLAIN_FILL_ALPHA),
            (false, tone) => tone_color(theme, tint, tone),
        })
    });
    let ink = bind(move |runtime| {
        theme.with(runtime, |theme| match (selected, tone) {
            (true, _) => BLACK,
            (false, Tone::Neutral) => theme.text.primary,
            (false, _) => WHITE,
        })
    });
    let across = diameter(size);
    let glyph_size = across * GLYPH_RATIO;
    let body = crownplugin_view::lucide(icon)
        .or_else(|| crownplugin_view::lucide(crate::nodes::FALLBACK_ICON))
        .unwrap_or_default();
    let glyph = widgets::icon(blinc_icons::to_svg(body, glyph_size), ink).size(glyph_size);
    let send = builder.sender();
    hstack(glyph)
        .size(across)
        .shrink(0.0)
        .rounded(across / 2.0)
        .bg(fill)
        .items_center()
        .justify_center()
        .cursor(CursorIcon::Pointer)
        .role(Role::Button)
        .label(icon.to_owned())
        .on_click(move |_, event| {
            event.stop_propagation();
            send(UiEvent::Click(id));
        })
        .boxed()
}

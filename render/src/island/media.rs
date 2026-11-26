use crownplugin_view::{Style, island::TextRole};
use view::{AnyView, Cx, Styled, View, bind};
use widgets::{cover_image, hstack, text};

use super::Scale;
use crate::nodes::Builder;

const AVATAR: Scale = Scale {
    compact: 22.0,
    expanded: 36.0,
};
const ARTWORK: Scale = Scale {
    compact: 22.0,
    expanded: 52.0,
};
/// Artwork corners, as a share of its side.
const ARTWORK_ROUNDING: f32 = 0.22;
const EMPTY_FILL_ALPHA: f32 = 0.18;

/// A person: their picture in a circle, or their initials on a soft disc.
pub fn avatar(
    builder: &Builder,
    cx: &mut Cx,
    src: Option<&str>,
    initials: &str,
    compact: bool,
) -> AnyView {
    let across = AVATAR.of(compact);
    if let Some(image) = src.and_then(|src| builder.resolver.image(src, cx)) {
        return cover_image(image.id, image.size, across / 2.0)
            .size(across)
            .shrink(0.0)
            .boxed();
    }
    let label = builder.style(text(initials.to_owned()), &[Style::Role(TextRole::Caption)]);
    disc(builder, across, across / 2.0, label)
}

/// Album art or a preview in a rounded square; an empty square without one.
pub fn artwork(builder: &Builder, cx: &mut Cx, src: &str, compact: bool) -> AnyView {
    let across = ARTWORK.of(compact);
    let radius = across * ARTWORK_ROUNDING;
    match builder.resolver.image(src, cx) {
        Some(image) => cover_image(image.id, image.size, radius)
            .size(across)
            .shrink(0.0)
            .boxed(),
        None => disc(builder, across, radius, hstack(()).boxed()),
    }
}

fn disc(builder: &Builder, across: f32, radius: f32, content: AnyView) -> AnyView {
    let theme = builder.palette.theme;
    hstack(content)
        .size(across)
        .shrink(0.0)
        .rounded(radius)
        .items_center()
        .justify_center()
        .bg(bind(move |runtime| {
            theme.with(runtime, |theme| {
                theme.text.primary.with_alpha_factor(EMPTY_FILL_ALPHA)
            })
        }))
        .boxed()
}

//! Plugin trees as crownui views.
//!
//! Every color comes from the host's theme by token, so a plugin cannot
//! paint outside the system palette. The crate depends on crownui's view and
//! widget layers only, so the compositor can run it on its lock-UI thread.

mod island;
mod nodes;
mod style;

use std::rc::Rc;

use crownos_config::schema::theme::Radii;
use crownplugin_view::{Tone, Tree, UiEvent, island::TextRole};
use geometry::{Color, Size};
use graphics::ImageId;
use reactive::{Runtime, Signal};
use view::{AnyView, Cx};

pub use crownplugin_view::lucide;
pub use island::epoch_millis;

/// Delivers a user's action on an interactive node back to the host.
pub type EventSink = Rc<dyn Fn(UiEvent)>;
/// Resolves tokens the kit palette does not carry, such as `bar.fg`.
pub type TokenSource = Rc<dyn Fn(&mut Runtime, &str) -> Option<Color>>;

/// An image the host registered with `Cx::register_image`, and its size in
/// pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageHandle {
    pub id: ImageId,
    pub size: Size,
}

/// The size, weight and ink of a [`TextRole`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLook {
    pub size: f32,
    pub weight: u16,
    /// Set in the theme's muted ink instead of its primary ink.
    pub muted: bool,
}

impl TextLook {
    pub const fn of(role: TextRole) -> Self {
        let (size, weight, muted) = match role {
            TextRole::Display => (28.0, 600, false),
            TextRole::Title => (15.0, 600, false),
            TextRole::Subtitle => (13.0, 500, true),
            TextRole::Caption => (12.0, 600, true),
        };
        Self {
            size,
            weight,
            muted,
        }
    }
}

/// What the embedding host supplies. Every method has a neutral default.
pub trait Resolver {
    /// A system part the host draws itself, named by a `Placeholder` node.
    fn placeholder(&self, _name: &str, _cx: &mut Cx) -> Option<AnyView> {
        None
    }

    /// The image the host registered for a node's `src`.
    fn image(&self, _src: &str, _cx: &mut Cx) -> Option<ImageHandle> {
        None
    }

    /// Milliseconds since the Unix epoch, as the host ticks them. Island
    /// clocks, rings and scrubbers follow it. Without it they show the time
    /// they were built at.
    fn now(&self) -> Option<Signal<u64>> {
        None
    }

    /// A system mark the host draws in its own art, in `tone`. Without it,
    /// the mark is the Lucide icon of that name.
    fn mark(&self, _name: &str, _tone: Tone, _cx: &mut Cx) -> Option<AnyView> {
        None
    }

    /// The live activity's tint. Without it, the theme's accent.
    fn tint(&self) -> Option<Color> {
        None
    }

    /// Whether the tree is drawn in the bar's chip, where every part takes
    /// its small size.
    fn compact(&self) -> bool {
        false
    }

    fn text_look(&self, role: TextRole) -> TextLook {
        TextLook::of(role)
    }

    fn events(&self) -> Option<EventSink> {
        None
    }

    fn tokens(&self) -> Option<TokenSource> {
        None
    }

    fn radii(&self) -> Radii {
        Radii::default()
    }

    fn mono_family(&self) -> String {
        "JetBrains Mono".to_owned()
    }
}

/// The view for `tree`, themed by the theme provided to `cx`.
pub fn render(cx: &mut Cx, tree: &Tree, resolver: &dyn Resolver) -> AnyView {
    nodes::Builder::new(cx, resolver).node(cx, &tree.root)
}

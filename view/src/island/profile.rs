//! The island's design language as a check.
//!
//! The host owns the frame of an activity: its black capsule, padding,
//! corners, type scale and colors. A region only places content in that
//! frame, so this check refuses every style and node that would draw a frame
//! of its own. It refuses and does not strip, so a plugin author sees which
//! class or node is wrong.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Node, Style, island::IslandNode};

/// Most space a region may put between its children.
pub const MAX_GAP: f32 = 16.0;
/// Most nodes one region may hold.
pub const MAX_REGION_NODES: usize = 64;

/// One slot of a live activity, after ActivityKit's presentations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Region {
    /// The chip's start: the logo.
    CompactLeading,
    /// The chip's end: a clock, a ring, a short value.
    CompactTrailing,
    /// The whole chip when the bar is crowded: one mark.
    Minimal,
    ExpandedLeading,
    ExpandedTrailing,
    ExpandedCenter,
    ExpandedBottom,
}

impl Region {
    pub const ALL: [Self; 7] = [
        Self::CompactLeading,
        Self::CompactTrailing,
        Self::Minimal,
        Self::ExpandedLeading,
        Self::ExpandedTrailing,
        Self::ExpandedCenter,
        Self::ExpandedBottom,
    ];

    /// Only the panel takes input: a chip opens its panel when pressed.
    pub const fn takes_input(self) -> bool {
        matches!(
            self,
            Self::ExpandedLeading
                | Self::ExpandedTrailing
                | Self::ExpandedCenter
                | Self::ExpandedBottom
        )
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::CompactLeading => "compact_leading",
            Self::CompactTrailing => "compact_trailing",
            Self::Minimal => "minimal",
            Self::ExpandedLeading => "expanded_leading",
            Self::ExpandedTrailing => "expanded_trailing",
            Self::ExpandedCenter => "expanded_center",
            Self::ExpandedBottom => "expanded_bottom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{region}: {reason}")]
pub struct IslandError {
    pub region: &'static str,
    pub reason: String,
}

/// Check that `root` keeps to the island's design language in `region`.
pub fn validate(region: Region, root: &Node) -> Result<(), IslandError> {
    let fail = |reason: String| IslandError {
        region: region.name(),
        reason,
    };
    let mut count = 0;
    walk(region, root, &mut count).map_err(fail)?;
    match count {
        count if count > MAX_REGION_NODES => Err(fail(format!(
            "{count} nodes; a region holds at most {MAX_REGION_NODES}"
        ))),
        _ => Ok(()),
    }
}

fn walk(region: Region, node: &Node, count: &mut usize) -> Result<(), String> {
    *count += 1;
    let input = |name: &str| match region.takes_input() {
        true => Ok(()),
        false => Err(format!("`{name}` takes input; only expanded regions may")),
    };
    match node {
        Node::VStack { style, children }
        | Node::HStack { style, children }
        | Node::ZStack { style, children } => {
            styles(style)?;
            children
                .iter()
                .try_for_each(|child| walk(region, child, count))
        }
        Node::Text { style, .. } | Node::Icon { style, .. } => styles(style),
        Node::Spacer | Node::Divider | Node::Badge { .. } => Ok(()),
        Node::Progress { style, .. } => styles(style),
        Node::Button { style, .. } => {
            styles(style)?;
            input("button")
        }
        Node::Island(island) => {
            if let IslandNode::Clock { style, .. } = island {
                styles(style)?;
            }
            match island.is_interactive() {
                true => input(island.name()),
                false => Ok(()),
            }
        }
        Node::Card { .. } => Err(refused("card", "the island is the only card")),
        Node::Image { .. } => Err(refused("image", "use `ui.artwork` or `ui.avatar`")),
        Node::Toggle { .. } | Node::Slider { .. } | Node::Select { .. } => Err(refused(
            "toggle, slider or select",
            "use `ui.round_button` or `ui.scrubber`",
        )),
        Node::Placeholder { .. } => Err(refused("placeholder", "it is for lock layouts")),
    }
}

fn refused(what: &str, instead: &str) -> String {
    format!("`{what}` is not allowed in a live activity; {instead}")
}

fn styles(styles: &[Style]) -> Result<(), String> {
    styles.iter().try_for_each(style)
}

fn style(style: &Style) -> Result<(), String> {
    match style {
        Style::Gap(gap) if *gap <= MAX_GAP => Ok(()),
        Style::Gap(_) => Err(format!("gap is at most {MAX_GAP}px")),
        Style::TextColor(token)
            if token.as_str().starts_with("text.") || token.as_str().starts_with("status.") =>
        {
            Ok(())
        }
        Style::TextColor(token) => Err(format!(
            "`text-{}`: use a `text.*` or `status.*` token, or `text-tint`",
            token.as_str()
        )),
        Style::Items(_)
        | Style::Justify(_)
        | Style::Grow
        | Style::Truncate
        | Style::TextCenter
        | Style::Opacity(_)
        | Style::Hidden
        | Style::Role(_)
        | Style::Tinted => Ok(()),
        Style::TextSize(_) | Style::Weight(_) | Style::Mono => Err(
            "the island sets type; use text-display, text-title, text-subtitle or text-caption"
                .to_owned(),
        ),
        other => Err(format!(
            "`{other:?}` draws a frame; the island draws its own"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        NodeId, Tone,
        island::{ClockFace, ClockFormat, RoundButtonSize},
        parse_class,
    };

    fn hstack(class: &str, children: Vec<Node>) -> Node {
        Node::HStack {
            style: parse_class(class).unwrap_or_default(),
            children,
        }
    }

    fn text(class: &str) -> Node {
        Node::Text {
            style: parse_class(class).unwrap_or_default(),
            text: "Tim Cook".into(),
        }
    }

    fn button() -> Node {
        Node::Island(IslandNode::RoundButton {
            id: NodeId(0),
            icon: "phone".into(),
            tone: Tone::Success,
            size: RoundButtonSize::Large,
            selected: false,
        })
    }

    #[test]
    fn an_incoming_call_keeps_to_the_language() {
        let call = hstack(
            "gap-2 items-center",
            vec![
                Node::Island(IslandNode::Avatar {
                    src: None,
                    initials: "TC".into(),
                }),
                text("text-title truncate"),
                Node::Spacer,
                button(),
            ],
        );
        assert_eq!(validate(Region::ExpandedCenter, &call), Ok(()));
    }

    #[test]
    fn a_chip_takes_no_input() {
        let error = validate(Region::CompactTrailing, &button());
        assert!(error.is_err_and(|error| error.reason.contains("round_button")));
        let clock = Node::Island(IslandNode::Clock {
            style: parse_class("text-tint").unwrap_or_default(),
            face: ClockFace::Since(0),
            format: ClockFormat::Timer,
        });
        assert_eq!(validate(Region::CompactTrailing, &clock), Ok(()));
    }

    #[test]
    fn frames_sizes_and_free_colors_are_refused() {
        for class in [
            "bg-surface.raised",
            "p-2",
            "w-[200]",
            "rounded-lg",
            "text-xl",
            "font-bold",
            "text-surface.bg",
            "gap-8",
        ] {
            let node = hstack(class, vec![text("")]);
            assert!(
                validate(Region::ExpandedCenter, &node).is_err(),
                "{class} should be refused"
            );
        }
        let card = Node::Card {
            style: vec![],
            children: vec![],
        };
        assert!(validate(Region::ExpandedBottom, &card).is_err());
    }

    #[test]
    fn a_region_has_a_node_budget() {
        let crowded = hstack("", vec![Node::Spacer; MAX_REGION_NODES]);
        assert!(validate(Region::ExpandedBottom, &crowded).is_err());
    }
}

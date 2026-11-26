use crownplugin_view::{Node, NodeId, Tree, parse_class};

#[test]
fn trees_survive_postcard() {
    let tree = Tree {
        rev: 7,
        root: Node::HStack {
            style: parse_class("gap-1 items-center").expect("valid"),
            children: vec![
                Node::Icon {
                    style: vec![],
                    name: "cpu".into(),
                },
                Node::Text {
                    style: parse_class("text-sm font-semibold").expect("valid"),
                    text: "42%".into(),
                },
                Node::Slider {
                    id: NodeId(3),
                    value: 0.5,
                    min: 0.0,
                    max: 1.0,
                    step: 0.1,
                },
            ],
        },
    };
    let bytes = postcard::to_stdvec(&tree).expect("encodes");
    assert_eq!(postcard::from_bytes::<Tree>(&bytes).expect("decodes"), tree);
}

#[test]
fn decoding_rechecks_tokens() {
    let style =
        crownplugin_view::Style::Bg(crownplugin_view::Token::new("surface.bg").expect("token"));
    let mut bytes = postcard::to_stdvec(&style).expect("encodes");
    let at = bytes.len() - "surface.bg".len();
    bytes[at..].copy_from_slice(b"surface.zz");
    assert!(postcard::from_bytes::<crownplugin_view::Style>(&bytes).is_err());
}

#[test]
fn island_parts_survive_postcard() {
    use crownplugin_view::{
        Tone,
        island::{ClockFace, ClockFormat, IslandNode, Meter, RoundButtonSize},
    };
    let parts = [
        IslandNode::Mark {
            name: "call".into(),
            tone: Tone::Success,
        },
        IslandNode::Clock {
            style: parse_class("text-tint text-display").expect("valid"),
            face: ClockFace::Until(22_000),
            format: ClockFormat::Timer,
        },
        IslandNode::Ring {
            meter: Meter::Draining {
                from: 0,
                to: 60_000,
            },
            tone: Tone::Accent,
        },
        IslandNode::Scrubber {
            id: NodeId(1),
            meter: Meter::Filling {
                from: 0,
                to: 200_000,
            },
            duration_ms: 200_000,
        },
        IslandNode::RoundButton {
            id: NodeId(2),
            icon: "phone-off".into(),
            tone: Tone::Danger,
            size: RoundButtonSize::Large,
            selected: false,
        },
        IslandNode::Avatar {
            src: None,
            initials: "TC".into(),
        },
        IslandNode::Artwork {
            src: "/tmp/cover.png".into(),
        },
        IslandNode::Bars {
            tone: Tone::Success,
        },
        IslandNode::Dot {
            tone: Tone::Danger,
            pulse: true,
        },
    ];
    for part in parts {
        let node = Node::Island(part);
        let bytes = postcard::to_stdvec(&node).expect("encodes");
        assert_eq!(postcard::from_bytes::<Node>(&bytes).expect("decodes"), node);
    }
}

/// Postcard writes a variant as its index, so a host built before a variant
/// was added still reads every older one. New variants go last.
#[test]
fn older_variants_keep_their_wire_index() {
    let index = |node: &Node| postcard::to_stdvec(node).expect("encodes")[0];
    assert_eq!(index(&Node::Spacer), 7);
    assert_eq!(index(&Node::Placeholder { name: "x".into() }), 15);
    let island = Node::Island(crownplugin_view::island::IslandNode::Bars {
        tone: crownplugin_view::Tone::Neutral,
    });
    assert_eq!(index(&island), 16);
    let style_index =
        |style: &crownplugin_view::Style| postcard::to_stdvec(style).expect("encodes")[0];
    assert_eq!(style_index(&crownplugin_view::Style::Hidden), 26);
    assert_eq!(style_index(&crownplugin_view::Style::Tinted), 28);
}

use std::cell::RefCell;
use std::rc::Rc;

use crownplugin_render::{EventSink, Resolver, render};
use crownplugin_view::{
    Node, NodeId, Tone, Tree, UiEvent,
    island::{ClockFace, ClockFormat, IslandNode, Meter, RoundButtonSize},
    parse_class,
};
use crowntest::{Role, TestApp, role, text};
use reactive::Signal;
use view::{Cx, component};

const NOW_MS: u64 = 100_000;

#[derive(Default)]
struct Host {
    events: Rc<RefCell<Vec<UiEvent>>>,
    now: RefCell<Option<Signal<u64>>>,
}

impl Resolver for Host {
    fn events(&self) -> Option<EventSink> {
        let events = Rc::clone(&self.events);
        Some(Rc::new(move |event| events.borrow_mut().push(event)))
    }

    fn now(&self) -> Option<Signal<u64>> {
        *self.now.borrow()
    }
}

fn island(part: IslandNode) -> Node {
    Node::Island(part)
}

/// The expanded center of a screen recording and a track that plays.
fn tree() -> Tree {
    Tree {
        rev: 1,
        root: Node::VStack {
            style: parse_class("gap-2").unwrap_or_default(),
            children: vec![
                Node::HStack {
                    style: parse_class("gap-2 items-center").unwrap_or_default(),
                    children: vec![
                        island(IslandNode::Dot {
                            tone: Tone::Danger,
                            pulse: true,
                        }),
                        island(IslandNode::Clock {
                            style: parse_class("text-title").unwrap_or_default(),
                            face: ClockFace::Since(NOW_MS - 42_000),
                            format: ClockFormat::Timer,
                        }),
                        island(IslandNode::Mark {
                            name: "no-such-mark".into(),
                            tone: Tone::Neutral,
                        }),
                        island(IslandNode::RoundButton {
                            id: NodeId(0),
                            icon: "square".into(),
                            tone: Tone::Danger,
                            size: RoundButtonSize::Regular,
                            selected: false,
                        }),
                    ],
                },
                island(IslandNode::Scrubber {
                    id: NodeId(1),
                    meter: Meter::Fixed(0.25),
                    duration_ms: 200_000,
                }),
            ],
        },
    }
}

fn app(host: Host) -> TestApp {
    let tree = tree();
    TestApp::new(component(move |cx: &mut Cx| {
        host.now.replace(Some(cx.signal(NOW_MS)));
        render(cx, &tree, &host)
    }))
}

#[test]
fn clocks_and_scrubbers_read_the_host_s_time() {
    let mut app = app(Host::default());
    assert_eq!(app.text_of(text("0:42")), "0:42");
    assert_eq!(app.text_of(text("0:50")), "0:50");
    assert_eq!(app.text_of(text("-2:30")), "-2:30");
}

#[test]
fn round_buttons_and_the_scrubber_answer_with_events() {
    let host = Host::default();
    let events = Rc::clone(&host.events);
    let mut app = app(host);
    app.click(role(Role::Button).name("square"));
    app.click(role(Role::Slider));
    app.settle();
    let events = events.borrow();
    assert_eq!(events[0], UiEvent::Click(NodeId(0)));
    assert!(matches!(
        events[1],
        UiEvent::Change(NodeId(1), fraction) if (0.0..=1.0).contains(&fraction)
    ));
}

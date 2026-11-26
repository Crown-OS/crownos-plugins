use std::{cell::Cell, rc::Rc};

use crownplugin_view::{
    NodeId, Style, UiEvent,
    island::{ClockFace, ClockFormat, Meter, TextRole},
};
use geometry::{CornerRadii, Point, Rect, Size};
use reactive::{Runtime, Signal};
use semantics::Role;
use view::{AnyView, Cx, Listeners, Semantic, Styled, View, bind};
use widgets::{canvas, hstack, text};
use windowing::CursorIcon;

use crate::nodes::Builder;

const TRACK_HEIGHT: f32 = 6.0;
const HIT_HEIGHT: f32 = 20.0;
const GAP: f32 = 10.0;
const TRACK_ALPHA: f32 = 0.22;

/// A track position: the elapsed time, a bar to drag, and the time left.
/// A drag or a click sends the fraction it lands on; the bar holds it until
/// the plugin sends the new position.
pub fn scrubber(
    builder: &Builder,
    cx: &mut Cx,
    id: NodeId,
    meter: Meter,
    duration_ms: u64,
) -> AnyView {
    let now = builder.now;
    let held: Signal<Option<f32>> = cx.signal(None);
    let fraction = move |runtime: &mut Runtime| {
        held.get(runtime).unwrap_or_else(|| match meter.moves() {
            true => meter.at(now.get(runtime)),
            false => meter.at(0),
        })
    };
    let elapsed_ms = move |runtime: &mut Runtime| (fraction(runtime) * duration_ms as f32) as u64;
    let label = |reading: Box<dyn Fn(&mut Runtime) -> String>| {
        builder.style(
            text(bind(move |runtime| reading(runtime))),
            &[Style::Role(TextRole::Caption)],
        )
    };
    let elapsed = label(Box::new(move |runtime| reading(elapsed_ms(runtime), "")));
    let left = label(Box::new(move |runtime| {
        reading(duration_ms.saturating_sub(elapsed_ms(runtime)), "-")
    }));

    let width = Rc::new(Cell::new(0.0_f32));
    let theme = builder.palette.theme;
    let painted = Rc::clone(&width);
    let track = canvas(move |runtime, size, list| {
        painted.set(size.width);
        let ink = theme.with(runtime, |theme| theme.text.primary);
        let top = (size.height - TRACK_HEIGHT) / 2.0;
        let radii = CornerRadii::uniform(TRACK_HEIGHT / 2.0);
        list.fill(
            Rect::new(Point::new(0.0, top), Size::new(size.width, TRACK_HEIGHT)),
            radii,
            ink.with_alpha_factor(TRACK_ALPHA),
        );
        let filled = size.width * fraction(runtime);
        list.fill(
            Rect::new(Point::new(0.0, top), Size::new(filled, TRACK_HEIGHT)),
            radii,
            ink,
        );
    });
    let send = Rc::new(builder.sender());
    let at = move |x: f32| match width.get() {
        across if across > 0.0 => (x / across).clamp(0.0, 1.0),
        _ => 0.0,
    };
    let (drag_at, end_at, click_at) = (at.clone(), at.clone(), at);
    let (end_send, click_send) = (Rc::clone(&send), send);
    let track = track
        .h(HIT_HEIGHT)
        .flex_1()
        .cursor(CursorIcon::Pointer)
        .role(Role::Slider)
        .on_drag(move |cx, event| held.set(cx, Some(drag_at(event.position.x))))
        .on_drag_end(move |cx, event| {
            let fraction = end_at(event.position.x);
            held.set(cx, Some(fraction));
            end_send(UiEvent::Change(id, fraction));
        })
        .on_click(move |cx, event| {
            event.stop_propagation();
            let fraction = click_at(event.position.x);
            held.set(cx, Some(fraction));
            click_send(UiEvent::Change(id, fraction));
        });
    hstack((elapsed, track, left))
        .gap(GAP)
        .items_center()
        .w_full()
        .boxed()
}

fn reading(span_ms: u64, sign: &str) -> String {
    let mut out = sign.to_owned();
    ClockFace::Frozen(span_ms).write_into(ClockFormat::Timer, 0, &mut out);
    out
}

use geometry::Point;
use graphics::{Path, PathCommand};

const MAX_SEGMENT_SWEEP: f32 = std::f32::consts::FRAC_PI_2;

/// A circular arc as cubic Béziers, from `start` radians (0 is 3 o'clock,
/// clockwise on screen) through `sweep` radians.
pub fn arc_path(center: Point, radius: f32, start: f32, sweep: f32) -> Path {
    let segments = (sweep.abs() / MAX_SEGMENT_SWEEP).ceil().max(1.0) as u32;
    let step = sweep / segments as f32;
    let handle = 4.0 / 3.0 * (step / 4.0).tan();
    let on_circle = |angle: f32| {
        Point::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        )
    };
    let tangent = |angle: f32| Point::new(-radius * angle.sin(), radius * angle.cos());
    let mut commands = vec![PathCommand::MoveTo(on_circle(start))];
    for index in 0..segments {
        let from = start + step * index as f32;
        let to = from + step;
        let (from_point, to_point) = (on_circle(from), on_circle(to));
        let (from_tangent, to_tangent) = (tangent(from), tangent(to));
        commands.push(PathCommand::CubicTo(
            Point::new(
                from_point.x + handle * from_tangent.x,
                from_point.y + handle * from_tangent.y,
            ),
            Point::new(
                to_point.x - handle * to_tangent.x,
                to_point.y - handle * to_tangent.y,
            ),
            to_point,
        ));
    }
    Path { commands }
}

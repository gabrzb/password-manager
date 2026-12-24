use std::f32::consts::TAU;

use rune::{El, LineCap, Path, Shape, canvas, el};

use super::lock::chance;
use crate::ui::theme;

const RAIL: f32 = 16.0;
const WIRE: f32 = 3.0;
const RING_WIDTH: f32 = 32.0;

pub fn key_ring(height: f32, holds_keys: bool) -> El {
    let (middle, radius) = (height / 2.0, 10.0);
    let circle = Path::arc([RAIL, middle], radius, 0.0, TAU).close();
    let mut shape = Shape::new().stroke_path(&circle, WIRE, LineCap::Round, theme::metal());
    if holds_keys {
        shape = shape.line([RAIL, middle + radius], [RAIL, height], WIRE, LineCap::Butt, theme::metal());
    }
    el().size(RING_WIDTH, height).a11y_hidden().child(canvas(shape).size(RING_WIDTH, height))
}

/// Goes over a tag that starts `gap` after the left edge.
pub fn key_link(height: f32, gap: f32, last: bool) -> El {
    let (middle, hole) = (height / 2.0, gap + 16.0);
    let end = if last { middle } else { height };
    let shape = Shape::new()
        .fill_path(&Path::arc([hole, middle], 6.0, 0.0, TAU).close(), theme::surface_identity())
        .line([RAIL, 0.0], [RAIL, end], WIRE, LineCap::Butt, theme::metal())
        .line([RAIL, middle], [hole, middle], WIRE, LineCap::Round, theme::metal());
    el().size(hole + 6.0, height).a11y_hidden().child(canvas(shape).size(hole + 6.0, height))
}

/// A key on a ring that starts over the tag at its left, with one tooth for each character.
/// `room` is the width it may take; `height` sets the scale.
pub fn key_on_ring(teeth: usize, height: f32, room: f32) -> El {
    let unit = height / 40.0;
    let at = |x: f32, y: f32| [x * unit, y * unit];
    let disc = |x: f32, radius: f32| Path::arc(at(x, 20.0), radius * unit, 0.0, TAU).close();
    let teeth = teeth.max(1);
    let (start, tip) = (49.0, 7.0);
    let pitch = ((room / unit - start - tip) / teeth as f32).min(11.0);
    let end = start + pitch * teeth as f32;
    let (back, valley) = (13.0, 21.0);
    let mut edge = vec![at(start - 4.0, back), at(end, back), at(end + tip, 17.0), at(end + tip * 0.4, valley)];
    for k in (0..teeth).rev() {
        let x = start + k as f32 * pitch;
        let low = valley + 4.0 + 4.0 * chance(k, 9.0);
        edge.extend([
            at(x + pitch * 0.9, valley),
            at(x + pitch * 0.72, low),
            at(x + pitch * 0.28, low),
            at(x + pitch * 0.1, valley),
        ]);
    }
    edge.push(at(start - 4.0, valley));
    let shoulder = [44.0 * unit, 11.0 * unit, 4.0 * unit, 18.0 * unit];
    let ink = theme::key_on_secret();
    let shape = Shape::new()
        .fill_path(&disc(4.0, 4.5), theme::surface_identity())
        .fill_path(&Path::new().polygon(edge), ink)
        .rounded_rect(shoulder, 1.5 * unit, ink)
        .fill_path(&disc(32.0, 14.0), ink)
        .fill_path(&disc(25.0, 4.5), theme::surface_secret())
        .line(at(start, 16.5), at(end - 1.0, 16.5), 1.2 * unit, LineCap::Round, theme::pin_secret_division())
        .stroke_path(&disc(14.0, 10.0), 2.6 * unit, LineCap::Round, theme::spring_line());
    let left = 14.0 * unit;
    el().size(room - left, height)
        .a11y_hidden()
        .child(canvas(shape).size(room, height).absolute(-left, 0.0))
}

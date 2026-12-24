use std::f32::consts::TAU;

use rune::{El, LineCap, Path, Shape, canvas, el};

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

use rune::{El, LineCap, Shape, canvas, el};

use crate::ui::theme;

const WIDTH: f32 = 32.0;
const WIRE: f32 = 6.0;

/// The spring that holds a folder together: one slanted, round-ended stroke per turn.
pub fn coil(height: f32, turns: usize) -> El {
    let pitch = height / turns as f32;
    let slope = (pitch / 4.0).min(4.0);
    let mut shape = Shape::new();
    for turn in 0..turns {
        let y = pitch * (turn as f32 + 0.5);
        shape = shape.line([WIRE, y - slope], [WIDTH - WIRE, y + slope], WIRE, LineCap::Round, theme::spring());
    }
    el().w(WIDTH).h(height).a11y_hidden().child(canvas(shape).size(WIDTH, height))
}

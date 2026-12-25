use rune::{Curve, Easing, El, Shape, canvas, el};

use crate::ui::{layout, theme};

const PER_LINE: usize = 16;
const CELL: f32 = 36.0;
const HEIGHT: f32 = 96.0;

fn pin(cells: usize, cell: f32, height: f32, open: bool) -> El {
    let width = cells as f32 * cell + height * 0.2;
    let (top, share, ink) = if open {
        (0.78, 0.22, theme::border_on_secret())
    } else {
        (0.3, 0.4, theme::pin_secret_division())
    };
    let mut lines = Shape::new();
    for k in 1..cells {
        lines = lines.rect([k as f32 * cell - 0.5, height * top, 1.0, height * share], ink);
    }
    let round = height / 2.0;
    el().size(width, height)
        .corners([0.0, round, round, 0.0])
        .fill(if open { theme::surface_raised_secret() } else { theme::pin_secret() })
        .child(canvas(lines).size(width, height).absolute(0.0, 0.0).a11y_hidden())
}

pub fn closed_secret(cells: usize) -> El {
    let shown = cells.clamp(1, PER_LINE);
    let width = if layout::compact() { 72.0 } else { 248.0 };
    pin(shown, width / shown as f32, 40.0, false)
}

pub fn filling_secret(run: usize, filled: usize, cells: usize) -> El {
    let (cell, height) = (CELL, HEIGHT);
    let (width, round) = (cells as f32 * cell + height * 0.2, height / 2.0);
    let reach = if filled >= cells { width } else { filled as f32 * cell };
    el().key(format!("filling-{run}"))
        .size(width, height)
        .clip_corners([0.0, round, round, 0.0])
        .fill(theme::border_on_secret())
        .child(
            el().key("filled")
                .absolute(0.0, 0.0)
                .h(height)
                .animated_width(reach, Curve::tween(0.4, Easing::LINEAR))
                .clip_soft(0.0)
                .child(pin(cells, cell, height, false).absolute(0.0, 0.0)),
        )
}

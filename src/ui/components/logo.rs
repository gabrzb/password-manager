use std::f32::consts::TAU;

use rune::{El, FillRule, Path, Shape, canvas};

use crate::ui::theme;

/// A key whose teeth are the three kinds of entry.
pub fn logo() -> El {
    let ink = theme::text_on_identity();
    let bow = Path::arc([9.0, 12.0], 9.0, 0.0, TAU).close();
    let hole = (0..=24).fold(bow, |path, k| {
        let angle = TAU * k as f32 / 24.0;
        let point = [6.5 + 2.8 * angle.cos(), 12.0 + 2.8 * angle.sin()];
        if k == 0 { path.move_to(point) } else { path.line_to(point) }
    });
    let mut shape = Shape::new()
        .fill_path_with(&hole.close(), FillRule::EvenOdd, ink)
        .rounded_rect([16.0, 9.0, 20.0, 5.0], 2.5, ink);
    let teeth = [(19.0, 8.0, theme::mark_password()), (25.0, 6.0, theme::mark_note()), (31.0, 9.0, theme::mark_wifi())];
    for (x, length, color) in teeth {
        shape = shape.rounded_rect_corners([x, 14.0, 4.5, length], [0.0, 0.0, 2.0, 2.0], color);
    }
    canvas(shape).size(36.0, 24.0).a11y_hidden()
}

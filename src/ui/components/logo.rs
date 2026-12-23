use rune::{El, Shape, canvas};

use crate::ui::theme;

pub fn logo() -> El {
    let teeth = [
        (0.0, 24.0, theme::pin_password()),
        (9.0, 28.0, theme::pin_note()),
        (18.0, 21.0, theme::pin_wifi()),
    ];
    let mut shape = Shape::new();
    for (y, end, color) in teeth {
        shape = shape
            .rounded_rect_corners([0.0, y, 14.0, 6.0], [3.0, 0.0, 0.0, 3.0], color)
            .rounded_rect_corners([14.0, y, end - 14.0, 6.0], [0.0, 3.0, 3.0, 0.0], theme::text_on_identity());
    }
    canvas(shape).size(28.0, 24.0).a11y_hidden()
}

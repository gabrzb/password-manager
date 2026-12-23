use rune::tok::TextStyle;
use rune::{Align, El, Shape, canvas, col, el, row, text};

use crate::ui::theme;

const PER_LINE: usize = 16;

struct Size {
    cell: f32,
    height: f32,
    per_line: usize,
    font: TextStyle,
}

/// Up to two lines of large characters; longer secrets use a small type.
fn size(length: usize) -> Size {
    if length <= PER_LINE * 2 {
        Size { cell: 36.0, height: 96.0, per_line: PER_LINE, font: theme::DISPLAY }
    } else {
        Size { cell: 18.0, height: 40.0, per_line: PER_LINE * 2, font: theme::TITLE }
    }
}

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

pub fn closed_secret(cells: usize, large: bool) -> El {
    let cells = cells.clamp(1, 64);
    if !large {
        let shown = cells.min(PER_LINE);
        return pin(shown, 248.0 / shown as f32, 40.0, false).key("secret-pin");
    }
    let size = size(cells);
    lines(cells, &size, |count| pin(count, size.cell, size.height, false))
}

fn lines(length: usize, size: &Size, draw: impl Fn(usize) -> El) -> El {
    let mut all = col().key("secret-pin").gap(4.0);
    for start in (0..length).step_by(size.per_line) {
        all = all.child(draw((length - start).min(size.per_line)));
    }
    all
}

/// The secret in the clear, one character per cell. Kept out of the accessibility tree and out of
/// text selection, so it only leaves through the copy button.
pub fn open_secret(secret: &str) -> El {
    let chars: Vec<char> = secret.chars().collect();
    let size = size(chars.len());
    let mut all = col().key("secret-pin").gap(4.0);
    for line in chars.chunks(size.per_line) {
        let mut cells = row().h(size.height).absolute(0.0, 0.0);
        for c in line {
            cells = cells.child(
                text(c.to_string())
                    .font(size.font)
                    .color(theme::text_on_secret())
                    .size(size.cell, size.height)
                    .align(Align::Center)
                    .align_y(Align::Center)
                    .a11y_hidden(),
            );
        }
        all = all.child(pin(line.len(), size.cell, size.height, true).child(cells));
    }
    all
}

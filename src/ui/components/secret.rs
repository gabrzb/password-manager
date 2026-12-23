use rune::tok::TextStyle;
use rune::{Align, Curve, Easing, El, Shape, Transition, canvas, col, el, text};

use crate::ui::theme;

const PER_LINE: usize = 16;
/// Seconds the cover takes to run off the secret.
const RUN: f32 = 0.24;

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
    large_secret(cells, None)
}

/// The secret in the clear, one character per cell. Kept out of the accessibility tree and out of
/// text selection, so it only leaves through the copy button.
pub fn open_secret(secret: &str) -> El {
    let chars: Vec<char> = secret.chars().collect();
    large_secret(chars.len(), Some(&chars))
}

/// Both states share their elements, so the dark cover runs off the characters when they show.
fn large_secret(length: usize, secret: Option<&[char]>) -> El {
    let size = size(length);
    let mut all = col().key("secret-pin").gap(4.0);
    for (index, start) in (0..length).step_by(size.per_line).enumerate() {
        let count = (length - start).min(size.per_line);
        let round = size.height / 2.0;
        let mut line = el()
            .key(format!("line-{index}"))
            .size(count as f32 * size.cell + size.height * 0.2, size.height)
            .clip_corners([0.0, round, round, 0.0])
            .child(pin(count, size.cell, size.height, true).absolute(0.0, 0.0));
        if let Some(secret) = secret {
            for (k, c) in secret[start..start + count].iter().enumerate() {
                line = line.child(
                    text(c.to_string())
                        .key(format!("char-{k}"))
                        .font(size.font)
                        .color(theme::text_on_secret())
                        .absolute(k as f32 * size.cell, 0.0)
                        .size(size.cell, size.height)
                        .align(Align::Center)
                        .align_y(Align::Center)
                        .a11y_hidden()
                        .enter_delay(RUN * k as f32 / count as f32),
                );
            }
        } else {
            let travel = Transition::offset(count as f32 * size.cell + size.height * 0.2, 0.0).fade_last(0.01);
            let run = Curve::tween(RUN, Easing::EASE_OUT);
            line = line.child(
                pin(count, size.cell, size.height, false)
                    .key("cover")
                    .absolute(0.0, 0.0)
                    .transition(travel)
                    .transition_motion(run, run),
            );
        }
        all = all.child(line);
    }
    all
}

/// A dark pin that advances over a pale one, `filled` cells out of `cells`.
pub fn filling_secret(run: usize, filled: usize, cells: usize) -> El {
    let Size { cell, height, .. } = size(cells);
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

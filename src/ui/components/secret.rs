use rune::tok::TextStyle;
use rune::{Align, Curve, Easing, El, Shape, Transition, canvas, col, el, text};

use super::ring::key_on_ring;
use crate::ui::{layout, theme};

const PER_LINE: usize = 16;
const CELL: f32 = 36.0;
const HEIGHT: f32 = 96.0;
const RUN: f32 = 0.24;

struct Size {
    cell: f32,
    height: f32,
    per_line: usize,
    font: TextStyle,
}

/// One line of big letters while they fit in `room`, several lines of small ones after that.
fn size(length: usize, room: f32) -> Size {
    const SMALLEST: f32 = 20.0;
    let room = room.min(PER_LINE as f32 * CELL + HEIGHT * 0.2);
    let cell = ((room - HEIGHT * 0.2) / length.max(1) as f32).min(CELL);
    if cell >= SMALLEST {
        let font = if cell >= 32.0 { theme::DISPLAY } else if cell >= 24.0 { theme::HEADLINE } else { theme::TITLE };
        return Size { cell, height: HEIGHT, per_line: length.max(1), font };
    }
    Size { cell: SMALLEST, height: 40.0, per_line: ((room - 8.0) / SMALLEST) as usize, font: theme::TITLE }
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

pub fn closed_secret(cells: usize) -> El {
    let shown = cells.clamp(1, PER_LINE);
    let width = if layout::compact() { 72.0 } else { 248.0 };
    pin(shown, width / shown as f32, 40.0, false)
}

/// `secret` in the clear, one character per cell, or a key with one tooth for each of `teeth`.
/// The text is kept out of the accessibility tree and out of selection, so it only leaves
/// through the copy button.
pub fn large_secret(teeth: usize, secret: Option<&str>, room: f32) -> El {
    let key_room = room.min(440.0);
    let holder = el().key("secret-pin").min_h(96.0);
    let Some(secret) = secret else {
        let leave = Transition::offset(key_room, 0.0).fade_last(0.3);
        let run = Curve::tween(RUN, Easing::EASE_OUT);
        return holder
            .child(key_on_ring(teeth, 96.0, key_room).key("cover").transition(leave).transition_motion(run, run));
    };
    let chars: Vec<char> = secret.chars().collect();
    let size = size(chars.len(), room);
    let mut lines = col().key("secret-lines").gap(4.0);
    for (index, part) in chars.chunks(size.per_line).enumerate() {
        let mut line = pin(part.len(), size.cell, size.height, true).key(format!("line-{index}"));
        for (k, c) in part.iter().enumerate() {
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
                    .enter_delay(RUN * k as f32 / part.len() as f32),
            );
        }
        lines = lines.child(line);
    }
    holder.child(lines)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shown_secret_never_leaves_its_room() {
        for room in [456.0, 480.0, 900.0] {
            for length in 1..=200 {
                let size = size(length, room);
                let width = size.per_line.min(length) as f32 * size.cell + size.height * 0.2;
                assert!(width <= room && size.cell >= 20.0, "{length} in {room}: {width}");
            }
        }
    }
}

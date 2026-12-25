use std::f32::consts::TAU;

use rune::{El, LineCap, Path, Shape, canvas, el};

use super::Side;
use super::pen::{Pen, chance, rect, rounded};
use crate::ui::theme;

/// Center of a ring in its column.
pub const RAIL: f32 = 10.0;
const WIRE: f32 = 3.0;

pub fn key_ring(height: f32, holds_keys: bool) -> El {
    let (middle, radius) = (height / 2.0, RAIL - WIRE / 2.0);
    let circle = Path::arc([RAIL, middle], radius, 0.0, TAU).close();
    let mut shape = Shape::new().stroke_path(&circle, WIRE, LineCap::Round, theme::metal());
    if holds_keys {
        shape = shape.line([RAIL, middle + radius], [RAIL, height], WIRE, LineCap::Butt, theme::metal());
    }
    el().size(RAIL * 2.0, height).a11y_hidden().child(canvas(shape).size(RAIL * 2.0, height))
}

/// Ties a tag that starts `reach` after the left edge to the ring above it.
pub fn key_link(height: f32, reach: f32, last: bool) -> El {
    let middle = height / 2.0;
    let end = if last { middle + WIRE / 2.0 } else { height };
    let shape = Shape::new()
        .line([RAIL, 0.0], [RAIL, end], WIRE, LineCap::Butt, theme::metal())
        .line([RAIL, middle], [reach + 1.0, middle], WIRE, LineCap::Butt, theme::metal());
    el().size(reach + 1.0, height).a11y_hidden().child(canvas(shape).size(reach + 1.0, height))
}

struct KeyShape {
    rows: usize,
    pitch: f32,
    start: f32,
    end: f32,
}

/// Up to 8 teeth are cut in the edge; more are dimples, in two or three rows.
fn key_shape(teeth: usize, height: f32, room: f32) -> KeyShape {
    let blade = height * 0.956;
    if teeth <= 8 {
        let pitch = (height * 0.3).min((room - blade - height * 0.42) / teeth as f32);
        let start = blade + height * 0.16;
        return KeyShape { rows: 1, pitch, start, end: start + teeth as f32 * pitch + height * 0.24 };
    }
    let rows = if teeth > 16 { 3 } else { 2 };
    let columns = teeth.div_ceil(rows);
    let half = height * if rows == 3 { 0.27 } else { 0.21 };
    let pitch = (half * 2.0 / rows as f32 * 1.15).min((room - blade - height * 0.36) / columns as f32);
    let start = blade + height * 0.2;
    KeyShape { rows, pitch, start, end: start + columns as f32 * pitch + height * 0.14 }
}

/// A key on a ring with one tooth for each character, no wider than `room`.
pub fn key_on_ring(side: Side, teeth: usize, height: f32, room: f32) -> El {
    let teeth = teeth.max(1);
    let KeyShape { rows, pitch, start, end } = key_shape(teeth, height, room);
    let (ink, back) = match side {
        Side::Identity => (theme::metal(), theme::surface_identity()),
        Side::Secret => (theme::key_on_secret(), theme::surface_secret()),
    };
    let (middle, radius) = (height / 2.0, height * 0.42);
    let (center, blade) = (height * 0.62, height * 0.956);
    let mut pen = Pen::new();
    if rows == 1 {
        let (top, low) = (middle - height * 0.2, middle + height * 0.04);
        let mut edge = vec![[blade, top], [end - height * 0.24, top], [end, middle - height * 0.06], [end - height * 0.2, low]];
        for k in (0..teeth).rev() {
            let (x, deep) = (start + k as f32 * pitch, low + height * (0.1 + 0.16 * chance(k, 1.0)));
            edge.extend([[x + pitch * 0.94, low], [x + pitch * 0.7, deep], [x + pitch * 0.3, deep], [x + pitch * 0.06, low]]);
        }
        edge.push([blade, low]);
        pen.poly(&edge, ink);
    } else {
        let (half, corner) = (height * if rows == 3 { 0.27 } else { 0.21 }, height * 0.12);
        let (top, low) = (middle - half, middle + half);
        let body =
            [[blade, top], [end - corner, top], [end, top + corner], [end, low - corner], [end - corner, low], [blade, low]];
        pen.poly(&body, ink);
        let lane = half * 2.0 / rows as f32;
        for k in 0..teeth {
            let size = lane.min(pitch) * [0.42, 0.56, 0.7][(chance(k, 1.0) * 3.0) as usize % 3];
            let at = [start + ((k / rows) as f32 + 0.5) * pitch, top + ((k % rows) as f32 + 0.5) * lane];
            pen.disc(at, size / 2.0, back);
        }
    }
    let collar = rounded(blade - height * 0.02, middle - height * 0.3, height * 0.1, height * 0.6, [height * 0.03; 2]);
    pen.poly(&collar, ink);
    pen.disc([center, middle], radius, ink);
    pen.disc([center - radius * 0.44, middle], radius * 0.28, back);
    let ring = Path::arc([height * 0.24, middle], height * 0.211, 0.0, TAU).close();
    let shape = pen.shape.stroke_path(&ring, height * 0.058, LineCap::Round, theme::spring_line());
    el().size(end, height).a11y_hidden().child(canvas(shape).size(end, height))
}

/// Joins the tags of `count` rows, `pitch` apart, to the ring of one key at the right.
pub fn bracket(count: usize, pitch: f32, tag: f32, width: f32) -> El {
    let height = pitch * count as f32;
    let (first, middle) = (tag / 2.0, (pitch * (count - 1) as f32 + tag) / 2.0);
    let mut pen = Pen::new();
    let ink = theme::metal();
    if count > 1 {
        let post = width * 0.45;
        for k in 0..count {
            pen.poly(&rect(0.0, first + pitch * k as f32 - WIRE / 2.0, post, WIRE), ink);
        }
        pen.poly(&rect(post - WIRE, first - WIRE / 2.0, WIRE, pitch * (count - 1) as f32 + WIRE), ink);
        pen.poly(&rect(post - WIRE, middle - WIRE / 2.0, width - post + WIRE, WIRE), ink);
    } else {
        pen.poly(&rect(0.0, middle - WIRE / 2.0, width, WIRE), ink);
    }
    canvas(pen.shape).size(width, height).a11y_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_of_any_length_stays_in_its_room() {
        for (height, room) in [(120.0, 387.0), (84.0, 178.0), (60.0, 118.0)] {
            for teeth in 1..=200 {
                let KeyShape { pitch, end, .. } = key_shape(teeth, height, room);
                assert!(pitch > 0.0 && end <= room + 0.1, "{teeth} in {room}: {end}");
            }
        }
        assert_eq!(key_shape(16, 120.0, 400.0).end.round(), 387.0);
    }
}

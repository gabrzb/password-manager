use std::f32::consts::PI;

use rune::{El, LineCap, Path, Shape, canvas, el};

use crate::ui::theme;

const WIDTH: f32 = 32.0;
const WIRE: f32 = 4.0;

/// Where a list row sits along the spring that holds its folder together.
#[derive(Clone, Copy, PartialEq)]
pub enum Piece {
    First,
    Middle,
    Last,
}

fn arc(path: Path, from: [f32; 2], to: [f32; 2], bulge: f32) -> Path {
    let mut path = path.move_to(from);
    for step in 1..=12 {
        let angle = PI * step as f32 / 12.0;
        let across = (1.0 - angle.cos()) / 2.0;
        path = path.line_to([
            from[0] + (to[0] - from[0]) * across,
            from[1] + (to[1] - from[1]) * step as f32 / 12.0 + bulge * angle.sin(),
        ]);
    }
    path
}

/// Turns of wire over a row `height` tall: front strands cross at each turn, back strands join them.
pub fn coil(height: f32, turns: usize, piece: Piece) -> El {
    let reach = (WIDTH - WIRE - 2.0) / 2.0;
    let (left, right) = (WIDTH / 2.0 - reach, WIDTH / 2.0 + reach);
    let pitch = height / turns as f32;
    let slope = (pitch / 4.0).clamp(1.2, 7.0);
    let centers: Vec<f32> = (0..turns).map(|k| pitch * (k as f32 + 0.5)).collect();
    let (mut front, mut back) = (Path::new(), Path::new());
    if piece != Piece::First {
        back = arc(back, [right, centers[0] - pitch + slope], [left, centers[0] - slope], -1.6);
    }
    for (k, y) in centers.iter().enumerate() {
        front = arc(front, [left, y - slope], [right, y + slope], 1.6);
        if k + 1 < turns || piece != Piece::Last {
            back = arc(back, [right, y + slope], [left, y + pitch - slope], -1.6);
        }
    }
    let shape = Shape::new()
        .stroke_path(&back, WIRE, LineCap::Round, theme::lock_spring())
        .stroke_path(&front, WIRE, LineCap::Round, theme::spring());
    el().w(WIDTH).h(height).clip_soft(0.0).a11y_hidden().child(canvas(shape).size(WIDTH, height))
}

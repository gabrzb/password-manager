use std::f32::consts::TAU;

use rune::{Color, El, LineCap, Path, Shape, Spring, canvas, el};

use super::bite::Bite;
use crate::ui::theme;

pub const TYPED: Spring = Spring::new(0.276, 0.34);

pub(super) fn chance(k: usize, seed: f32) -> f32 {
    let s = ((k + 1) as f32 * 127.1 + seed * 311.7).sin() * 43_758.547;
    s - s.floor()
}

pub(super) fn wave(shape: Shape, [x, y, width, height]: [f32; 4], turns: f32, stroke: f32, color: Color) -> Shape {
    let steps = (turns * 16.0).ceil() as usize;
    let reach = (width - stroke) / 2.0;
    let mut path = Path::new().move_to([x + width / 2.0, y + height]);
    for q in 1..=steps {
        let t = q as f32 / steps as f32;
        path = path.line_to([x + width / 2.0 + reach * (t * turns * TAU).sin(), y + height * (1.0 - t)]);
    }
    shape.stroke_path(&path, stroke, LineCap::Round, color)
}

pub struct Pin {
    pub color: Color,
    pub misaligned: bool,
}

/// `away` pulls the key out to the right, from 0 in place to 1 out of sight.
pub fn lock_row(width: f32, height: f32, pins: &[Pin], away: f32) -> El {
    const MARGIN: f32 = 24.0;
    const TOP: f32 = 130.0;
    let line = (height * 0.56).round();
    let depth = height - line;
    let blade = (depth * 0.345).min(width * 0.092);
    let radius = (blade * 1.5).min((depth * 0.7 - blade * 0.5) - 6.0);
    let bow = radius * 2.0;
    let key_top = line + depth * 0.3;
    let (start, end) = (blade * 0.8, width - MARGIN - bow);
    let pitch = (end - start) / pins.len().max(1) as f32;
    let pin = (pitch * 0.72).min(28.0);

    let mut level = 2_i32;
    let mut cuts = Vec::with_capacity(pins.len());
    for (k, one) in pins.iter().enumerate() {
        level = (level + [-2, -1, -1, 1, 1, 2][(chance(k, 3.0) * 6.0) as usize % 6]).clamp(1, 6);
        cuts.push(if one.misaligned { blade * 0.02 } else { level as f32 / 6.0 * blade * 0.5 });
    }

    let place = |tooth: f32| start + (tooth + 0.5) * pitch;
    let tooth = |x: f32| (x - start) / pitch - 0.5;
    let bite = Bite::new(cuts, blade * 0.5, (pin * 2.2 / pitch).min(1.0), [[tooth(MARGIN), blade * 0.62], [tooth(start), 0.0]]);
    let edge = bite.line(tooth(end + radius));
    let out = away * (width - MARGIN);
    let hanging = blade * 0.58;
    let half = pin / pitch / 2.0;

    let mut back = Shape::new()
        .rect([0.0, 0.0, width, line], theme::surface_secret())
        .rect([0.0, line, width, depth], theme::surface_identity());
    let mut front = Shape::new();
    for (k, one) in pins.iter().enumerate() {
        let x = start + k as f32 * pitch + (pitch - pin) / 2.0;
        let lift = if one.misaligned { (line - TOP) * 0.24 } else { 0.0 };
        let seat = bite.rest(&edge, k as f32, half).unwrap_or(hanging);
        let depth = bite.rest(&edge, k as f32 - out / pitch, half).map_or(hanging, |depth| depth.min(hanging));
        let (base, tip) = (line - lift + depth - seat, key_top + depth);
        let driver = (line * 0.18).max(18.0);
        back = back.rounded_rect_corners(
            [x, TOP, pin, line - TOP],
            [pin / 2.0, pin / 2.0, 0.0, 0.0],
            theme::pin_track(),
        );
        let height = base - driver - TOP;
        let outline = bite.pin(k as f32, half, base, tip).map(|[tooth, y]| [place(tooth), y]);
        front = wave(front, [x + pin * 0.12, TOP, pin * 0.76, height], 4.0, (pin * 0.12).clamp(1.0, 3.0), theme::spring_line())
            .rect([x, base - driver, pin, driver], theme::pin_secret_division())
            .fill_path(&Path::new().polygon(outline.to_vec()), one.color);
    }

    let mut body: Vec<[f32; 2]> = edge.iter().map(|[tooth, depth]| [place(*tooth) + out, key_top + depth]).collect();
    body.extend([[end + radius + out, key_top + blade], [start + out, key_top + blade]]);
    let center = [end + radius + out, key_top + blade * 0.5];
    let disc = |x: f32, radius: f32| Path::arc([x, center[1]], radius, 0.0, TAU).close();
    front = front
        .fill_path(&Path::new().polygon(body), theme::metal())
        .fill_path(&disc(center[0], radius), theme::metal())
        .fill_path(&disc(center[0] + radius * 0.4, radius * 0.24), theme::surface_identity());
    el().key("lock-row")
        .size(width, height)
        .clip_soft(0.0)
        .a11y_hidden()
        .child(canvas(back).size(width, height).absolute(0.0, 0.0))
        .child(canvas(front).size(width, height).absolute(0.0, 0.0))
}

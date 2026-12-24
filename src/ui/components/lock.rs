use std::f32::consts::{PI, TAU};

use rune::{Color, Curve, Easing, El, LineCap, LineJoin, Path, Shape, Spring, StrokeStyle, canvas, el};

use crate::ui::theme;

pub const TYPED: Spring = Spring::new(0.276, 0.34);

pub(super) fn chance(k: usize, seed: f32) -> f32 {
    let s = ((k + 1) as f32 * 127.1 + seed * 311.7).sin() * 43_758.547;
    s - s.floor()
}

fn soft(shape: Shape, path: &Path, round: f32, color: Color) -> Shape {
    let style = StrokeStyle::new().with_join(LineJoin::Round);
    shape.fill_path(path, color).stroke_path_styled(path, round * 2.0, &style, color)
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

fn notch(edge: &mut Vec<[f32; 2]>, center: f32, top: f32, reach: f32, depth: f32) {
    let curve = depth.min(reach);
    edge.push([center - reach, top]);
    for q in 0..=12 {
        let angle = PI * q as f32 / 12.0;
        edge.push([center - reach * angle.cos(), top + depth - curve + curve * angle.sin()]);
    }
    edge.push([center + reach, top]);
}

pub fn lock_face(size: f32) -> El {
    let c = size / 2.0;
    let disc = |y: f32, radius: f32| Path::arc([c, y], radius, 0.0, TAU).close();
    let (head, round) = (size * 0.1, size * 0.02);
    let slot = Path::new().polygon(vec![
        [c - head * 0.3, c - head * 0.6],
        [c + head * 0.3, c - head * 0.6],
        [c + head * 0.75, c + head * 1.7],
        [c - head * 0.75, c + head * 1.7],
    ]);
    let shape = Shape::new()
        .fill_path(&disc(c, c), theme::pin_setting())
        .fill_path(&disc(c, c * 0.76), theme::pin_password())
        .fill_path(&disc(c - head * 0.9, head), theme::pin_secret());
    canvas(soft(shape, &slot, round, theme::pin_secret())).size(size, size).a11y_hidden()
}

pub struct Pin {
    pub color: Color,
    pub misaligned: bool,
}

/// Height of a line that runs left to right, or None outside it.
fn height_at(line: &[[f32; 2]], x: f32) -> Option<f32> {
    let next = line.iter().position(|point| point[0] > x)?;
    let ([x0, y0], [x1, y1]) = (*line.get(next.checked_sub(1)?)?, line[next]);
    Some(y0 + (y1 - y0) * (x - x0) / (x1 - x0))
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

    let round = blade * 0.08;
    let (top, bottom) = (key_top + round, key_top + blade - round);
    let mut edge = vec![[MARGIN, top + blade * 0.4], [start - (pitch * 0.1).min(blade * 0.2), top]];
    for (k, cut) in cuts.iter().enumerate() {
        let center = start + (k as f32 + 0.5) * pitch;
        notch(&mut edge, center, top, pin / 2.0 + round + pitch * 0.06, *cut);
    }
    let out = away * (width - MARGIN);
    let hanging = key_top + blade * 0.62;

    let mut back = Shape::new()
        .rect([0.0, 0.0, width, line], theme::surface_secret())
        .rect([0.0, line, width, depth], theme::surface_identity());
    let mut front = Shape::new();
    for (k, one) in pins.iter().enumerate() {
        let x = start + k as f32 * pitch + (pitch - pin) / 2.0;
        let lift = if one.misaligned { (line - TOP) * 0.24 } else { 0.0 };
        let moved = if away > 0.0 {
            let tip = height_at(&edge, x + pin / 2.0 - out).map_or(hanging, |y| (y - round).min(hanging));
            tip - key_top - cuts[k]
        } else {
            0.0
        };
        let (base, tip) = (line - lift + moved, key_top + cuts[k] + moved);
        let driver = (line * 0.18).max(18.0);
        back = back.rounded_rect_corners(
            [x, TOP, pin, line - TOP],
            [pin / 2.0, pin / 2.0, 0.0, 0.0],
            theme::pin_track(),
        );
        let height = base - driver - TOP;
        let curve = (pin / 2.0).min((tip - base) / 2.0);
        front = wave(front, [x + pin * 0.12, TOP, pin * 0.76, height], 4.0, (pin * 0.12).clamp(1.0, 3.0), theme::spring_line())
            .rect([x, base - driver, pin, driver], theme::pin_secret_division())
            .rounded_rect_corners([x, base, pin, tip - base], [0.0, 0.0, curve, curve], one.color);
    }

    edge.extend([[end + radius, top], [end + radius, bottom], [start, bottom]]);
    for point in &mut edge {
        point[0] += out;
    }
    let center = [end + radius + out, key_top + blade * 0.5];
    let disc = |x: f32, radius: f32| Path::arc([x, center[1]], radius, 0.0, TAU).close();
    front = soft(front, &Path::new().polygon(edge), round, theme::metal())
        .fill_path(&disc(center[0], radius), theme::metal())
        .fill_path(&disc(center[0] + radius * 0.4, radius * 0.24), theme::surface_identity());
    el().key("lock-row")
        .size(width, height)
        .clip_soft(0.0)
        .a11y_hidden()
        .child(canvas(back).size(width, height).absolute(0.0, 0.0))
        .child(canvas(front).size(width, height).absolute(0.0, 0.0))
}

const KEY_START: f32 = 24.0;

pub fn key_cell(width: f32, length: usize) -> f32 {
    ((width - KEY_START * 2.0) / length.max(1) as f32).min(32.0)
}

pub fn key_tip(width: f32, length: usize) -> f32 {
    KEY_START + length as f32 * key_cell(width, length)
}

pub fn cut_key(width: f32, height: f32, password: &str) -> El {
    let chars: Vec<char> = password.chars().collect();
    let (cell, start) = (key_cell(width, chars.len()), KEY_START);
    const ROUND: f32 = 3.0;
    let (top, bottom) = (8.0 + ROUND, height - ROUND);
    let mut edge = vec![[-ROUND, top], [start, top]];
    for (k, c) in chars.iter().enumerate() {
        let x = start + k as f32 * cell;
        let depth = (1 + *c as u32 % 6) as f32 / 6.0 * height * 0.42;
        notch(&mut edge, x + cell / 2.0, top, cell * 0.42, depth);
    }
    let last = key_tip(width, chars.len());
    for q in 0..=16 {
        let angle = PI * (q as f32 / 16.0 - 0.5);
        let middle = (top + bottom) / 2.0;
        edge.push([last + 28.0 * angle.cos(), middle + (bottom - top) / 2.0 * angle.sin()]);
    }
    edge.push([-ROUND, bottom]);
    let shape = soft(Shape::new(), &Path::new().polygon(edge), ROUND, theme::pin_password());
    el().key("cut-key").size(width, height).clip_soft(0.0).a11y_hidden().child(
        canvas(shape)
            .size(width, height)
            .absolute(0.0, 0.0)
            .frame_motion(Curve::tween(0.24, Easing::EASE_OUT)),
    )
}

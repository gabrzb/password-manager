use std::f32::consts::{PI, TAU};

use rune::{AnimExt, Color, Curve, Easing, El, LineCap, LineJoin, Path, Shape, Spring, StrokeStyle, canvas, el};

use crate::ui::theme;

pub const TYPED: Spring = Spring::new(0.276, 0.34);
const REFUSED: Spring = Spring::new(0.363, 0.48);

/// Stable per-column variation, so pins keep their height between frames.
fn chance(k: usize, seed: f32) -> f32 {
    let s = ((k + 1) as f32 * 127.1 + seed * 311.7).sin() * 43_758.547;
    s - s.floor()
}

/// Fills a path with its corners rounded; the outline grows by `round`.
fn soft(shape: Shape, path: &Path, round: f32, color: Color) -> Shape {
    let style = StrokeStyle::new().with_join(LineJoin::Round);
    shape.fill_path(path, color).stroke_path_styled(path, round * 2.0, &style, color)
}

/// A spring drawn as one wavy line, whose last turn always ends at the bottom centre.
fn wave(shape: Shape, [x, y, width, height]: [f32; 4], turns: f32, stroke: f32) -> Shape {
    let steps = (turns * 16.0).ceil() as usize;
    let reach = (width - stroke) / 2.0;
    let mut path = Path::new().move_to([x + width / 2.0, y + height]);
    for q in 1..=steps {
        let t = q as f32 / steps as f32;
        path = path.line_to([x + width / 2.0 + reach * (t * turns * TAU).sin(), y + height * (1.0 - t)]);
    }
    shape.stroke_path(&path, stroke, LineCap::Round, theme::spring_line())
}

/// Appends a round-bottomed notch to the top edge of a key.
fn notch(edge: &mut Vec<[f32; 2]>, center: f32, top: f32, reach: f32, depth: f32) {
    let curve = depth.min(reach);
    edge.push([center - reach, top]);
    for q in 0..=12 {
        let angle = PI * q as f32 / 12.0;
        edge.push([center - reach * angle.cos(), top + depth - curve + curve * angle.sin()]);
    }
    edge.push([center + reach, top]);
}

#[derive(Clone, Copy, PartialEq)]
pub enum PinState {
    Typing,
    Refused,
    Open,
}

/// The lock above the login form: one pin rises per typed character.
pub fn typing_pins(width: f32, height: f32, typed: usize, state: PinState) -> El {
    const COLUMNS: usize = 24;
    let line = (height * 0.56).round();
    let depth = height - line;
    let pitch = width / COLUMNS as f32;
    let pin = pitch * 0.7;
    let mut all = el()
        .key("typing-pins")
        .size(width, height)
        .clip_soft(0.0)
        .a11y_hidden()
        .child(el().key("body").absolute(0.0, 0.0).size(width, line).fill(theme::surface_secret()))
        .child(el().key("barrel").absolute(0.0, line).size(width, depth).fill(theme::surface_identity()));
    // The turning half: once the pins sit on the line, it runs half a step aside.
    let turned = if state == PinState::Open { pitch / 2.0 } else { 0.0 };
    let mut cylinder = el()
        .key("cylinder")
        .absolute(0.0, 0.0)
        .size(width, height)
        .offset(turned, 0.0)
        .offset_motion(Spring::new(0.16, 0.0).delay(0.16));
    let mut aim = None;
    for k in 0..COLUMNS {
        let on = k < typed;
        let x = k as f32 * pitch + (pitch - pin) / 2.0;
        let long = depth * (0.24 + 0.3 * chance(k, 7.0));
        let rise = match state {
            PinState::Typing if on => (chance(k + 40, 7.0) - 0.45) * line * 0.24,
            PinState::Refused => -depth * 0.12,
            _ => 0.0,
        };
        let base = if on || state != PinState::Typing { line - rise } else { line + depth * 0.2 };
        let driver = line * 0.2;
        let (color, shown) = match state {
            PinState::Refused => (theme::pin_misaligned(), on),
            _ => (theme::pin_password(), on),
        };
        let motion = if state == PinState::Refused { REFUSED } else { TYPED };
        let spring = (base - driver).max(1.0);
        all = all
            .child(
                el().key(format!("track-{k}"))
                    .absolute(x, 0.0)
                    .size(pin, line)
                    .fill(theme::pin_track()),
            )
            .child(
                // Hangs from the driver and runs past the top, so it never lets go while moving.
                canvas(wave(Shape::new(), [0.0, 0.0, pin * 0.76, line], 5.0 * line / spring, 4.0))
                    .key(format!("spring-{k}"))
                    .absolute(x + pin * 0.12, base - driver - line)
                    .size(pin * 0.76, line)
                    .motion(motion),
            )
            .child(
                el().key(format!("driver-{k}"))
                    .absolute(x, base - driver)
                    .size(pin, driver)
                    .fill(theme::pin_secret_division())
                    .motion(motion),
            );
        cylinder = cylinder
            .child(
                el().key(format!("hole-{k}"))
                    .absolute(x, line)
                    .size(pin, depth * 0.6)
                    .corners([0.0, 0.0, pin / 2.0, pin / 2.0])
                    .fill(theme::pin_hole()),
            )
            .child(
                el().key(format!("pin-{k}"))
                    .absolute(x, base)
                    .size(pin, long)
                    .corners([0.0, 0.0, pin / 2.0, pin / 2.0])
                    .fill(color)
                    .opacity(if shown { 1.0 } else { 0.0 })
                    .motion(motion),
            );
        if state == PinState::Typing && k == typed {
            aim = Some(
                el().key("next-pin")
                    .absolute(x - 4.0, -8.0)
                    .size(pin + 8.0, line + depth * 0.6 + 14.0)
                    .radius(pin / 2.0 + 4.0)
                    .border(3.0, theme::focus())
                    .motion(motion),
            );
        }
    }
    all.child(cylinder).children(aim)
}

/// The round face of the lock behind the vault list.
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

/// The vault seen from the side: one pin per entry, resting on a key.
pub fn lock_row(width: f32, height: f32, pins: &[Pin]) -> El {
    const MARGIN: f32 = 24.0;
    const TOP: f32 = 130.0;
    let line = (height * 0.56).round();
    let depth = height - line;
    let blade = (depth * 0.345).min(width * 0.092);
    // The head must fit both the space right of the blade and the space below the cut line.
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

    let mut back = Shape::new()
        .rect([0.0, 0.0, width, line], theme::surface_secret())
        .rect([0.0, line, width, depth], theme::surface_identity());
    let mut front = Shape::new();
    for (k, one) in pins.iter().enumerate() {
        let x = start + k as f32 * pitch + (pitch - pin) / 2.0;
        let lift = if one.misaligned { (line - TOP) * 0.24 } else { 0.0 };
        let (base, tip) = (line - lift, key_top + cuts[k]);
        let driver = (line * 0.18).max(18.0);
        back = back.rounded_rect_corners(
            [x, TOP, pin, line - TOP],
            [pin / 2.0, pin / 2.0, 0.0, 0.0],
            theme::pin_track(),
        );
        let height = base - driver - TOP;
        let round = (pin / 2.0).min((tip - base) / 2.0);
        front = wave(front, [x + pin * 0.12, TOP, pin * 0.76, height], 4.0, (pin * 0.12).clamp(1.0, 3.0))
            .rect([x, base - driver, pin, driver], theme::pin_secret_division())
            .rounded_rect_corners([x, base, pin, tip - base], [0.0, 0.0, round, round], one.color);
    }

    // The outline grows by this much when its corners are rounded.
    let round = blade * 0.08;
    let (top, bottom) = (key_top + round, key_top + blade - round);
    let mut edge = vec![[MARGIN, top + blade * 0.4], [start - (pitch * 0.1).min(blade * 0.2), top]];
    for (k, cut) in cuts.iter().enumerate() {
        let center = start + (k as f32 + 0.5) * pitch;
        notch(&mut edge, center, top, pin / 2.0 + round + pitch * 0.06, *cut);
    }
    edge.extend([[end + radius, top], [end + radius, bottom], [start, bottom]]);
    let center = [end + radius, key_top + blade * 0.5];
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

/// Width of one tooth of a key with this many characters.
pub fn key_cell(width: f32, length: usize) -> f32 {
    ((width - KEY_START * 2.0) / length.max(1) as f32).min(32.0)
}

/// Where the last tooth ends.
pub fn key_tip(width: f32, length: usize) -> f32 {
    KEY_START + length as f32 * key_cell(width, length)
}

/// A key blade whose teeth follow the characters of a password.
pub fn cut_key(width: f32, height: f32, password: &str) -> El {
    let chars: Vec<char> = password.chars().collect();
    let (cell, start) = (key_cell(width, chars.len()), KEY_START);
    const ROUND: f32 = 3.0;
    let (top, bottom) = (8.0 + ROUND, height - ROUND);
    let mut edge = vec![[-ROUND, top], [start, top]];
    for (k, c) in chars.iter().enumerate() {
        let x = start + k as f32 * cell;
        // The cut only hints at the character: many characters share a depth.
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

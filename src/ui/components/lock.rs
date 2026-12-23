use rune::{Color, Curve, Easing, El, LineCap, Path, Shape, ShapeGradient as Gradient, Spring, canvas, el};

use crate::ui::theme;

const TYPED: Spring = Spring::new(0.276, 0.34);
const REFUSED: Spring = Spring::new(0.363, 0.48);

/// Stable per-column variation, so pins keep their height between frames.
fn chance(k: usize, seed: f32) -> f32 {
    let s = ((k + 1) as f32 * 127.1 + seed * 311.7).sin() * 43_758.547;
    s - s.floor()
}

fn volume() -> Gradient {
    let (ink, light) = (theme::surface_identity(), Color::WHITE);
    Gradient::linear_angle(
        std::f32::consts::FRAC_PI_2,
        [(0.0, ink.alpha(0.22)), (0.32, light.alpha(0.3)), (0.6, light.alpha(0.0)), (1.0, ink.alpha(0.25))],
    )
}

fn zigzag(width: f32, height: f32, turns: usize, stroke: f32) -> El {
    let points: Vec<[f32; 2]> = (0..=turns)
        .map(|q| [if q % 2 == 1 { width } else { 0.0 }, q as f32 * height / turns as f32])
        .collect();
    canvas(Shape::new().stroke(points, stroke, theme::lock_spring())).size(width, height)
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
                el().key(format!("hole-{k}"))
                    .absolute(x, line)
                    .size(pin, depth * 0.6)
                    .corners([0.0, 0.0, pin / 2.0, pin / 2.0])
                    .fill(theme::pin_hole()),
            )
            .child(el().key(format!("spring-{k}")).absolute(x + pin * 0.12, 0.0).child(zigzag(
                pin * 0.76,
                spring,
                14,
                2.0,
            )))
            .child(
                el().key(format!("driver-{k}"))
                    .absolute(x, base - driver)
                    .size(pin, driver)
                    .fill(theme::pin_secret_division())
                    .motion(motion),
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
            all = all.child(
                el().key("next-pin")
                    .absolute(x - 4.0, -8.0)
                    .size(pin + 8.0, line + depth * 0.6 + 14.0)
                    .radius(pin / 2.0 + 4.0)
                    .border(3.0, theme::focus())
                    .motion(motion),
            );
        }
    }
    all
}

/// The round face of the lock behind the vault list.
pub fn lock_face(size: f32) -> El {
    let c = size / 2.0;
    let ring = |d: f32| Path::arc([c, c], d / 2.0, 0.0, std::f32::consts::TAU).close();
    let brushed = |base: u32, light: u32| {
        Gradient::linear_angle(
            2.2,
            [(0.0, Color::srgb(base)), (0.35, Color::srgb(light)), (0.6, Color::srgb(base)), (1.0, Color::srgb(light))],
        )
    };
    let (kw, kh) = (size * 0.2, size * 0.56);
    let hole = |x: f32, y: f32| [c - kw / 2.0 + x / 100.0 * kw, c - kh / 2.0 + y / 280.0 * kh];
    let keyhole = Path::new()
        .move_to(hole(50.0, 0.0))
        .cubic_to(hole(80.0, 0.0), hole(100.0, 22.0), hole(100.0, 50.0))
        .cubic_to(hole(100.0, 72.0), hole(88.0, 88.0), hole(74.0, 96.0))
        .line_to(hole(74.0, 130.0))
        .line_to(hole(92.0, 146.0))
        .line_to(hole(74.0, 162.0))
        .line_to(hole(74.0, 280.0))
        .line_to(hole(26.0, 280.0))
        .line_to(hole(26.0, 206.0))
        .line_to(hole(10.0, 190.0))
        .line_to(hole(26.0, 174.0))
        .line_to(hole(26.0, 96.0))
        .cubic_to(hole(12.0, 88.0), hole(0.0, 72.0), hole(0.0, 50.0))
        .cubic_to(hole(0.0, 22.0), hole(20.0, 0.0), hole(50.0, 0.0))
        .close();
    let bands = [
        theme::pin_password(),
        theme::pin_note(),
        theme::pin_wifi(),
        theme::pin_password(),
        theme::pin_password(),
        theme::pin_note(),
    ];
    let mut stops = Vec::new();
    for (k, color) in bands.into_iter().enumerate() {
        let at = k as f32 / 6.0;
        stops.extend([(at, theme::pin_secret()), (at + 0.029, theme::pin_secret()), (at + 0.03, color)]);
        stops.push(((k + 1) as f32 / 6.0 - 0.001, color));
    }
    let shape = Shape::new()
        .fill_path_gradient(&ring(size), brushed(0xB4B7B7, 0xCDD0D0))
        .fill_path(&ring(size * 0.8), theme::lock_spring())
        .fill_path_gradient(&ring(size * 0.785), brushed(0x9FA2A2, 0xBBBEBE))
        .fill_path_gradient(&keyhole, Gradient::linear_angle(std::f32::consts::PI, stops))
        .fill_path_gradient(
            &keyhole,
            Gradient::linear_angle(
                std::f32::consts::FRAC_PI_2,
                [
                    (0.0, theme::surface_navigation().alpha(0.8)),
                    (0.45, theme::surface_navigation().alpha(0.0)),
                    (1.0, theme::surface_navigation().alpha(0.6)),
                ],
            ),
        )
        .stroke_path(&keyhole, 2.0, LineCap::Round, theme::text_on_secret_muted());
    canvas(shape).size(size, size).a11y_hidden()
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
        .rect([0.0, line, width, depth], theme::surface_identity())
        .rect([0.0, key_top - 2.0, end + 3.0, blade + 6.0], theme::surface_navigation());
    let mut front = Shape::new();
    for (k, one) in pins.iter().enumerate() {
        let x = start + k as f32 * pitch + (pitch - pin) / 2.0;
        let lift = if one.misaligned { (line - TOP) * 0.24 } else { 0.0 };
        let (base, tip) = (line - lift, key_top + cuts[k]);
        let driver = (line * 0.18).max(18.0);
        back = back
            .rounded_rect_corners([x, TOP, pin, line - TOP], [pin / 4.0, pin / 4.0, 0.0, 0.0], theme::pin_track())
            .rect([x - 1.0, line, pin + 2.0, key_top - line], theme::pin_hole());
        let height = base - driver - TOP;
        let wire: Vec<[f32; 2]> = (0..=10)
            .map(|q| [x + pin * if q % 2 == 1 { 0.88 } else { 0.12 }, TOP + q as f32 * height / 10.0])
            .collect();
        let taper = (pin * 0.45).min((tip - base) * 0.3);
        let body = Path::new()
            .move_to([x, base])
            .line_to([x + pin, base])
            .line_to([x + pin, tip - taper])
            .line_to([x + pin * 0.76, tip])
            .line_to([x + pin * 0.24, tip])
            .line_to([x, tip - taper])
            .close();
        front = front
            .stroke(wire, 1.0, theme::lock_spring())
            .rect_gradient([x, base - driver, pin, driver], shine(theme::pin_secret()))
            .fill_path(&body, one.color)
            .fill_path_gradient(&body, volume());
    }

    let mut edge = vec![[MARGIN / 2.0, key_top + blade * 0.55], [start - blade * 0.1, key_top + 2.0]];
    for (k, cut) in cuts.iter().enumerate() {
        let x = start + k as f32 * pitch;
        edge.push([x + pitch * 0.27, key_top + cut]);
        edge.push([x + pitch * 0.73, key_top + cut]);
        if let Some(next) = cuts.get(k + 1) {
            edge.push([x + pitch, key_top + (cut.min(*next) - pitch * 0.24).max(0.0)]);
        }
    }
    edge.extend([[end, key_top], [end + radius, key_top], [end + radius, key_top + blade], [start, key_top + blade]]);
    let key = Path::new().polygon(edge);
    let center = [end + radius, key_top + blade * 0.5];
    let head = Path::arc(center, radius, 0.0, std::f32::consts::TAU).close();
    let hole = Path::arc([center[0] + bow * 0.24, center[1]], bow * 0.1, 0.0, std::f32::consts::TAU).close();
    let metal = Gradient::linear_angle(
        std::f32::consts::PI,
        [(0.0, Color::srgb(0xC9CCCC)), (0.4, theme::metal()), (1.0, Color::srgb(0x7D8080))],
    );
    front = front
        .fill_path_gradient(&key, metal.clone())
        .rect([start, key_top + blade * 0.7, end - start, 2.0], theme::lock_spring())
        .fill_path_gradient(&head, metal)
        .fill_path(&hole, theme::surface_identity());
    el().key("lock-row")
        .size(width, height)
        .clip_soft(0.0)
        .a11y_hidden()
        .child(canvas(back).size(width, height).absolute(0.0, 0.0))
        .child(canvas(front).size(width, height).absolute(0.0, 0.0))
}

fn shine(base: Color) -> Gradient {
    Gradient::linear_angle(std::f32::consts::FRAC_PI_2, [(0.0, base), (0.32, Color::srgb(0x565656)), (0.65, base)])
}

/// A key blade whose teeth follow the characters of a password.
pub fn cut_key(width: f32, height: f32, password: &str) -> El {
    let chars: Vec<char> = password.chars().collect();
    let cell = ((width - 48.0) / chars.len().max(1) as f32).min(32.0);
    let start = 24.0;
    let mut edge = vec![[0.0, 8.0], [start, 8.0]];
    for (k, c) in chars.iter().enumerate() {
        let x = start + k as f32 * cell;
        // The cut only hints at the character: many characters share a depth.
        let depth = 8.0 + (*c as u32 % 6) as f32 / 5.0 * height * 0.42;
        edge.extend([[x + cell * 0.22, depth], [x + cell * 0.78, depth], [x + cell, 8.0]]);
    }
    let last = start + chars.len() as f32 * cell;
    edge.extend([[last + 20.0, 8.0], [last + 44.0, height * 0.55], [last + 20.0, height], [0.0, height]]);
    let blade = Path::new().polygon(edge);
    let metal = Gradient::linear_angle(
        std::f32::consts::PI,
        [(0.0, Color::srgb(0xF6E3BD)), (0.45, theme::pin_password()), (1.0, Color::srgb(0xC9A66C))],
    );
    let shape = Shape::new()
        .fill_path_gradient(&blade, metal)
        .rect([0.0, height * 0.78, last, 3.0], theme::surface_identity().alpha(0.25));
    canvas(shape)
        .key("cut-key")
        .size(width, height)
        .a11y_hidden()
        .frame_motion(Curve::tween(0.24, Easing::EASE_OUT))
}

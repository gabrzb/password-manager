use std::f32::consts::{PI, TAU};

use rune::{Color, El, FillRule, LineCap, LineJoin, Path, Shape, StrokeStyle, canvas, el};

use super::lock::{chance, wave};
use crate::ui::theme;
use crate::ui::unlocking::Pose;

type Point = [f32; 2];

const LEFT: f32 = 0.36;
pub const HEIGHT: f32 = 0.64;

struct Pen {
    shape: Shape,
    /// Where the part being drawn has slid to.
    shift: Point,
}

impl Pen {
    fn at(&self, [x, y]: Point) -> Point {
        [self.shift[0] + x, self.shift[1] + y]
    }

    fn path(&self, points: &[Point]) -> Path {
        Path::new().polygon(points.iter().map(|point| self.at(*point)).collect::<Vec<_>>())
    }

    fn draw(&mut self, with: impl FnOnce(Shape) -> Shape) {
        self.shape = with(std::mem::take(&mut self.shape));
    }

    fn poly(&mut self, points: &[Point], color: Color) {
        let path = self.path(points);
        self.draw(|shape| shape.fill_path(&path, color));
    }

    /// A polygon whose corners are rounded by `round`.
    fn soft(&mut self, points: &[Point], round: f32, color: Color) {
        let path = self.path(points);
        let style = StrokeStyle::new().with_join(LineJoin::Round);
        let width = round * 2.0;
        self.draw(|shape| shape.fill_path(&path, color).stroke_path_styled(&path, width, &style, color));
    }

    fn pierced(&mut self, points: &[Point], hole: Option<&[Point]>, color: Color) {
        let Some(hole) = hole else { return self.poly(points, color) };
        let mut path = self.path(points);
        for (k, point) in hole.iter().enumerate() {
            let point = self.at(*point);
            path = if k == 0 { path.move_to(point) } else { path.line_to(point) };
        }
        let path = path.close();
        self.draw(|shape| shape.fill_path_with(&path, FillRule::EvenOdd, color));
    }

    fn line(&mut self, points: &[Point], width: f32, cap: LineCap, color: Color) {
        let mut path = Path::new().move_to(self.at(points[0]));
        for point in &points[1..] {
            path = path.line_to(self.at(*point));
        }
        let style = StrokeStyle::new().with_cap(cap).with_join(LineJoin::Round);
        self.draw(|shape| shape.stroke_path_styled(&path, width, &style, color));
    }

    fn spring(&mut self, [x, y, width, height]: [f32; 4], turns: f32, stroke: f32, color: Color) {
        let [x, y] = self.at([x, y]);
        self.draw(|shape| wave(shape, [x, y, width, height], turns, stroke, color));
    }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> [Point; 4] {
    [[x, y], [x + width, y], [x + width, y + height], [x, y + height]]
}

fn arc(center: Point, [rx, ry]: [f32; 2], from: f32, to: f32, steps: usize) -> impl Iterator<Item = Point> {
    (0..=steps).map(move |k| {
        let angle = from + (to - from) * k as f32 / steps as f32;
        [center[0] + rx * angle.cos(), center[1] + ry * angle.sin()]
    })
}

fn rounded(x: f32, y: f32, width: f32, height: f32, [top, bottom]: [f32; 2]) -> Vec<Point> {
    let (right, low) = (x + width, y + height);
    let mut points = Vec::with_capacity(36);
    for (center, radius, from) in [
        ([x + top, y + top], top, PI),
        ([right - top, y + top], top, PI * 1.5),
        ([right - bottom, low - bottom], bottom, 0.0),
        ([x + bottom, low - bottom], bottom, PI * 0.5),
    ] {
        points.extend(arc(center, [radius, radius], from, from + PI / 2.0, 8));
    }
    points
}

struct Padlock {
    center: f32,
    unit: f32,
    top: f32,
    width: f32,
    height: f32,
    metal: Color,
    groove: Color,
}

impl Padlock {
    fn new(width: f32, height: f32, metal: Color, groove: Color) -> Self {
        let unit = (height * 0.34).min(width * 0.5);
        Padlock { center: width / 2.0, unit, top: height * 0.28, width: unit, height: unit * 0.84, metal, groove }
    }

    fn bottom(&self) -> f32 {
        self.top + self.height
    }

    fn blade(&self) -> f32 {
        self.height * 0.56
    }

    fn shackle(&self, pen: &mut Pen, pop: f32, swing: f32) {
        let (reach, thick) = (self.unit * 0.31, self.unit * 0.135);
        let lift = pop * self.unit * 0.2;
        let bend = self.top - self.unit * 0.2 - lift;
        // The long leg stays in the body and the whole arch swings around it.
        let axis = self.center - reach;
        let facing = (swing * PI * 0.8).cos();
        let turned = |[x, y]: Point| [axis + (x - axis) * facing, y];
        let mut points = vec![[axis, self.top + self.unit * 0.2]];
        points.extend(arc([self.center, bend], [reach, reach], PI, TAU, 40).map(turned));
        points.push(turned([self.center + reach, self.top + self.unit * 0.12 - lift]));
        pen.line(&points, thick, LineCap::Butt, self.metal);
    }

    fn body(&self, pen: &mut Pen) {
        let (x, round) = (self.center - self.width / 2.0, self.unit * 0.13);
        for side in [-1.0, 1.0] {
            let collar = rect(self.center + side * self.unit * 0.31 - self.unit * 0.1, self.top - self.unit * 0.035, self.unit * 0.2, self.unit * 0.06);
            pen.poly(&collar, theme::pin_misaligned());
        }
        let entry = self.unit * 0.17;
        pen.poly(&rect(self.center - entry, self.bottom() - 1.0, entry * 2.0, self.unit * 0.036), theme::pin_misaligned());
        pen.poly(&rounded(x, self.top, self.width, self.height, [round, round]), theme::pin_password());
        let band = self.unit * 0.035;
        for edge in [x + self.unit * 0.1, x + self.width - self.unit * 0.1 - band] {
            pen.poly(&rounded(edge, self.top + self.unit * 0.13, band, self.height - self.unit * 0.26, [band / 2.0; 2]), theme::pin_misaligned());
        }
    }

    fn key(&self, pen: &mut Pen, inside: f32, turn: f32, withdrawn: f32) {
        let unit = self.unit;
        let blade = self.blade();
        let shoulder = self.bottom() + unit * 0.045 + (1.0 - inside) * (blade + unit * 0.02) + withdrawn * unit * 2.6;
        let tip = shoulder - blade;
        // Seen from the front, turning only narrows it, down to the thickness of the metal.
        let facing = |thickness: f32| turn.cos().abs().max(thickness);
        let (half, narrow) = (unit * 0.055, facing(0.36));
        let x = |offset: f32| self.center + offset * narrow;
        let mut edge = vec![[x(-half), shoulder], [x(-half), tip + half], [x(0.0), tip]];
        const CUTS: usize = 5;
        let step = (blade - half) / CUTS as f32;
        for k in 0..CUTS {
            let y = tip + half + k as f32 * step;
            let cut = half * (0.25 + 0.75 * chance(k, 11.0));
            edge.extend([[x(half), y], [x(half - cut), y + step * 0.35], [x(half - cut), y + step * 0.6]]);
        }
        edge.push([x(half), shoulder]);
        pen.poly(&edge, self.metal);
        pen.line(&[[x(-half * 0.35), shoulder], [x(-half * 0.35), tip + half * 2.0]], unit * 0.018 * narrow, LineCap::Butt, self.groove);

        let (radius, flat) = (unit * 0.2, facing(0.2));
        let neck = unit * 0.09;
        pen.soft(&rect(self.center - unit * 0.1 * facing(0.3), shoulder, unit * 0.2 * facing(0.3), neck), unit * 0.012, self.metal);
        let center = [self.center, shoulder + neck + radius * 0.86];
        let bow: Vec<Point> = arc(center, [radius * flat, radius], 0.0, TAU, 64).collect();
        let ring: Vec<Point> =
            arc([center[0], center[1] + radius * 0.4], [radius * 0.27 * flat, radius * 0.27], 0.0, TAU, 40).collect();
        pen.pierced(&bow, (flat > 0.3).then_some(&ring[..]), self.metal);
    }
}

struct Cutaway {
    left: f32,
    right: f32,
    height: f32,
    line: f32,
    pitch: f32,
    pan: f32,
}

impl Cutaway {
    const RAMP: f32 = 0.62;

    fn new(width: f32, height: f32, pose: &Pose) -> Self {
        let left = (width * LEFT).round();
        let pitch = ((width - left) / 15.0).clamp(46.0, 72.0);
        let seen = (width - left) / pitch - 3.0;
        let pan = (pose.key - seen).max(0.0) * pitch * (1.0 - pose.aligned);
        // Once open, the view backs off until every pin of the password fits.
        let fit = pose.teeth.map_or(pitch, |teeth| pitch.min((width - left) / (teeth as f32 + 1.6)));
        let pitch = pitch + (fit - pitch) * pose.aligned;
        Cutaway { left, right: width, height, line: (height * 0.52).round(), pitch, pan }
    }

    fn below(&self) -> f32 {
        self.height - self.line
    }

    fn blade_top(&self) -> f32 {
        self.line + self.below() * 0.24
    }

    fn blade_bottom(&self) -> f32 {
        self.line + self.below() * 0.82
    }

    fn deepest(&self) -> f32 {
        self.below() * 0.22
    }

    fn pin_x(&self, k: usize) -> f32 {
        self.left + self.pitch * (k as f32 + 0.9) - self.pan
    }

    /// Height of the key's edge under `tooth`, counted from the tip. None ahead of the tip.
    fn edge(&self, tooth: f32) -> Option<f32> {
        if tooth < -Self::RAMP {
            return None;
        }
        let near = tooth.round().max(0.0) as usize;
        let cut = (near.saturating_sub(1)..=near + 1)
            .map(|j| self.cut(j) - self.deepest() / 0.34 * ((tooth - j as f32).abs() - 0.16).max(0.0))
            .fold(0.0, f32::max);
        let blade = self.blade_bottom() - self.blade_top();
        let ramp = blade * 0.55 * ((-0.2 - tooth) / (Self::RAMP - 0.2)).max(0.0);
        Some(self.blade_top() + cut.max(ramp))
    }

    fn cut(&self, tooth: usize) -> f32 {
        self.deepest() * (0.1 + 0.9 * chance(tooth, 5.0))
    }

    fn tooth_under(&self, pin: f32, key: f32) -> f32 {
        key - 1.0 - pin
    }

    /// The lock opens along the line where its pins meet. It goes on behind the padlock, which slides away.
    fn draw(&self, pen: &mut Pen, pose: &Pose, [up, down]: [Point; 2]) {
        let width = self.right - self.left;
        pen.shift = up;
        pen.poly(&rect(0.0, 0.0, self.right, self.line), theme::surface_secret());
        pen.shift = down;
        pen.poly(&rect(0.0, self.line, self.right, self.below()), theme::surface_identity());
        let axis = (self.blade_top() + self.blade_bottom()) / 2.0;
        let turn = pose.turn;
        let rolled = |y: f32| axis + (y - axis) * turn.cos();
        let keyway = (self.blade_bottom() - axis) * turn.cos().max(0.12) + 6.0;
        pen.poly(&rect(0.0, axis - keyway, self.right, keyway * 2.0), theme::pin_hole());

        let pin = (self.pitch * 0.66).round();
        let driver = self.line * 0.17;
        let first = (self.pan / self.pitch).floor() as usize;
        let shown = first..first + (width / self.pitch).ceil() as usize + 2;
        let brass = mix(theme::pin_password(), theme::pin_misaligned(), pose.refused);
        let rest = self.blade_top() + self.deepest() * 1.3;
        let mut tips = Vec::new();
        for k in shown {
            let x = self.pin_x(k) - pin / 2.0;
            let spare = pose.teeth.is_some_and(|teeth| k >= teeth);
            let ink = if spare { 1.0 - pose.aligned } else { 1.0 };
            if ink <= 0.0 {
                continue;
            }
            let bottom = self.edge(self.tooth_under(k as f32, pose.key)).map_or(rest, |edge| edge.min(rest));
            let length = self.blade_top() - self.line + self.deepest() * (0.2 + 0.7 * chance(k, 7.0));
            let free = bottom - length - if spare { pose.aligned * self.line * 0.2 } else { 0.0 };
            let top = if spare { free } else { free + (self.line - free) * pose.aligned };

            pen.shift = up;
            pen.poly(&rect(x, 0.0, pin, self.line), theme::pin_track().alpha(ink));
            if turn < 1.5 {
                let (hole, end) = (rolled(self.line), rolled(rest + 4.0));
                pen.shift = down;
                pen.poly(&rect(x, hole, pin, (end - hole).max(0.0)), theme::pin_hole().alpha(ink));
            }
            pen.shift = up;
            let seat = if pose.teeth.is_some() && turn > 0.0 { top.min(self.line) } else { top };
            pen.spring([x + pin * 0.12, 0.0, pin * 0.76, (seat - driver).max(4.0)], 5.0, 3.0, theme::spring_line().alpha(ink));
            pen.poly(&rounded(x, seat - driver, pin, driver, [3.0, 1.0]), theme::pin_secret_division().alpha(ink));
            tips.push((x, top, bottom, ink));
        }

        pen.shift = down;
        self.key(pen, pose.key, axis, turn);
        for (x, top, bottom, ink) in tips {
            let (high, low) = (rolled(top), rolled(bottom + 3.0));
            let round = (pin / 2.0).min((low - high).max(0.0) / 2.0) * turn.cos().max(0.0);
            if low - high > 0.5 {
                pen.poly(&rounded(x, high, pin, low - high, [1.0_f32.min(round), round]), brass.alpha(ink));
            }
            // Turned towards the viewer, the pins show their round tops.
            let face = turn.sin();
            if face > 0.05 && pose.teeth.is_some() {
                let disc: Vec<Point> = arc([x + pin / 2.0, high], [pin / 2.0, pin / 2.0 * face], 0.0, TAU, 32).collect();
                let core: Vec<Point> = arc([x + pin / 2.0, high], [pin * 0.26, pin * 0.26 * face], 0.0, TAU, 28).collect();
                pen.poly(&disc, brass.alpha(ink));
                pen.poly(&core, theme::pin_misaligned().alpha(ink));
            }
        }
    }

    fn key(&self, pen: &mut Pen, key: f32, axis: f32, turn: f32) {
        const DETAIL: f32 = 12.0;
        let flat = turn.cos().max(0.12);
        let squash = |y: f32| axis + (y - axis) * flat;
        let place = |tooth: f32| self.left + self.pitch * (key - 1.0 - tooth + 0.9) - self.pan;
        let tip = place(-Self::RAMP);
        if tip <= self.left {
            return;
        }
        let last = (place(0.0) / self.pitch).max(-Self::RAMP);
        let mut edge = Vec::new();
        let steps = ((last + Self::RAMP) * DETAIL).ceil().max(1.0) as usize;
        for k in 0..=steps {
            let tooth = -Self::RAMP + (last + Self::RAMP) * k as f32 / steps as f32;
            edge.extend(self.edge(tooth).map(|y| [place(tooth), squash(y)]));
        }
        let low = self.blade_bottom();
        edge.push([0.0, squash(low)]);
        let chamfer = (tip - self.left).min(self.pitch * 0.42);
        edge.push([tip - chamfer, squash(low)]);
        pen.poly(&edge, theme::metal());
        let groove = low - (low - self.blade_top()) * 0.24;
        let end = tip - self.pitch * 0.8;
        if end > self.left {
            pen.line(&[[0.0, squash(groove)], [end, squash(groove)]], 7.0 * flat, LineCap::Round, theme::spring_line());
        }
    }
}

fn mix(from: Color, to: Color, share: f32) -> Color {
    if share <= 0.0 { from } else { from.mix(to, share.min(1.0)) }
}

/// The padlock takes the whole key only once open, so it never tells how long the password is.
pub fn lock_scene(width: f32, height: f32, pose: &Pose) -> El {
    let art = (height * HEIGHT).round();
    let padlock = Padlock::new(width * LEFT, art, theme::metal(), theme::spring_line());
    let cutaway = Cutaway::new(width, art, pose);
    let apart = pose.apart;
    let (up, down, aside) = ([0.0, -cutaway.line * apart], [0.0, (height - cutaway.line) * apart], [-cutaway.left * apart, 0.0]);
    let mut pen = Pen { shape: Shape::new(), shift: down };

    pen.poly(&rect(0.0, art, width, height - art), theme::surface_identity());
    cutaway.draw(&mut pen, pose, [up, down]);
    pen.shift = aside;
    pen.poly(&rect(0.0, 0.0, cutaway.left, art), theme::surface_navigation());
    padlock.shackle(&mut pen, pose.pop, pose.swing);
    let partly = 0.86 * (1.0 - 0.86_f32.powf(pose.key));
    let inside = partly + (1.0 - partly) * pose.aligned;
    if pose.withdrawn < 1.0 {
        padlock.key(&mut pen, inside, pose.turn, pose.withdrawn);
    }
    padlock.body(&mut pen);
    el().key("lock-scene")
        .size(width, height)
        .clip_soft(0.0)
        .a11y_hidden()
        .child(canvas(pen.shape).size(width, height).absolute(0.0, 0.0))
}

/// The padlock by itself: locked with the key out, or open with the key in.
pub fn padlock(width: f32, height: f32, open: bool) -> El {
    let padlock = Padlock::new(width, height, theme::spring_line(), theme::metal());
    let mut pen = Pen { shape: Shape::new(), shift: [0.0, 0.0] };
    let share = if open { 1.0 } else { 0.0 };
    padlock.shackle(&mut pen, share, share);
    padlock.key(&mut pen, share, 0.0, 0.0);
    padlock.body(&mut pen);
    canvas(pen.shape).key("padlock").size(width, height).a11y_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::unlocking::Unlocking;

    #[test]
    fn every_pin_rests_on_the_key_and_never_jumps_while_it_slides() {
        let lock = Cutaway::new(1280.0, 486.0, &Unlocking::default().pose());
        let rest = lock.blade_top() + lock.deepest() * 1.3;
        for pin in 0..4 {
            let height = |key: f32| lock.edge(lock.tooth_under(pin as f32, key)).map_or(rest, |edge| edge.min(rest));
            let mut before = height(0.0);
            assert_eq!(before, rest);
            for step in 1..=8000 {
                let now = height(step as f32 / 1000.0);
                assert!((now - before).abs() < 0.6, "pin {pin} jumps from {before} to {now} at {step}");
                before = now;
            }
            assert_eq!(height(pin as f32 + 3.0), lock.blade_top() + lock.cut(2));
        }
    }

    #[test]
    fn a_long_password_keeps_the_tip_in_sight() {
        for key in [1.0, 12.0, 40.0, 100.0] {
            let typing = Pose { key, ..Unlocking::default().pose() };
            let open = Pose { teeth: Some(key as usize), aligned: 1.0, ..typing };
            for pose in [typing, open] {
                let lock = Cutaway::new(1280.0, 486.0, &pose);
                let tip = lock.pin_x(0) + (key - 1.0) * lock.pitch;
                assert!(tip > lock.left && tip < lock.right, "{key}: {tip}");
                assert!(pose.teeth.is_none() || lock.pin_x(0) > lock.left);
            }
        }
    }
}

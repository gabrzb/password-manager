use std::f32::consts::{PI, TAU};

use rune::{Color, El, LineCap, canvas};

use super::pen::{self, Pen, Point, chance};
use crate::ui::theme;

/// Width of the list at the left of the padlock where vaults are chosen.
pub const VAULT_SIDE: f32 = 540.0;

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

    fn on_secret(width: f32, height: f32) -> Self {
        Padlock::new(width, height, theme::spring_line(), theme::metal())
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
        points.extend(pen::arc([self.center, bend], [reach, reach], PI, TAU, 40).map(turned));
        points.push(turned([self.center + reach, self.top + self.unit * 0.12 - lift]));
        pen.line(&points, thick, LineCap::Butt, self.metal);
    }

    fn body(&self, pen: &mut Pen) {
        let (x, round) = (self.center - self.width / 2.0, self.unit * 0.13);
        for side in [-1.0, 1.0] {
            let collar = pen::rect(self.center + side * self.unit * 0.31 - self.unit * 0.1, self.top - self.unit * 0.035, self.unit * 0.2, self.unit * 0.06);
            pen.poly(&collar, theme::pin_misaligned());
        }
        let entry = self.unit * 0.17;
        pen.poly(&pen::rect(self.center - entry, self.bottom() - 1.0, entry * 2.0, self.unit * 0.036), theme::pin_misaligned());
        pen.poly(&pen::rounded(x, self.top, self.width, self.height, [round, round]), theme::pin_password());
        let band = self.unit * 0.035;
        for edge in [x + self.unit * 0.1, x + self.width - self.unit * 0.1 - band] {
            pen.poly(&pen::rounded(edge, self.top + self.unit * 0.13, band, self.height - self.unit * 0.26, [band / 2.0; 2]), theme::pin_misaligned());
        }
    }

    fn key(&self, pen: &mut Pen, inside: f32) {
        let unit = self.unit;
        let blade = self.blade();
        let shoulder = self.bottom() + unit * 0.045 + (1.0 - inside) * (blade + unit * 0.02);
        let tip = shoulder - blade;
        let half = unit * 0.055;
        let x = |offset: f32| self.center + offset;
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
        pen.line(&[[x(-half * 0.35), shoulder], [x(-half * 0.35), tip + half * 2.0]], unit * 0.018, LineCap::Butt, self.groove);

        let (radius, neck) = (unit * 0.2, unit * 0.09);
        pen.soft(&pen::rect(self.center - unit * 0.1, shoulder, unit * 0.2, neck), unit * 0.012, self.metal);
        let center = [self.center, shoulder + neck + radius * 0.86];
        let bow: Vec<Point> = pen::arc(center, [radius, radius], 0.0, TAU, 64).collect();
        let ring: Vec<Point> =
            pen::arc([center[0], center[1] + radius * 0.4], [radius * 0.27, radius * 0.27], 0.0, TAU, 40).collect();
        pen.pierced(&bow, &ring, self.metal);
    }
}

/// The padlock of the list of vaults: locked with the key out, or open with the key in.
pub fn padlock(width: f32, height: f32, open: bool) -> El {
    let padlock = Padlock::on_secret(width, height);
    let mut pen = Pen::new();
    let share = if open { 1.0 } else { 0.0 };
    padlock.shackle(&mut pen, share, share);
    padlock.key(&mut pen, share);
    padlock.body(&mut pen);
    canvas(pen.shape).key("padlock").size(width, height).a11y_hidden()
}

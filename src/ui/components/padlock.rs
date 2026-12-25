use std::f32::consts::{PI, TAU};

use rune::{El, LineCap, canvas};

use super::pen::{self, Pen};
use crate::ui::theme;

/// Width of the list at the left of the padlock where vaults are chosen.
pub const VAULT_SIDE: f32 = 540.0;

struct Padlock {
    center: f32,
    unit: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl Padlock {
    fn new(width: f32, height: f32) -> Self {
        let unit = (height * 0.34).min(width * 0.5);
        // The shackle rises above the body, so the body sits a little below the middle.
        Padlock { center: width / 2.0, unit, top: height / 2.0 - unit * 0.13, width: unit, height: unit * 0.84 }
    }

    fn bottom(&self) -> f32 {
        self.top + self.height
    }

    fn shackle(&self, pen: &mut Pen) {
        let (reach, thick) = (self.unit * 0.31, self.unit * 0.135);
        let bend = self.top - self.unit * 0.2;
        let mut points = vec![[self.center - reach, self.top + self.unit * 0.2]];
        points.extend(pen::arc([self.center, bend], [reach, reach], PI, TAU, 40));
        points.push([self.center + reach, self.top + self.unit * 0.2]);
        pen.line(&points, thick, LineCap::Butt, theme::spring_line());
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
}

/// The closed padlock beside the list of vaults.
pub fn padlock(width: f32, height: f32) -> El {
    let padlock = Padlock::new(width, height);
    let mut pen = Pen::new();
    padlock.shackle(&mut pen);
    padlock.body(&mut pen);
    canvas(pen.shape).key("padlock").size(width, height).a11y_hidden()
}

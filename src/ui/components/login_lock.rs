use rune::{Color, El, canvas, el};

use super::pen::{Pen, Point, mix, rect, rounded};
use super::pins::{Edge, cut_depths, draw_bow, draw_driver, draw_pin, draw_spring};
use crate::ui::unlocking::Pose;
use crate::ui::{layout, theme};

/// Ceilings of the pins on a phone, below the place of the vault or right below its name.
pub const UNDER_PLACE: f32 = 112.0;
const UNDER_NAME: f32 = 64.0;

/// The lock of the login screen, with a key that takes one more cut for each character typed.
pub struct LoginLock {
    width: f32,
    height: f32,
    /// Where the lock opens.
    pub line: f32,
    /// End of the dark channel that holds the key.
    pub channel: f32,
    pub blade: f32,
    pub blade_height: f32,
    from: f32,
    to: f32,
    bow: f32,
    pub first: f32,
    pub step: f32,
    pin: f32,
    pub slots: usize,
    /// Where the pins hang from: under the name of the vault, or off the page.
    pub ceiling: f32,
    driver: f32,
    raise: f32,
}

impl LoginLock {
    /// `foot` is the height kept free under the lock.
    pub fn new(width: f32, height: f32, foot: f32) -> Self {
        let compact = layout::compact();
        let (above, blade_height, channel) = if compact { (26.0, 92.0, 160.0) } else { (40.0, 126.0, 206.0) };
        let line = (height - channel - foot).max(if compact { 24.0 } else { 200.0 });
        let (from, to, first, step, pin) =
            if compact { (-16.0, width - 4.0, 110.0, 33.0, 24.0) } else { (150.0, width - 128.0, 462.0, 54.0, 36.0) };
        let (driver, raise) = ((line * 0.172).max(14.0), if compact { 34.0 } else { 50.0 });
        let ceilings: &[f32] = if compact && !layout::short() { &[UNDER_PLACE, UNDER_NAME] } else { &[] };
        let ceiling = ceilings.iter().copied().find(|ceiling| line > ceiling + driver + raise * 2.0);
        LoginLock {
            width,
            height,
            line,
            channel: line + channel,
            blade: line + above,
            blade_height,
            from,
            to,
            bow: if compact { 84.0 } else { 126.0 },
            first,
            step,
            pin,
            slots: ((to - blade_height * 0.42 - first) / step) as usize + 1,
            ceiling: ceiling.unwrap_or(-40.0),
            driver,
            raise,
        }
    }

    pub fn axis(&self) -> f32 {
        self.blade + self.blade_height / 2.0
    }

    fn center(&self, slot: usize) -> f32 {
        self.first + slot as f32 * self.step
    }

    /// The parts of the lock, which slide apart when it opens, up and down.
    pub fn parting(&self, pose: &Pose) -> [f32; 2] {
        [-(self.line + 5.0) * pose.apart, (self.height - self.line + self.bow) * pose.apart]
    }

    pub fn view(&self, pose: &Pose, failed: bool) -> El {
        let [up, down] = self.parting(pose);
        let mut pen = Pen::new();
        pen.shift = [0.0, down];
        pen.poly(&rect(0.0, self.line, self.width, self.channel - self.line), theme::pin_hole());
        pen.poly(&rect(0.0, self.channel, self.width, self.height - self.channel), theme::surface_identity());

        pen.shift = [0.0, up];
        pen.poly(&rect(0.0, 0.0, self.width, self.line), theme::surface_secret());
        let brass = if failed { theme::pin_misaligned() } else { theme::pin_password() };
        // A password longer than the lock is wide pushes its first cuts out at the left.
        let pushed = (pose.key - self.slots as f32).max(0.0);
        let edge = self.edge(pose.key, pushed);
        let drawn = |slot: usize| (pose.key - pushed - slot as f32).clamp(0.0, 1.0);
        let place = |slot: usize| {
            let (center, seated) = (self.center(slot), drawn(slot));
            let raise = if failed { self.raise * 1.68 } else { self.raise };
            let lift = if seated > 0.0 { 0.0 } else { pose.lifted * self.raise * 2.0 };
            let base = mix(self.line - raise, self.line, seated) - lift;
            (center, base, mix(self.blade + 2.0, self.blade + edge.depth(center), seated) - lift)
        };
        let round = if self.ceiling > 0.0 { self.pin / 2.0 } else { 0.0 };
        for slot in 0..self.slots {
            let (center, base, tip) = place(slot);
            let track = rounded(center - self.pin / 2.0, self.ceiling, self.pin, self.line - self.ceiling, [round, 0.0]);
            pen.poly(&track, theme::pin_track());
            draw_spring(&mut pen, center, self.pin, self.ceiling, base - self.driver);
            draw_driver(&mut pen, center, self.pin, base, self.driver);
            if drawn(slot) == 0.0 {
                draw_pin(&mut pen, center, self.pin, base, tip, brass);
            }
        }

        // Turned to its side, the key is as thin as its metal.
        let flat = mix(1.0, 0.1, pose.turn);
        pen.scale = [1.0, flat];
        pen.shift = [pose.shake * 8.0, down + self.axis() * (1.0 - flat)];
        for slot in (0..self.slots).filter(|slot| drawn(*slot) > 0.0) {
            let (center, base, tip) = place(slot);
            draw_pin(&mut pen, center, self.pin, base, tip, brass);
        }
        self.key(&mut pen, &edge, theme::pin_hole());
        el().key("lock-scene")
            .size(self.width, self.height)
            .clip_soft(0.0)
            .a11y_hidden()
            .child(canvas(pen.shape).size(self.width, self.height))
    }

    fn edge(&self, key: f32, pushed: f32) -> Edge {
        let cuts = cut_depths(key.ceil() as usize, self.blade_height).into_iter().enumerate();
        let cuts = cuts.filter_map(|(k, cut)| {
            let slot = k as f32 - pushed;
            let seen = (slot + 1.0).clamp(0.0, 1.0) * (key - k as f32).clamp(0.0, 1.0);
            (seen > 0.0).then_some((self.first + slot * self.step, cut * seen))
        });
        Edge { cuts: cuts.collect(), flat: self.pin * 0.2 }
    }

    fn key(&self, pen: &mut Pen, edge: &Edge, hole: Color) {
        let (shoulder, low) = (self.to - self.blade_height * 0.42, self.blade + self.blade_height);
        let mut body: Vec<Point> = edge.line(self.from, shoulder, self.blade);
        body.extend([[self.to, self.axis()], [shoulder, low], [self.from, low]]);
        pen.poly(&body, theme::metal());
        draw_bow(pen, [self.from, self.axis()], self.bow, -1.0, hole);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::unlocking::Unlocking;

    #[test]
    fn the_last_character_of_a_long_password_stays_in_sight() {
        let lock = LoginLock::new(1440.0, 900.0, 174.0);
        assert_eq!((lock.line, lock.slots), (520.0, 15));
        for typed in [1, 15, 16, 40, 100] {
            let pose = Pose { key: typed as f32, ..Unlocking::default().pose() };
            let edge = lock.edge(pose.key, (pose.key - lock.slots as f32).max(0.0));
            let last = edge.cuts.last().unwrap().0;
            assert_eq!(last, lock.center(typed.min(lock.slots) - 1), "{typed}");
            assert!(edge.cuts.len() <= lock.slots + 1);
        }
    }
}

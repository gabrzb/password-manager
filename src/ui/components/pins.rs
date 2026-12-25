use rune::{Color, El, LineCap, canvas, el};

use super::pen::{Pen, Point, chance, rect, rounded};
use crate::ui::theme;

const TIP: f32 = 0.42;
/// Half the flat end of a pin, and of the bottom of a cut, in pin widths.
const FLAT: f32 = 0.2;

pub struct Pin {
    pub color: Color,
    pub misaligned: bool,
}

/// Depth of each cut in a key whose blade is `height` tall.
pub fn cut_depths(count: usize, height: f32) -> Vec<f32> {
    let mut level = 3_i32;
    (0..count)
        .map(|k| {
            level = (level + [-2, -1, -1, 1, 1, 2][(chance(k, 1.0) * 6.0) as usize % 6]).clamp(1, 6);
            level as f32 / 6.0 * height * 0.4
        })
        .collect()
}

/// The edge of a key, cut at 45 degrees around each of the `(center, depth)` places.
pub struct Edge {
    pub cuts: Vec<(f32, f32)>,
    /// Half the flat bottom of a cut.
    pub flat: f32,
}

impl Edge {
    pub fn depth(&self, x: f32) -> f32 {
        self.cuts.iter().fold(0.0, |depth, (center, cut)| depth.max(cut - ((x - center).abs() - self.flat).max(0.0)))
    }

    /// Points along the edge at `top`, with one at each corner.
    pub fn line(&self, from: f32, to: f32, top: f32) -> Vec<Point> {
        let mut corners = vec![from, to];
        for (k, (center, cut)) in self.cuts.iter().enumerate() {
            corners.extend([-self.flat - cut, -self.flat, self.flat, self.flat + cut].map(|off| center + off));
            if let Some((next, other)) = self.cuts.get(k + 1) {
                corners.push((center + cut + next - other) / 2.0);
            }
        }
        corners.retain(|x| (from..=to).contains(x));
        corners.sort_by(f32::total_cmp);
        corners.into_iter().map(|x| [x, top + self.depth(x)]).collect()
    }
}

pub fn draw_pin(pen: &mut Pen, center: f32, width: f32, base: f32, tip: f32, color: Color) {
    let (half, flat, side) = (width / 2.0, width * FLAT, (tip - width * 0.3).max(base));
    let outline = [
        [center - half, base],
        [center + half, base],
        [center + half, side],
        [center + flat, tip],
        [center - flat, tip],
        [center - half, side],
    ];
    pen.poly(&outline, color);
}

pub fn draw_spring(pen: &mut Pen, center: f32, width: f32, top: f32, bottom: f32) {
    let line: Vec<Point> = (0..=64)
        .map(|q| {
            let t = q as f32 / 64.0;
            [center + width * 0.32 * (t * 4.0 * std::f32::consts::TAU).sin(), top + 4.0 + (bottom - top - 4.0) * t]
        })
        .collect();
    pen.line(&line, (width * 0.07).clamp(1.5, 3.0), LineCap::Round, theme::spring_line());
}

pub fn draw_driver(pen: &mut Pen, center: f32, width: f32, base: f32, height: f32) {
    pen.poly(&rect(center - width / 2.0, base - height, width, height), theme::pin_secret_division());
}

/// The bow with its hole towards the end of the key, at the side `away` points to.
pub fn draw_bow(pen: &mut Pen, center: Point, radius: f32, away: f32, hole: Color) {
    pen.disc(center, radius, theme::metal());
    pen.disc([center[0] + away * radius * 0.45, center[1]], radius * 0.24, hole);
}

/// The lock of the home page: one pin for each entry, on a key that comes in from the side of its bow.
pub struct VaultLock {
    /// Where the key starts and where its bow is centered.
    pub from: f32,
    pub to: f32,
    pub line: f32,
    pub ceiling: f32,
    pub blade: f32,
    pub height: f32,
    pub bow: f32,
    pub first: f32,
    pub step: f32,
    pub pin: f32,
    pub raise: f32,
    pub driver: f32,
    pub slots: usize,
    /// The key hangs from top to bottom, with its pins at the left.
    pub upright: bool,
}

impl VaultLock {
    pub fn center(&self, k: usize) -> f32 {
        self.first + k as f32 * self.step
    }

    fn edge(&self, pins: &[Pin]) -> Edge {
        let cuts = cut_depths(pins.len(), self.height).into_iter().zip(pins).enumerate();
        let cuts = cuts.map(|(k, (cut, pin))| (self.center(k), if pin.misaligned { 0.0 } else { cut })).collect();
        Edge { cuts, flat: self.pin * FLAT }
    }

    /// Where a pin stops over the key, which is still `slide` away from its place.
    fn rest(&self, edge: &Edge, center: f32, slide: f32) -> f32 {
        let flat = self.pin * FLAT;
        [-flat, 0.0, flat].into_iter().fold(self.blade + self.height * 0.4, |rest, off| {
            let x = center + off - slide;
            let shoulder = self.from + self.height * TIP;
            rest.min(if x <= self.from {
                rest
            } else if x < shoulder {
                self.blade + self.height / 2.0 * (shoulder - x) / (shoulder - self.from)
            } else {
                self.blade + edge.depth(x)
            })
        })
    }

    pub fn view(&self, size: [f32; 2], pins: &[Pin], slide: f32) -> El {
        let mut pen = Pen { upright: self.upright, ..Pen::new() };
        let edge = self.edge(pins);
        for k in 0..self.slots.max(pins.len()) {
            let round = if self.upright { 0.0 } else { self.pin / 2.0 };
            let x = self.center(k) - self.pin / 2.0;
            pen.poly(&rounded(x, self.ceiling, self.pin, self.line - self.ceiling, [round, 0.0]), theme::pin_track());
        }
        for (k, pin) in pins.iter().enumerate() {
            let center = self.center(k);
            let tip = self.rest(&edge, center, slide);
            let cut = if pin.misaligned { self.raise } else { edge.cuts[k].1 };
            let base = tip - (self.blade - self.line) - cut;
            if !self.upright {
                draw_spring(&mut pen, center, self.pin, self.ceiling, base - self.driver);
            }
            draw_driver(&mut pen, center, self.pin, base, self.driver);
            draw_pin(&mut pen, center, self.pin, base, tip, pin.color);
        }
        if self.upright { pen.shift[1] = slide } else { pen.shift[0] = slide }
        let mut body = vec![[self.from, self.blade + self.height / 2.0]];
        body.extend(edge.line(self.from + self.height * TIP, self.to, self.blade));
        body.extend([[self.to, self.blade + self.height], [self.from + self.height * TIP, self.blade + self.height]]);
        pen.poly(&body, theme::metal());
        let bow = [self.to, self.blade + self.height / 2.0];
        if self.upright {
            // The button for a new entry goes where the hole would be.
            pen.disc(bow, self.bow, theme::metal());
        } else {
            draw_bow(&mut pen, bow, self.bow, 1.0, theme::surface_identity());
        }
        let [width, height] = size;
        el().key("lock-row").size(width, height).a11y_hidden().child(canvas(pen.shape).size(width, height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pin_rides_the_key_without_entering_it_and_ends_in_its_cut() {
        let lock = VaultLock {
            from: 20.0, to: 1066.0, line: 500.0, ceiling: 296.0, blade: 548.0, height: 92.0, bow: 110.0,
            first: 76.0, step: 102.0, pin: 48.0, raise: 58.0, driver: 32.0, slots: 9, upright: false,
        };
        let pins: Vec<Pin> = (0..9).map(|k| Pin { color: theme::metal(), misaligned: k < 3 }).collect();
        let edge = lock.edge(&pins);
        for slide in 0..1200 {
            for k in 0..9 {
                let (center, slide) = (lock.center(k), slide as f32);
                let tip = lock.rest(&edge, center, slide);
                for off in -9..=9 {
                    let x = center + off as f32 - slide;
                    let over = x <= lock.from + lock.height * TIP || lock.blade + edge.depth(x) >= tip - 1.0;
                    assert!(over, "pin {k} enters the key at {slide}");
                }
            }
        }
        for (k, (center, cut)) in edge.cuts.iter().enumerate() {
            assert_eq!(lock.rest(&edge, *center, 0.0), lock.blade + cut, "pin {k}");
        }
    }
}

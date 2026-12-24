/// The cut edge of a key and the pins that rest on it. Lengths along the key are in teeth,
/// counted from the first one behind the tip; depths go down from the back of the blade.
pub struct Bite {
    cuts: Vec<f32>,
    /// Depth that a cut reaches at most: with `REACH`, it sets the slope of every side.
    deepest: f32,
    /// Width of the cuts, from 1 when they fill the space between teeth.
    grain: f32,
    /// The tip starts at the first point, which is lower than any hanging pin, and rises to the back.
    tip: [[f32; 2]; 2],
}

const FLAT: f32 = 0.1;
const REACH: f32 = 0.62;

fn height(line: &[[f32; 2]], at: f32) -> Option<f32> {
    let next = line.iter().position(|point| point[0] > at)?;
    let ([t0, d0], [t1, d1]) = (*line.get(next.checked_sub(1)?)?, line[next]);
    Some(d0 + (d1 - d0) * (at - t0) / (t1 - t0))
}

impl Bite {
    pub fn new(cuts: Vec<f32>, deepest: f32, grain: f32, tip: [[f32; 2]; 2]) -> Self {
        Bite { cuts, deepest, grain, tip }
    }

    fn slope(&self) -> f32 {
        self.deepest / (REACH * self.grain)
    }

    fn flat(&self) -> f32 {
        FLAT * self.grain
    }

    fn depth(&self, at: f32) -> f32 {
        let near = at.round().max(0.0) as usize;
        let [[start, low], [end, _]] = self.tip;
        let ramp = low * (end - at) / (end - start);
        (near.saturating_sub(1)..=near + 1)
            .filter_map(|k| Some(self.cuts.get(k)? - self.slope() * ((at - k as f32).abs() - self.flat()).max(0.0)))
            .fold(ramp.max(0.0), f32::max)
    }

    /// The whole edge, with a point at each corner, up to `end`.
    pub fn line(&self, end: f32) -> Vec<[f32; 2]> {
        let slope = self.slope();
        let [[start, low], [back, _]] = self.tip;
        let fall = low / (back - start);
        let mut corners = vec![start, back, end];
        for (k, cut) in self.cuts.iter().enumerate() {
            let (at, half) = (k as f32, self.flat() + cut / slope);
            corners.extend([at - half, at - self.flat(), at + self.flat(), at + half]);
            if let Some(next) = self.cuts.get(k + 1) {
                corners.push(at + 0.5 + (cut - next) / (2.0 * slope));
            }
            // Where the tip meets each part of the cut.
            corners.push(back - cut / fall);
            corners.push((fall * back - cut + slope * (at - self.flat())) / (fall + slope));
            if fall != slope {
                corners.push((fall * back - cut - slope * (at + self.flat())) / (fall - slope));
            }
        }
        corners.retain(|at| (start..=end).contains(at));
        corners.sort_by(f32::total_cmp);
        corners.dedup();
        corners.into_iter().map(|at| [at, self.depth(at)]).collect()
    }

    /// How much higher than its point the pin is, `off` its middle.
    fn chamfer(&self, off: f32) -> f32 {
        self.slope() * (off.abs() - self.flat()).max(0.0)
    }

    /// Depth where the point of a pin stops when lowered onto `line`, or None ahead of the key.
    /// Both shapes are made of straight parts, so the first touch is at a corner of one of them.
    pub fn rest(&self, line: &[[f32; 2]], at: f32, half: f32) -> Option<f32> {
        let of_pin = [-half, -self.flat().min(half), self.flat().min(half), half]
            .into_iter()
            .filter_map(|off| Some(height(line, at + off)? + self.chamfer(off)));
        let of_key = line
            .iter()
            .filter(|point| (point[0] - at).abs() <= half)
            .map(|point| point[1] + self.chamfer(point[0] - at));
        of_pin.chain(of_key).reduce(f32::min)
    }

    /// Outline of a pin from `top` down to its point at `bottom`.
    pub fn pin(&self, at: f32, half: f32, top: f32, bottom: f32) -> [[f32; 2]; 6] {
        let flat = self.flat().min(half);
        let side = (bottom - self.chamfer(half)).max(top);
        [[at - half, top], [at + half, top], [at + half, side], [at + flat, bottom], [at - flat, bottom], [at - half, side]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::components::lock::chance;

    #[test]
    fn a_pin_touches_the_key_and_never_enters_it() {
        for (half, grain) in [(0.04, 1.0), (0.2, 0.7), (0.05, 0.1), (0.33, 1.0), (0.36, 1.0)] {
            let cuts = (0..14).map(|k| 50.0 * chance(k, 5.0)).collect();
            let bite = Bite::new(cuts, 50.0, grain, [[-0.62, 74.0], [-0.2, 0.0]]);
            let line = bite.line(16.0);
            let mut before: Option<f32> = None;
            for step in 0..=14_000 {
                let at = 13.0 - step as f32 / 1000.0;
                let Some(bottom) = bite.rest(&line, at, half) else { continue };
                let gap = (0..=200)
                    .map(|k| half * (k as f32 / 100.0 - 1.0))
                    .filter(|off| at + off > -0.62)
                    .map(|off| bite.depth(at + off) - (bottom - bite.chamfer(off)))
                    .fold(f32::MAX, f32::min);
                assert!(gap > -0.01, "pin {half} enters by {gap} at {at}");
                assert!(gap < 1.0, "pin {half} floats {gap} over the key at {at}");
                let steepest = bite.slope().max(74.0 / 0.42) / 1000.0;
                assert!(before.is_none_or(|before| (bottom - before).abs() < steepest + 0.01), "pin {half} jumps at {at}");
                before = Some(bottom);
            }
            for k in 0..14 {
                let seated = bite.rest(&line, k as f32, half).unwrap();
                assert!((seated - 50.0 * chance(k, 5.0)).abs() < 0.01, "pin {k} does not reach its cut");
            }
        }
    }
}

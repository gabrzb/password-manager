use std::f32::consts::{FRAC_PI_2, TAU};
use std::ops::RangeInclusive;

use rune::tok::TextStyle;
use rune::{
    Curve, El, ElementShader, LineCap, Path, Shape, ShaderUniforms, Spring, TextAnchor, TextPath, canvas, el, text,
};

use crate::ui::{layout, theme};

const SPIN: Spring = Spring::new(0.5, 0.1);
/// Share of the rim that lines of letters may fill.
const ROOM: f32 = 0.69;
const LINE: f32 = 1.12;
/// Average width of a small letter, in font sizes.
const LETTER: f32 = 0.56;

/// A safe dial so large that only its top shows. The password is engraved on the rim, and the
/// scale inside it turns to bring the length under the index.
#[derive(Clone, Copy)]
pub struct Dial {
    width: f32,
    /// Size of the drawing next to the one it was designed at.
    size: f32,
    center: [f32; 2],
    plate: f32,
    rim: f32,
    scale: f32,
    knob: f32,
    font: f32,
    cell: f32,
    numbers: f32,
}

/// The marks of the scale, and the one under the index.
pub struct Scale {
    pub marks: RangeInclusive<usize>,
    pub value: usize,
    /// Marks from one number to the next.
    pub every: usize,
    /// Angle between two marks.
    pub step: f32,
}

impl Dial {
    /// The dial that fills the page of the current window.
    pub fn on_page() -> Self {
        let (width, height) = (layout::page_width(), layout::size().1);
        let half = width / 2.0;
        // Plate, rim and scale, from the outside in.
        let (top, size, bands, drop, font, cell, numbers) = if layout::compact() {
            (62.0, 1.0, [14.0, 110.0, 56.0], half * 0.36, 32.0, 35.0, 16.0)
        } else {
            let size = (height / 900.0).clamp(0.7, 1.5);
            let top = if size < 1.0 { (88.0 - (900.0 - height) * 0.2).max(40.0) } else { 88.0 * size };
            let drop = (height * 0.321).min(half * 0.482);
            (top, size, [30.0, 124.0, 78.0].map(|band| band * size), drop, 48.0 * size, 60.0 * size, 20.0 * size)
        };
        // The edge of the knob leaves the page `drop` below its top.
        let knob = (half * half + drop * drop) / (2.0 * drop);
        let scale = knob + bands[2];
        let rim = scale + bands[1];
        let plate = rim + bands[0];
        Dial { width, size, center: [half, top + plate], plate, rim, scale, knob, font, cell, numbers }
    }

    pub fn size(&self) -> f32 {
        self.size
    }

    /// Where the knob starts, and the room for the controls with it.
    pub fn knob_top(&self) -> f32 {
        self.center[1] - self.knob
    }

    /// Where the drawing ends: under it the page is all knob.
    pub fn ground(&self) -> f32 {
        self.center[1].min(layout::size().1)
    }

    /// Areas of the page where the dial can be grabbed: over the knob, and in steps down its sides.
    pub fn grips(&self) -> Vec<[f32; 4]> {
        const STEPS: usize = 8;
        let (top, half) = (self.knob_top(), self.width / 2.0);
        let drop = self.knob - (self.knob.powi(2) - half.powi(2)).max(0.0).sqrt();
        let high = drop / STEPS as f32;
        let mut all = vec![[0.0, 0.0, self.width, top]];
        for k in 0..STEPS {
            let y = top + k as f32 * high;
            let wide = half - (self.knob.powi(2) - (self.center[1] - y).powi(2)).max(0.0).sqrt();
            all.extend([[0.0, y, wide, high], [self.width - wide, y, wide, high]]);
        }
        all
    }

    /// Angle of a point of the page, clockwise from the top.
    pub fn angle(&self, x: f32, y: f32) -> f32 {
        (x - self.center[0]).atan2(self.center[1] - y)
    }

    pub fn holds(&self, x: f32, y: f32) -> bool {
        (self.knob..=self.plate).contains(&(x - self.center[0]).hypot(y - self.center[1]))
    }

    #[cfg(test)]
    pub fn on_scale(&self, angle: f32) -> [f32; 2] {
        let radius = (self.scale + self.knob) / 2.0;
        [self.center[0] + radius * angle.sin(), self.center[1] - radius * angle.cos()]
    }

    /// `turned` is how far the hand holding the scale is from its value.
    pub fn view(&self, secret: &str, by_words: bool, scale: &Scale, turned: f32, held: bool) -> El {
        let [cx, cy] = self.center;
        let height = self.ground();
        let layer = |shape: Shape| canvas(shape).absolute(0.0, 0.0).size(self.width, height);
        let disc = |radius: f32| Path::arc(self.center, radius, 0.0, TAU).close();
        let rings = Shape::new()
            .fill_path(&disc(self.plate), theme::pin_setting())
            .fill_path(&disc(self.rim), theme::pin_password())
            .fill_path(&disc(self.scale), theme::pin_misaligned());
        let radii = [self.plate, self.rim, self.scale, self.knob];
        let lathe = ElementShader::new(include_str!("lathe.wgsl"))
            .uniforms(ShaderUniforms::new().vec2(self.center).vec4(radii).f32(self.size));
        let half = (self.scale - self.knob) * 0.17;
        let top = cy - self.scale;
        let index = Path::new().polygon(vec![
            [cx - half, top - half * 1.25],
            [cx + half, top - half * 1.25],
            [cx, top + half * 0.25],
        ]);
        el().key("dial")
            .absolute(0.0, 0.0)
            .size(self.width, height)
            .clip_soft(0.0)
            .a11y_hidden()
            .child(layer(rings).key("rings").shader(lathe))
            .children(self.marks(scale, turned, held, height))
            .child(layer(self.grip()).key("knob"))
            .children(self.letters(secret, by_words, height))
            .child(layer(Shape::new().fill_path(&index, theme::text_on_pin())).key("index"))
    }

    fn marks(&self, scale: &Scale, turned: f32, held: bool, height: f32) -> Vec<El> {
        let [cx, cy] = self.center;
        let band = self.scale - self.knob;
        let motion = if held { Curve::Instant } else { Curve::Spring(SPIN) };
        let turn = turned - scale.value as f32 * scale.step;
        let (least, most) = (*scale.marks.start(), *scale.marks.end());
        let major = |k: usize| k == least || k == most || k.is_multiple_of(scale.every);
        let lines = scale.marks.clone().fold(Shape::new(), |shape, k| {
            let (sin, cos) = (k as f32 * scale.step).sin_cos();
            let at = |radius: f32| [cx + radius * sin, cy - radius * cos];
            let (length, width) = if major(k) { (0.36, 4.0) } else { (0.24, 2.5) };
            let (from, to) = (self.scale - band * length, self.scale - band * 0.08);
            shape.line(at(from), at(to), width * self.size, LineCap::Round, theme::text_on_pin())
        });
        let lines = canvas(lines)
            .key("marks")
            .absolute(0.0, 0.0)
            .size(self.width, height)
            .origin(cx / self.width, cy / height)
            .rotate(turn)
            .rotate_motion(motion);
        let (wide, high) = (self.numbers * 3.0, self.numbers * 1.3);
        let y = cy - self.knob - band * 0.36 - high / 2.0;
        let numbers = scale.marks.clone().filter(|k| major(*k)).map(|k| {
            el().key(format!("number-{k}"))
                .absolute(cx - wide / 2.0, y)
                .size(wide, high)
                .origin(0.5, (cy - y) / high)
                .rotate(turn + k as f32 * scale.step)
                .rotate_motion(motion)
                .child(
                    text(k.to_string())
                        .font(TextStyle::new(self.numbers, 400.0))
                        .color(theme::text_on_pin())
                        .size(wide, high)
                        .align(rune::Align::Center)
                        .align_y(rune::Align::Center),
                )
        });
        std::iter::once(lines).chain(numbers).collect()
    }

    fn grip(&self) -> Shape {
        let ridges = (self.knob / self.size * 0.21).round();
        let steps = ridges as usize * 8;
        let edge: Vec<[f32; 2]> = (0..steps)
            .map(|k| {
                let angle = TAU * k as f32 / steps as f32;
                let radius = self.knob + 3.0 * self.size * (angle * ridges).cos();
                [self.center[0] + radius * angle.sin(), self.center[1] - radius * angle.cos()]
            })
            .collect();
        Shape::new().fill_path(&Path::new().polygon(edge), theme::surface_identity())
    }

    fn letters(&self, secret: &str, by_words: bool, height: f32) -> Vec<El> {
        let band = self.rim - self.scale;
        let middle = self.scale + band * 0.56;
        let reach = ((self.width / 2.0 - layout::margin()) / middle).min(1.0).asin();
        let (rows, font) = fit(secret, by_words, 2.0 * reach * middle, band * ROOM, self.font);
        let engraved = |line: &str, radius: f32, angle: f32, half: f32| {
            let top = angle - FRAC_PI_2;
            text(line.to_string())
                .font(TextStyle::new(font, 400.0))
                .color(theme::text_on_pin())
                .absolute(0.0, 0.0)
                .size(self.width, height)
                .text_path(
                    TextPath::arc(self.center, radius, top - half, top + half)
                        .anchor(TextAnchor::Middle)
                        .start_offset_frac(0.5)
                        .baseline_offset(font * 0.33),
                )
        };
        let mut all = Vec::new();
        for (k, line) in rows.iter().enumerate() {
            let radius = middle + font * LINE * ((rows.len() - 1) as f32 / 2.0 - k as f32);
            if by_words {
                all.push(engraved(line, radius, 0.0, FRAC_PI_2));
                continue;
            }
            let count = line.chars().count() as f32;
            let cell = (2.0 * reach * middle / count).min(self.cell).min(font * 1.45);
            for (at, c) in line.chars().enumerate() {
                let angle = (at as f32 - (count - 1.0) / 2.0) * cell / radius;
                all.push(engraved(&c.to_string(), radius, angle, cell / radius));
            }
        }
        all
    }
}

/// Splits the password into the lines that let its letters be largest, and gives their size.
fn fit(secret: &str, by_words: bool, width: f32, height: f32, largest: f32) -> (Vec<String>, f32) {
    let count = secret.chars().count().max(1);
    (1..=4)
        .map(|lines| {
            let mut longest = count.div_ceil(lines);
            let mut rows = split(secret, by_words, longest);
            while rows.len() > lines {
                longest += 1;
                rows = split(secret, by_words, longest);
            }
            let letter = if by_words { LETTER } else { 1.25 };
            let widest = rows.iter().map(|row| row.chars().count()).max().unwrap_or(1) as f32;
            let room = if lines == 1 { largest } else { height / (lines as f32 * LINE) };
            (rows, largest.min(room).min(width / (widest * letter)))
        })
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
        .unwrap_or_default()
}

fn split(secret: &str, by_words: bool, longest: usize) -> Vec<String> {
    let parts: Vec<String> = if by_words {
        secret.split_inclusive('-').map(Into::into).collect()
    } else {
        secret.chars().map(Into::into).collect()
    };
    let mut rows = vec![String::new()];
    for part in parts {
        let row = rows.last_mut().unwrap();
        if row.is_empty() || row.chars().count() + part.chars().count() <= longest {
            row.push_str(&part);
        } else {
            rows.push(part);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_is_engraved_once_and_in_order() {
        let words = "cadastro-oficina-leme-vacina-iogurte-pneu";
        for width in [300.0, 1200.0] {
            for secret in ["48392057", "mT7rKq2vXw9LbZ4hNs6JpYc3Gd8fRk5WtBe7Hu2P", words] {
                let (rows, font) = fit(secret, secret == words, width, 85.0, 48.0);
                assert_eq!(rows.concat(), secret);
                assert!(font > 9.0 && font * LINE * rows.len() as f32 <= 86.0, "{font} {rows:?}");
            }
        }
        assert_eq!(fit("48392057", false, 1200.0, 85.0, 48.0).0.len(), 1);
        assert!(split(words, true, 17).iter().all(|row| row.ends_with('-') || row.ends_with("pneu")));
    }
}

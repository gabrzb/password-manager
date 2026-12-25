use std::f32::consts::{PI, TAU};

use rune::{Color, FillRule, LineCap, LineJoin, Path, Shape, StrokeStyle};

pub type Point = [f32; 2];

/// Draws in its own coordinates, which `shift` and `scale` place on the canvas.
pub struct Pen {
    pub shape: Shape,
    pub shift: Point,
    pub scale: Point,
    /// Swaps the axes, so a key drawn from left to right hangs from top to bottom.
    pub upright: bool,
}

impl Pen {
    pub fn new() -> Self {
        Pen { shape: Shape::new(), shift: [0.0, 0.0], scale: [1.0, 1.0], upright: false }
    }

    fn at(&self, [x, y]: Point) -> Point {
        let [x, y] = if self.upright { [y, x] } else { [x, y] };
        [self.shift[0] + x * self.scale[0], self.shift[1] + y * self.scale[1]]
    }

    fn trace(&self, path: Path, points: &[Point]) -> Path {
        points.iter().enumerate().fold(path, |path, (k, point)| {
            if k == 0 { path.move_to(self.at(*point)) } else { path.line_to(self.at(*point)) }
        })
    }

    fn draw(&mut self, with: impl FnOnce(Shape) -> Shape) {
        self.shape = with(std::mem::take(&mut self.shape));
    }

    pub fn poly(&mut self, points: &[Point], color: Color) {
        let path = self.trace(Path::new(), points).close();
        self.draw(|shape| shape.fill_path(&path, color));
    }

    /// A polygon whose corners are rounded by `round`.
    pub fn soft(&mut self, points: &[Point], round: f32, color: Color) {
        let path = self.trace(Path::new(), points).close();
        let style = StrokeStyle::new().with_join(LineJoin::Round);
        let width = round * 2.0 * self.scale[0];
        self.draw(|shape| shape.fill_path(&path, color).stroke_path_styled(&path, width, &style, color));
    }

    pub fn pierced(&mut self, points: &[Point], hole: &[Point], color: Color) {
        let path = self.trace(self.trace(Path::new(), points).close(), hole).close();
        self.draw(|shape| shape.fill_path_with(&path, FillRule::EvenOdd, color));
    }

    pub fn disc(&mut self, center: Point, radius: f32, color: Color) {
        self.poly(&arc(center, [radius, radius], 0.0, TAU, 72).collect::<Vec<_>>(), color);
    }

    pub fn line(&mut self, points: &[Point], width: f32, cap: LineCap, color: Color) {
        let path = self.trace(Path::new(), points);
        let style = StrokeStyle::new().with_cap(cap).with_join(LineJoin::Round);
        let width = width * self.scale[0];
        self.draw(|shape| shape.stroke_path_styled(&path, width, &style, color));
    }

    pub fn dashed(&mut self, points: &[Point], width: f32, dash: f32, color: Color) {
        let path = self.trace(Path::new(), points).close();
        let style = StrokeStyle::new().with_dash_array([dash, dash * 0.8]);
        self.draw(|shape| shape.stroke_path_styled(&path, width, &style, color));
    }
}

pub fn rect(x: f32, y: f32, width: f32, height: f32) -> [Point; 4] {
    [[x, y], [x + width, y], [x + width, y + height], [x, y + height]]
}

pub fn arc(center: Point, [rx, ry]: [f32; 2], from: f32, to: f32, steps: usize) -> impl Iterator<Item = Point> {
    (0..=steps).map(move |k| {
        let angle = from + (to - from) * k as f32 / steps as f32;
        [center[0] + rx * angle.cos(), center[1] + ry * angle.sin()]
    })
}

pub fn rounded(x: f32, y: f32, width: f32, height: f32, [top, bottom]: [f32; 2]) -> Vec<Point> {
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

pub fn mix(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

pub fn chance(k: usize, seed: f64) -> f32 {
    let s = ((k + 1) as f64 * 127.1 + seed * 311.7).sin() * 43_758.5453;
    (s - s.floor()) as f32
}

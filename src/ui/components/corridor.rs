use rune::{Color, El, canvas};

use super::pen::{Pen, rect};

/// A frame of the corridor: how much of it shows over the next one, and at its sides.
pub struct Frame {
    pub tone: Color,
    pub top: f32,
    pub left: f32,
    pub right: f32,
    pub floor: f32,
}

/// Where a frame is: left, top, right and bottom.
pub type Place = [f32; 4];

/// The place of each frame, and at last the end of the corridor.
pub fn places([width, height]: [f32; 2], frames: &[Frame]) -> Vec<Place> {
    let mut all = vec![[0.0, 0.0, width, height]];
    for (k, frame) in frames.iter().enumerate() {
        let [left, top, right, bottom] = all[k];
        all.push([left + frame.left, top + frame.top, right - frame.right, bottom - frame.floor]);
    }
    all
}

/// Frames one inside the other, joined by walls and a floor. `lined` draws the edge of each one.
pub fn corridor([width, height]: [f32; 2], frames: &[Frame], end: Color, lined: bool) -> El {
    let places = places([width, height], frames);
    // Colors are mixed in linear light, where a share of black looks smaller than it is.
    let shade = |tone: Color, by: f32| tone.mix(Color::BLACK, 1.0 - (1.0 - by).powf(2.2));
    let mut pen = Pen::new();
    for (frame, pair) in frames.iter().zip(places.windows(2)) {
        let ([l, t, r, b], [x, y, right, low]) = (pair[0], pair[1]);
        pen.poly(&rect(l, t, r - l, b - t), frame.tone);
        pen.poly(&[[r, t], [r, b], [right, low], [right, y]], shade(frame.tone, 0.2));
        pen.poly(&[[l, t], [l, b], [x, low], [x, y]], shade(frame.tone, 0.1));
        pen.poly(&[[l, b], [r, b], [right, low], [x, low]], shade(frame.tone, 0.32));
    }
    let [l, t, r, b] = places[frames.len()];
    pen.poly(&rect(l, t, r - l, b - t), end);
    if lined {
        for (frame, [l, t, r, b]) in frames.iter().zip(&places[1..]) {
            let edge = frame.tone.mix(Color::WHITE, 0.12);
            for side in [
                rect(*l, *t, r - l, 1.0),
                rect(*l, b - 1.0, r - l, 1.0),
                rect(*l, *t, 1.0, b - t),
                rect(r - 1.0, *t, 1.0, b - t),
            ] {
                pen.poly(&side, edge);
            }
        }
    }
    canvas(pen.shape).size(width, height).a11y_hidden()
}

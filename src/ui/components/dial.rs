use std::f32::consts::{PI, TAU};

use rune::{Color, Curve, El, LineCap, Path, Shape, Spring, canvas, el};

use crate::ui::theme;

const SPIN: Spring = Spring::new(0.7, 0.2);

/// A safe dial with one mark for each character. `held` follows the hand with no spring.
pub fn dial(size: f32, marks: usize, turned: f32, held: bool) -> El {
    let c = size / 2.0;
    let disc = |radius: f32| Path::arc([c, c], c * radius, 0.0, TAU).close();
    let motion = if held { Curve::Instant } else { Curve::Spring(SPIN) };
    let plate = Shape::new()
        .fill_path(&disc(1.0), theme::pin_setting())
        .fill_path(&disc(0.86), theme::pin_password())
        .fill_path(&disc(0.5), theme::pin_misaligned());
    let mut all = el().key("dial").size(size, size).a11y_hidden().child(
        canvas(plate).size(size, size).absolute(0.0, 0.0),
    );
    for k in 0..marks {
        let long = k % 5 == 0;
        let (inner, width) = if long { (0.6, 0.034) } else { (0.7, 0.022) };
        let mark = Shape::new().line(
            [c, c * 0.2],
            [c, c * (1.0 - inner)],
            c * width,
            LineCap::Round,
            theme::text_on_pin(),
        );
        all = all.child(
            canvas(mark)
                .key(format!("mark-{k}"))
                .size(size, size)
                .absolute(0.0, 0.0)
                .rotate(turned + TAU * k as f32 / marks as f32)
                .rotate_motion(motion),
        );
    }
    let index = Path::new().polygon(vec![
        [c - c * 0.055, c * 0.02],
        [c + c * 0.055, c * 0.02],
        [c, c * 0.125],
    ]);
    all.child(
        canvas(knob(c, theme::pin_secret(), theme::pin_setting()))
            .key("knob")
            .size(size, size)
            .absolute(0.0, 0.0)
            .rotate(turned)
            .rotate_motion(motion),
    )
    .child(canvas(Shape::new().fill_path(&index, theme::text_on_pin())).size(size, size).absolute(0.0, 0.0))
}

fn knob(c: f32, grip: Color, bar: Color) -> Shape {
    const RIDGES: usize = 24;
    const STEPS: usize = RIDGES * 8;
    let edge: Vec<[f32; 2]> = (0..STEPS)
        .map(|k| {
            let angle = TAU * k as f32 / STEPS as f32;
            let radius = c * (0.4 + 0.012 * (angle * RIDGES as f32).cos());
            [c + radius * angle.cos(), c + radius * angle.sin()]
        })
        .collect();
    let (half, reach) = (c * 0.075, c * 0.27);
    let mut handle = Vec::with_capacity(34);
    for (y, from) in [(c - reach, PI), (c + reach, 0.0)] {
        handle.extend((0..=16).map(|k| {
            let angle = from + PI * k as f32 / 16.0;
            [c + half * angle.cos(), y + half * angle.sin()]
        }));
    }
    Shape::new().fill_path(&Path::new().polygon(edge), grip).fill_path(&Path::new().polygon(handle), bar)
}

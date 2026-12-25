use std::f32::consts::TAU;

use rune::tok::TextStyle;
use rune::{Curve, El, LineCap, Spring, Tx, canvas, col, el, icon, row, text};

use super::pen::{Pen, Point, mix, rect, rounded};
use super::rules::{PHRASE_HINT, rule_label, rules};
use super::field::DOTS;
use super::{Side, field, switch};
use crate::core::crypto;
use crate::ui::state::State;
use crate::ui::theme;
use crate::ui::unlocking::Door;
use crate::ui::{icons, layout};

/// Size the room of the safe is drawn for. Everything in it grows or shrinks together.
const ROOM: Point = [1060.0, 900.0];
const CAVITY: [f32; 4] = [88.0, 84.0, 884.0, 696.0];
const DOOR: [f32; 4] = [100.0, 96.0, 620.0, 672.0];
/// Distance from the hinge to the door.
const HINGE: f32 = 24.0;
const THICK: f32 = 28.0;
const EYE: f32 = 2400.0;
const OPEN: f32 = 128.0;
const BOLT: Spring = Spring::new(0.38, 0.0);
const TURN: Spring = Spring::new(0.45, 0.2);

/// The safe where a vault is created. Its door is the form, and each rule of the password is a bolt.
pub struct Safe {
    side: f32,
    width: f32,
    height: f32,
    unit: f32,
    shift: Point,
}

impl Safe {
    pub fn new() -> Self {
        let (width, height) = layout::size();
        let side = (width * 0.264).min(380.0);
        let unit = ((width - side) / ROOM[0]).min(height / ROOM[1]);
        // The floor stays at the bottom of the window.
        let shift = [side + (width - side - ROOM[0] * unit) / 2.0, height - ROOM[1] * unit];
        Safe { side, width, height, unit, shift }
    }

    pub fn side(&self) -> f32 {
        self.side
    }

    fn place(&self, [x, y, width, height]: [f32; 4]) -> [f32; 4] {
        [self.shift[0] + x * self.unit, self.shift[1] + y * self.unit, width * self.unit, height * self.unit]
    }

    fn font(&self, size: f32) -> TextStyle {
        TextStyle::new((size * self.unit).max(13.0), 400.0)
    }

    /// Where the page of the vault is seen inside the safe, as `(x, y, scale)`.
    fn page(&self) -> (f32, f32, f32) {
        let [x, y, width, height] = self.place(CAVITY);
        let scale = width / self.width;
        (x, y + (height - self.height * scale) / 2.0, scale)
    }

    /// Moves everything so that, at the end, the page inside the safe fills the window.
    fn camera(&self, near: f32) -> (f32, f32, f32) {
        let (x, y, scale) = self.page();
        let zoom = mix(1.0, 1.0 / scale, near);
        (-x * zoom * near, -y * zoom * near, zoom)
    }

    /// Where the page behind the door is drawn, as `(x, y, scale)`.
    pub fn page_seen(&self, door: &Door) -> (f32, f32, f32) {
        let (x, y, scale) = self.page();
        let (left, top, zoom) = self.camera(door.near);
        (left + x * zoom, top + y * zoom, scale * zoom)
    }

    /// Everything but the page behind the door. `typed` is set in the film, where the form is only a picture.
    pub fn view(&self, state: &State, left: El, door: &Door, typed: Option<usize>) -> El {
        let (x, y, zoom) = self.camera(door.near);
        let password = &state.form.new.text;
        // A strong phrase needs none of the rules, so it says so where they are not all met.
        let phrase = crypto::is_strong_phrase(password) && !rules(password).iter().all(|(_, met)| *met);
        let ready = typed.is_some() || crypto::is_strong_master(password) && *password == state.form.repeat.text;
        let mut world = el()
            .key("safe")
            .absolute(x, y)
            .size(self.width, self.height)
            .origin(0.0, 0.0)
            .scale(zoom)
            .scale_motion(Curve::Instant)
            .frame_motion(Curve::Instant)
            .child(self.body(door));
        // Behind the door by the time it swings.
        let drawn = if door.retracted < 1.0 { 5 } else { 0 };
        let mut bolts = el().key("rules").role("list").absolute(0.0, 0.0).size(self.width, self.height);
        for (k, (label, met)) in rules(password).into_iter().enumerate().take(drawn) {
            let label = match (phrase, k) {
                (false, _) => label,
                (true, 2) => "Senha forte",
                (true, _) => "",
            };
            bolts = bolts.child(self.bolt(k, label, met || phrase || typed.is_some(), door.retracted, typed.is_some()));
        }
        world = world.child(bolts).child(left.absolute(0.0, 0.0).size(self.side, self.height));
        world.children(self.door(state, door, typed, ready))
    }

    fn pen(&self) -> Pen {
        Pen { shift: self.shift, scale: [self.unit; 2], ..Pen::new() }
    }

    fn drawing(&self, pen: Pen) -> El {
        canvas(pen.shape).absolute(0.0, 0.0).size(self.width, self.height).a11y_hidden()
    }

    fn body(&self, door: &Door) -> El {
        let mut pen = self.pen();
        let [left, top, width, height] = CAVITY;
        let hole = rounded(left, top, width, height, [24.0, 24.0]);
        let ajar = door.open > 0.0;
        if ajar {
            // The page is wider than the cavity, so its colors go on above and below it.
            let scale = width / self.width;
            let band = (height - self.height * scale) / 2.0;
            let menu = (self.width - layout::page_width()) * scale;
            for (y, fill) in [(top, theme::surface_secret()), (top + height - band, theme::surface_identity())] {
                // One more unit at each side hides the seams.
                pen.poly(&rect(left - 1.0, y - 1.0, width + 2.0, band + 2.0), fill);
                pen.poly(&rect(left - 1.0, y - 1.0, menu + 1.0, band + 2.0), theme::surface_navigation());
            }
        }
        // The room goes on beyond the part that is drawn for.
        let far = 4000.0;
        pen.pierced(&rect(-far, -far, far * 2.0 + ROOM[0], far + 860.0), &hole, theme::surface_secret());
        pen.poly(&rect(-far, 860.0, far * 2.0 + ROOM[0], far), theme::border_on_secret());
        for foot in [120.0, 820.0] {
            pen.poly(&rounded(foot, 820.0, 120.0, 40.0, [0.0, 8.0]), theme::pin_secret_division());
        }
        pen.pierced(&rounded(40.0, 36.0, 980.0, 792.0, [48.0, 48.0]), &hole, theme::safe());
        for k in 0..5 {
            let x = if ajar { left + width } else { 964.0 };
            pen.poly(&rounded(x, 168.0 + 112.0 * k as f32, 1008.0 - x, 80.0, [10.0, 10.0]), theme::safe_inside());
        }
        for hinge in [168.0, 600.0] {
            let reach = if ajar { left - 64.0 } else { 48.0 };
            pen.poly(&rounded(64.0, hinge, reach, 96.0, [8.0, 8.0]), theme::pin_secret_division());
        }
        if door.light < 1.0 {
            pen.poly(&hole, theme::safe_inside().alpha(1.0 - door.light));
        }
        self.drawing(pen)
    }

    fn bolt(&self, k: usize, label: &'static str, met: bool, retracted: f32, film: bool) -> El {
        let top = 172.0 + 112.0 * k as f32;
        let out = if met { 0.0 } else { -260.0 };
        let [x, y, width, height] = self.place([660.0 + mix(out, -340.0, retracted), top, 342.0, 72.0]);
        let mark = |met: bool, left: f32, ink| {
            let glyph = if met { &icons::CHECK_CIRCLE } else { &icons::CIRCLE };
            row()
                .absolute(left * self.unit, 0.0)
                .h(height)
                .gap(12.0 * self.unit)
                .center_y()
                .child(icon(glyph, (20.0 * self.unit).max(16.0)).color(ink))
                .child(text(label).font(self.font(16.0)).color(ink))
                .a11y_hidden()
        };
        let motion = if film { Curve::Instant } else { Curve::Spring(BOLT) };
        let [slot, _, slot_width, _] = self.place([720.0, top, 268.0, 72.0]);
        let named = !label.is_empty();
        let slot = el()
            .key(format!("rule-{k}"))
            .absolute(slot, y)
            .size(slot_width, height)
            .children((!met && named).then(|| mark(false, 38.0, theme::text_on_safe())));
        let slot = if named { slot.role("listitem").label(rule_label(label, met)) } else { slot };
        let bolt = el()
            .key(format!("bolt-{k}"))
            .absolute(x, y)
            .size(width, height)
            .radius(10.0 * self.unit)
            .fill(theme::pin_setting())
            .frame_motion(motion)
            .children((met && named).then(|| mark(true, 84.0, theme::text_on_pin())));
        el().absolute(0.0, 0.0).size(self.width, self.height).child(slot).child(bolt)
    }

    fn door(&self, state: &State, door: &Door, typed: Option<usize>, ready: bool) -> Vec<El> {
        let unit = self.unit;
        let [x, y, width, height] = self.place(DOOR);
        let angle = (OPEN * door.open).to_radians();
        let mut all = Vec::new();
        if angle > 0.0 {
            all.push(self.door_edge(angle));
        }
        if angle < TAU / 4.0 {
            let front = self.form(state, typed, ready, door.spin).absolute(x, y).size(width, height);
            all.push(if angle > 0.0 {
                front.origin(-HINGE / DOOR[2], 0.5).perspective(EYE * unit).rotate_y(-angle).rotate_y_motion(Curve::Instant)
            } else {
                front
            });
        } else {
            let left = x - (HINGE * 2.0 + DOOR[2]) * unit + THICK * unit * angle.sin();
            let back = self.door_back().absolute(left, y).size(width, height);
            let turned = back.origin(1.0 + HINGE / DOOR[2], 0.5).perspective(EYE * unit);
            all.push(turned.rotate_y(TAU / 2.0 - angle).rotate_y_motion(Curve::Instant).frame_motion(Curve::Instant));
        }
        all
    }

    /// The side of the door that shows its thickness, in perspective.
    fn door_edge(&self, angle: f32) -> El {
        let [left, top, width, height] = DOOR;
        let (hinge, middle, reach) = (left - HINGE, top + height / 2.0, width + HINGE);
        let seen = |depth: f32, y: f32| {
            let near = reach * angle.sin() - depth * angle.cos();
            let grow = EYE / (EYE - near);
            [hinge + (reach * angle.cos() + depth * angle.sin()) * grow, middle + (y - middle) * grow]
        };
        let (high, low) = (top + 20.0, top + height - 20.0);
        let mut pen = self.pen();
        pen.poly(&[seen(0.0, high), seen(THICK, high), seen(THICK, low), seen(0.0, low)], theme::pin_secret_division());
        self.drawing(pen)
    }

    fn door_back(&self) -> El {
        let mut pen = Pen { scale: [self.unit; 2], ..Pen::new() };
        pen.poly(&rounded(0.0, 0.0, DOOR[2], DOOR[3], [20.0, 20.0]), theme::pin_misaligned());
        pen.poly(&rounded(40.0, 40.0, 540.0, 592.0, [12.0, 12.0]), theme::text_on_pin().alpha(0.06));
        for k in 0..5 {
            let y = 76.0 + 112.0 * k as f32;
            pen.poly(&rect(0.0, y, 250.0, 72.0), theme::pin_setting());
            for band in [60.0, 190.0] {
                pen.poly(&rounded(band, y - 12.0, 48.0, 96.0, [8.0, 8.0]), theme::pin_secret_division());
            }
        }
        pen.poly(&rounded(238.0, 64.0, 24.0, 544.0, [8.0, 8.0]), theme::pin_secret_division());
        canvas(pen.shape).key("door-back").a11y_hidden()
    }

    fn form(&self, state: &State, typed: Option<usize>, ready: bool, spin: f32) -> El {
        let unit = self.unit;
        let ink = theme::text_on_pin();
        let form = &state.form;
        let at = |[x, y, width, height]: [f32; 4], one: El| {
            one.absolute(x * unit, y * unit).size(width * unit, height * unit)
        };
        let label = |y: f32, name: &str| {
            at([48.0, y, 524.0, 26.0], row().center_y())
                .child(text(name).font(self.font(14.0)).color(ink).a11y_hidden())
        };
        let boxed = |y: f32, one: El| at([48.0, y, 524.0, 48.0], one.border(1.0, ink));
        let input = |y: f32, key: &str, name: &str, hint: &str, edit, lens| {
            boxed(y, field(Side::Secret, key, None, name, hint, edit, lens))
        };
        let picture = |y: f32, content: String, style| {
            let line = text(content).font(style).color(theme::text_on_secret());
            boxed(y, row().px(12.0).center_y().radius(theme::RADIUS_CONTROL).fill(theme::surface_raised_secret()))
                .child(line)
        };
        let fields = match typed {
            Some(typed) => {
                let dots = "•".repeat(typed.min(26));
                [
                    picture(60.0, form.name.text.clone(), theme::BODY),
                    picture(148.0, dots.clone(), DOTS),
                    picture(236.0, dots, DOTS),
                ]
            }
            None => [
                input(60.0, "name", "Nome do cofre", "Casa", &form.name, |s: &mut State| &mut s.form.name),
                input(148.0, "new", "Senha do cofre", "", &form.new, |s: &mut State| &mut s.form.new),
                input(236.0, "repeat", "Digite a senha de novo", "", &form.repeat, |s: &mut State| &mut s.form.repeat),
            ],
        };
        let reveal = row()
            .absolute(48.0 * unit, 306.0 * unit)
            .gap(12.0 * unit)
            .center_y()
            .child(switch(Side::Secret, "reveal", "Mostrar senha", form.new.is_revealed(), |s, _| {
                let on = !s.form.new.is_revealed();
                s.form.reveal(on);
            }))
            .child(text("Mostrar senha").font(self.font(14.0)).color(ink).a11y_hidden());
        let plate = at([48.0, 436.0, 232.0, 132.0], el())
            .radius(10.0 * unit)
            .fill(theme::pin_setting())
            .child(canvas(self.screws().shape).absolute(0.0, 0.0).size(232.0 * unit, 132.0 * unit).a11y_hidden())
            .child(
                col()
                    .absolute(28.0 * unit, 0.0)
                    .size(190.0 * unit, 132.0 * unit)
                    .justify_center()
                    .child(text(PHRASE_HINT).font(self.font(16.0)).color(ink).wrap()),
            );
        let turned = if ready { TAU / 10.0 } else { 0.0 } + spin * TAU;
        let motion = if typed.is_some() { Curve::Instant } else { Curve::Spring(TURN) };
        let wheel = at([292.0, 364.0, 276.0, 276.0], canvas(self.wheel().shape))
            .key("wheel")
            .rotate(turned)
            .rotate_motion(motion)
            .a11y_hidden();
        let hub = at([360.0, 432.0, 140.0, 140.0], row())
            .key("save")
            .role("button")
            .label("Criar cofre")
            .focusable(true)
            .press_on_return()
            .center()
            .radius(70.0 * unit)
            .fill(if ready { theme::pin_secret() } else { theme::wheel_idle() })
            .focus_ring(3.0, 2.0, ink)
            .child(
                text(if state.busy && typed.is_none() { "Criando" } else { "Criar cofre" })
                    .font(self.font(20.0))
                    .color(theme::text_on_safe())
                    .a11y_hidden(),
            );
        let hub = if state.busy || typed.is_some() {
            hub.disabled(true).focusable(false)
        } else {
            hub.on_press(|s: &mut State, tx: &mut Tx| s.create(tx))
        };
        el().key("door")
            .radius(20.0 * unit)
            .fill(theme::pin_password())
            .child(label(32.0, "Nome do cofre"))
            .child(label(120.0, "Senha do cofre"))
            .child(label(208.0, "Digite a senha de novo"))
            .children(fields)
            .child(reveal)
            .child(plate)
            .child(wheel)
            .child(hub)
    }

    fn wheel(&self) -> Pen {
        let mut pen = Pen { scale: [self.unit; 2], ..Pen::new() };
        let ink = theme::pin_secret_division();
        for k in 0..5 {
            let angle = TAU * k as f32 / 5.0;
            let end = [138.0 + 118.0 * angle.sin(), 138.0 - 118.0 * angle.cos()];
            pen.line(&[[138.0, 138.0], end], 18.0, LineCap::Butt, ink);
            pen.disc(end, 18.0, ink);
        }
        pen
    }

    fn screws(&self) -> Pen {
        let mut pen = Pen { scale: [self.unit; 2], ..Pen::new() };
        for ([x, y], angle) in [([14.0, 14.0], 0.6), ([218.0, 14.0], -0.3), ([14.0, 118.0], -0.9), ([218.0, 118.0], 0.3_f32)] {
            let (dx, dy) = (4.5 * angle.cos(), 4.5 * angle.sin());
            pen.disc([x, y], 6.0, theme::pin_secret_division());
            pen.line(&[[x - dx, y - dy], [x + dx, y + dy]], 1.5, LineCap::Round, theme::pin_setting());
        }
        pen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_ends_with_the_page_filling_the_window() {
        for (width, height) in [(1440.0, 900.0), (1100.0, 660.0), (1920.0, 1080.0)] {
            layout::measure(width, height);
            let safe = Safe::new();
            let (x, y, scale) = safe.page_seen(&Door { near: 1.0, ..Door::default() });
            assert!(x.abs() < 0.01 && y.abs() < 0.01 && (scale - 1.0).abs() < 0.001, "{x} {y} {scale}");
        }
    }
}

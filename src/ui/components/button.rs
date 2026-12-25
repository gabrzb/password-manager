use rune::{Color, El, Icon, icon, row, text};

use crate::ui::dialog::Dialog;
use crate::ui::state::State;
use crate::ui::theme::{self, BODY};
use crate::ui::{icons, layout};

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    PrimaryOnIdentity,
    QuietOnIdentity,
    PrimaryOnSecret,
    QuietOnSecret,
}

struct Look {
    fill: Color,
    hover: Color,
    border: Color,
    ink: Color,
}

fn look(tone: Tone) -> Look {
    let (fill, hover, border, ink) = match tone {
        Tone::PrimaryOnIdentity => (
            theme::action_on_identity(),
            theme::action_on_identity_hover(),
            theme::action_on_identity(),
            theme::text_on_action_identity(),
        ),
        Tone::QuietOnIdentity => (
            theme::surface_raised_identity(),
            theme::border_on_identity(),
            theme::border_on_identity(),
            theme::text_on_identity(),
        ),
        Tone::PrimaryOnSecret => (
            theme::action_on_secret(),
            theme::action_on_secret_hover(),
            theme::action_on_secret(),
            theme::text_on_action_secret(),
        ),
        Tone::QuietOnSecret => (
            theme::surface_raised_secret(),
            theme::border_on_secret(),
            theme::border_on_secret(),
            theme::text_on_secret(),
        ),
    };
    Look { fill, hover, border, ink }
}

fn ring(tone: Tone) -> Color {
    if tone == Tone::QuietOnSecret { theme::focus_on_secret() } else { theme::focus() }
}

pub fn button(tone: Tone, key: &str, glyph: Option<&'static Icon>, label: &str) -> El {
    let look = look(tone);
    let mut button = row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .h(theme::CONTROL_HEIGHT)
        .px(16.0)
        .gap(8.0)
        .center()
        .radius(theme::RADIUS_CONTROL)
        .fill(look.fill)
        .hover_fill(look.hover)
        .border(1.0, look.border)
        .focus_ring(3.0, 1.0, ring(tone));
    if let Some(glyph) = glyph {
        button = button.child(icon(glyph, 18.0).color(look.ink));
    }
    button.child(text(label).font(BODY).color(look.ink).a11y_hidden())
}

pub fn disabled(control: El) -> El {
    control.disabled(true).focusable(false).opacity(0.45)
}

pub fn icon_button(key: &str, glyph: &'static Icon, label: &str, ink: Color) -> El {
    // A finger needs a larger target than a pointer.
    let side = if layout::compact() { 44.0 } else { 32.0 };
    row()
        .key(key)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .press_on_return()
        .size(side, side)
        .center()
        .radius(theme::RADIUS_CONTROL)
        .hover(ink.alpha(0.12))
        .focus_ring(2.0, 0.0, theme::focus())
        .child(icon(glyph, 20.0).color(ink))
}

/// Opens what is worth knowing about the page, over its light half.
pub fn info_button() -> El {
    icon_button("info", &icons::INFO, "Sobre esta página", theme::text_on_secret())
        .size(theme::CONTROL_HEIGHT, theme::CONTROL_HEIGHT)
        .fill(theme::surface_raised_secret())
        .border(1.0, theme::border_on_secret())
        .on_press(|s: &mut State| s.ask(Dialog::Info))
}

/// The main action of a page on a phone, within reach of the thumb.
pub fn round_button(key: &str, glyph: &'static Icon, label: &str) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .size(56.0, 56.0)
        .center()
        .radius(28.0)
        .fill(theme::pin_password())
        .focus_ring(3.0, 1.0, theme::focus())
        .child(icon(glyph, 24.0).color(theme::text_on_pin()))
}

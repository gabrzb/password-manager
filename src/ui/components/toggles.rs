use rune::{El, Spring, Tx, el, row, text};

use super::{Side, button::icon_button};
use crate::ui::{icons, layout};
use crate::ui::state::State;
use crate::ui::theme::{self, BODY};

const QUICK: Spring = Spring::new(0.25, 0.1);

pub fn switch(side: Side, key: &str, label: &str, on: bool, flip: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let (track, knob) = match side {
        Side::Identity => (theme::action_on_identity(), theme::surface_identity()),
        Side::Secret => (theme::action_on_secret(), theme::surface_raised_secret()),
    };
    el().key(key)
        .role("switch")
        .label(label)
        .checked(on)
        .focusable(true)
        .size(44.0, 26.0)
        .radius(13.0)
        .fill(if on { track } else { theme::switch_off() })
        .focus_ring(3.0, 1.0, theme::focus())
        .motion(QUICK)
        .on_press(flip)
        .child(
            el().key("knob")
                .size(20.0, 20.0)
                .absolute(if on { 21.0 } else { 3.0 }, 3.0)
                .radius(10.0)
                .fill(if on { knob } else { theme::surface_raised_secret() }),
        )
}

pub fn segmented<T: Copy + PartialEq + 'static>(
    side: Side,
    key: &str,
    label: &str,
    options: &[(T, &str)],
    current: T,
    choose: fn(&mut State, T),
) -> El {
    let (track, chosen, ink, ink_chosen, ring) = match side {
        Side::Identity => (
            theme::surface_raised_identity(),
            theme::action_on_identity(),
            theme::text_on_identity(),
            theme::text_on_action_identity(),
            theme::focus(),
        ),
        Side::Secret => (
            theme::border_on_secret(),
            theme::surface_raised_secret(),
            theme::text_on_secret(),
            theme::text_on_secret(),
            theme::focus_on_secret(),
        ),
    };
    let mut all = row()
        .key(key)
        .role("radiogroup")
        .label(label)
        .focus_group()
        .gap(4.0)
        .padding(4.0)
        .radius(theme::RADIUS_CONTROL)
        .fill(track);
    for (value, name) in options {
        let (value, on) = (*value, *value == current);
        let mut option = row()
            .key(format!("{key}-{name}"))
            .role("radio")
            .label(*name)
            .checked(on)
            .focusable(true)
            .h(32.0)
            .px(12.0)
            .center()
            .radius(7.0)
            .hover(chosen.alpha(if side == Side::Identity { 0.15 } else { 0.5 }))
            .focus_ring(2.0, 0.0, ring)
            .on_press(move |s: &mut State| choose(s, value))
            .child(text(*name).font(BODY).color(if on { ink_chosen } else { ink }).a11y_hidden());
        if on {
            option = option.fill(chosen);
        }
        if layout::compact() {
            option = option.grow(1.0);
        }
        all = all.child(option);
    }
    all
}

pub fn stepper(
    side: Side,
    key: &str,
    label: &str,
    value: &str,
    step: impl Fn(&mut State, i32) + Clone + 'static,
) -> El {
    let (fill, border, ink) = match side {
        Side::Identity => (theme::surface_raised_identity(), theme::border_on_identity(), theme::text_on_identity()),
        Side::Secret => (theme::surface_raised_secret(), theme::border_on_secret(), theme::text_on_secret()),
    };
    let up = step.clone();
    row()
        .key(key)
        .role("group")
        .label(label)
        .h(44.0)
        .w(196.0)
        .px(4.0)
        .center_y()
        .justify_between()
        .radius(theme::RADIUS_CONTROL)
        .fill(fill)
        .border(1.0, border)
        .child(
            icon_button(&format!("{key}-less"), &icons::MINUS, "Diminuir", ink)
                .on_press(move |s: &mut State| step(s, -1)),
        )
        .child(text(value).font(BODY).color(ink))
        .child(
            icon_button(&format!("{key}-more"), &icons::PLUS, "Aumentar", ink)
                .on_press(move |s: &mut State| up(s, 1)),
        )
}

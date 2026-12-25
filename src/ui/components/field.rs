use rune::{Align, Color, El, Icon, TextEdit, Tx, col, icon, row, text, text_input};

use super::Side;
use crate::ui::icons;
use crate::ui::state::State;
use crate::ui::theme::{self, BODY};

/// The characters of a hidden secret, far enough apart to be counted.
pub const DOTS: rune::tok::TextStyle = rune::tok::TextStyle::new(20.0, 400.0).tracking(8.0);

struct Look {
    fill: Color,
    border: Color,
    ink: Color,
    muted: Color,
    focus: Color,
}

fn look(side: Side) -> Look {
    match side {
        Side::Identity => Look {
            fill: theme::surface_raised_identity(),
            border: theme::border_on_identity(),
            ink: theme::text_on_identity(),
            muted: theme::text_on_identity_muted(),
            focus: theme::focus(),
        },
        Side::Secret => Look {
            fill: theme::surface_raised_secret(),
            border: theme::border_on_secret(),
            ink: theme::text_on_secret(),
            muted: theme::text_on_secret_muted(),
            focus: theme::focus_on_secret(),
        },
    }
}

pub fn field(
    side: Side,
    key: &str,
    glyph: Option<&'static Icon>,
    label: &str,
    hint: &str,
    edit: &TextEdit,
    lens: fn(&mut State) -> &mut TextEdit,
) -> El {
    let look = look(side);
    let mut boxed = row()
        .key(format!("{key}-box"))
        .h(theme::CONTROL_HEIGHT)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(theme::RADIUS_CONTROL)
        .fill(look.fill)
        .border(1.0, look.border)
        .focus_within_ring(2.0, 0.0, look.focus);
    if let Some(glyph) = glyph {
        boxed = boxed.child(icon(glyph, 18.0).color(look.muted));
    }
    let mut input = text_input(edit, if edit.is_secure() && !edit.is_revealed() && !edit.text.is_empty() { DOTS } else { BODY })
        .key(key)
        .label(label)
        .color(look.ink)
        .placeholder(hint, look.muted)
        .grow(1.0)
        .on_submit(|s: &mut State, tx: &mut Tx| s.submit(tx))
        .on_edit(lens);
    input = if edit.is_single_line() {
        // The whole box takes the tap, not only the line of text.
        input.single_line().h_full().align_y(Align::Center)
    } else {
        input.return_inserts_newline(true)
    };
    if edit.is_secure() {
        input = input.animate_edit_layout();
    }
    boxed.child(input)
}

pub fn labeled(side: Side, label: &str, control: El) -> El {
    col()
        .key(format!("labeled-{label}"))
        .gap(6.0)
        .child(text(label).font(BODY).color(look(side).muted).a11y_hidden())
        .child(control)
}

pub fn search_field(side: Side, hint: &str, edit: &TextEdit) -> El {
    field(side, "search", Some(&icons::MAGNIFYING_GLASS), hint, hint, edit, |s| &mut s.search)
}

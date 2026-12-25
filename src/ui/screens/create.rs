use rune::{El, ScrollSpec, Tx, col, el, row, text};

use crate::ui::components::{Safe, Side, Tone, button, disabled, field, labeled, logo, password_rules, switch};
use crate::ui::state::{Screen, State};
use crate::ui::theme::{self, BODY, DISPLAY, HEADLINE};
use crate::ui::unlocking::Door;
use crate::ui::{icons, layout};

const READING: rune::tok::TextStyle = rune::tok::TextStyle::new(15.0, 400.0).lh(22.0);
const LOST: &str =
    "Não existe recuperação de senha. Quem esquecer a senha do cofre perde tudo o que está nele, inclusive nos backups.";

pub fn view(state: &State) -> El {
    if layout::compact() {
        return phone(state);
    }
    match state.unlocking.door() {
        Some((door, typed)) => el()
            .key("film")
            .w_full()
            .h_full()
            .on_press(|s: &mut State, tx: &mut Tx| {
                s.skip_unlocking(tx);
            })
            .child(film(state, &door, typed)),
        None => Safe::new().view(state, side(true), &Door::default(), None),
    }
}

/// The door of the safe opens onto the page of the new vault, which is drawn under this.
pub fn film(state: &State, door: &Door, typed: usize) -> El {
    Safe::new().view(state, side(false), door, Some(typed)).inert().a11y_hidden()
}

fn side(live: bool) -> El {
    let back = button(Tone::QuietOnIdentity, "back", Some(&icons::ARROW_LEFT), "Voltar").h(44.0).w_fit();
    let back = if live { back.on_press(|s: &mut State| s.show(Screen::Vaults)) } else { back };
    col()
        .key("create-side")
        .px(40.0)
        .pt(40.0)
        .pb(40.0)
        .fill(theme::surface_identity())
        .child(logo())
        .child(text("Criar cofre").font(DISPLAY).color(theme::text_on_identity()).wrap().mt(32.0).mb(32.0))
        .child(warning())
        .child(el().grow(1.0))
        .child(back)
}

fn warning() -> El {
    col()
        .key("warning")
        .padding(16.0)
        .radius(theme::RADIUS_SURFACE)
        .fill(theme::pin_misaligned())
        .child(text(LOST).font(READING).color(theme::text_on_pin()).wrap())
}

fn phone(state: &State) -> El {
    let form = &state.form;
    let side = Side::Identity;
    let create = button(Tone::PrimaryOnIdentity, "save", None, if state.busy { "Criando" } else { "Criar cofre" });
    let create = if state.busy {
        disabled(create)
    } else {
        create.on_press(|s: &mut State, tx: &mut Tx| s.create(tx))
    };
    col()
        .key("create-side")
        .w_full()
        .h_full()
        .px(16.0)
        .pt(24.0)
        .pb(24.0)
        .gap(16.0)
        .fill(theme::surface_identity())
        .scroll(ScrollSpec::default())
        .child(text("Criar cofre").font(HEADLINE).color(theme::text_on_identity()))
        .child(warning())
        .child(labeled(
            side,
            "Nome do cofre",
            field(side, "name", None, "Nome do cofre", "Casa", &form.name, |s| &mut s.form.name),
        ))
        .child(labeled(
            side,
            "Senha do cofre",
            field(side, "new", None, "Senha do cofre", "", &form.new, |s| &mut s.form.new),
        ))
        .child(password_rules(side, &form.new.text))
        .child(labeled(
            side,
            "Digite a senha de novo",
            field(side, "repeat", None, "Digite a senha de novo", "", &form.repeat, |s| &mut s.form.repeat),
        ))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(switch(side, "reveal", "Mostrar senha", form.new.is_revealed(), |s, _| {
                    let on = !s.form.new.is_revealed();
                    s.form.reveal(on);
                }))
                .child(text("Mostrar senha").font(BODY).color(theme::text_on_identity()).a11y_hidden()),
        )
        .child(
            row().gap(12.0).pt(8.0).child(create).child(
                button(Tone::QuietOnIdentity, "back", None, "Voltar")
                    .on_press(|s: &mut State| s.show(Screen::Vaults)),
            ),
        )
}

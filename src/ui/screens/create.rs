use rune::{El, ScrollSpec, Tx, col, el, row, text};

use crate::core::crypto;
use crate::ui::components::{Side, Tone, VAULT_SIDE, button, disabled, field, labeled, padlock, switch};
use crate::ui::layout;
use crate::ui::state::{Screen, State};
use crate::ui::theme::{self, BODY, DISPLAY};

pub fn view(state: &State) -> El {
    let (width, height) = layout::size();
    let compact = layout::compact();
    let form = &state.form;
    let strength = if form.new.text.is_empty() {
        "Quatro ou mais palavras que não combinam entre si são fáceis de lembrar e difíceis de adivinhar."
    } else if !crypto::is_strong_master(&form.new.text) {
        "Fraca. Continue digitando."
    } else {
        "Forte."
    };
    let side = Side::Identity;
    let create = button(Tone::PrimaryOnIdentity, "save", None, if state.busy { "Criando" } else { "Criar cofre" });
    let create = if state.busy {
        disabled(create)
    } else {
        create.on_press(|s: &mut State, tx: &mut Tx| s.create(tx))
    };
    let left = col()
        .key("create-side")
        .gap(16.0)
        .fill(theme::surface_identity())
        .child(text("Criar cofre").font(DISPLAY).color(theme::text_on_identity()))
        .child(
            col()
                .key("warning")
                .padding(16.0)
                .radius(theme::RADIUS_SURFACE)
                .fill(theme::pin_misaligned())
                .child(
                    text("Não existe recuperação de senha. Quem esquecer a senha do cofre perde tudo o que está nele, inclusive nos backups.")
                        .font(BODY)
                        .color(theme::text_on_pin())
                        .wrap(),
                ),
        )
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
        .child(text(strength).key("strength").font(BODY).color(theme::text_on_identity_muted()).wrap())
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
        );
    if compact {
        return left.w_full().h_full().px(16.0).pt(24.0).pb(24.0).scroll(ScrollSpec::default());
    }
    let left = left.w(VAULT_SIDE).h_full().px(48.0).justify_center();
    el().w_full()
        .h_full()
        .clip_soft(0.0)
        .fill(theme::surface_secret())
        .child(padlock(width - VAULT_SIDE, height, true).absolute(VAULT_SIDE, 0.0))
        .child(left)
}

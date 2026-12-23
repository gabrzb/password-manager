use rune::{Cx, El, Tx, col, row, text};

use crate::ui::components::{PinState, Side, Tone, button, disabled, field, typing_pins};
use crate::ui::format;
use crate::ui::icons;
use crate::ui::state::{Screen, State};
use crate::ui::theme::{self, BODY, DISPLAY, TITLE};

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    let (width, height) = cx.window_size();
    let typed = state.form.password.text.chars().count();
    let failed = state.login_failed && typed == 0;
    let wait = state.seconds_to_retry();
    let wrong = if state.needs_key_file { "Senha ou arquivo-chave incorreto" } else { "Senha incorreta" };
    let message = if wait > 0 {
        format!("{wrong}. Espere {} para tentar de novo.", format::count(wait as usize, "segundo", "segundos"))
    } else if failed {
        format!("{wrong}. Tente de novo.")
    } else {
        format::short_path(&state.path)
    };
    let pins = match (state.opening.is_some(), failed) {
        (true, _) => typing_pins(width, height * 0.64, typed, PinState::Open),
        (_, true) => typing_pins(width, height * 0.64, 9, PinState::Refused),
        _ => typing_pins(width, height * 0.64, typed, PinState::Typing),
    };
    let unlock = |s: &mut State, tx: &mut Tx| s.unlock(tx);
    let open = button(Tone::PrimaryOnIdentity, "open", None, if state.busy { "Abrindo" } else { "Abrir" }).w(120.0).h(48.0);
    let open = if state.busy || wait > 0 { disabled(open) } else { open.on_press(unlock) };
    let shown = state.form.password.is_revealed();
    let input = field(
        Side::Identity,
        "password",
        Some(&icons::LOCK_SIMPLE),
        "Senha do cofre",
        "Digite a senha",
        &state.form.password,
        |s| &mut s.form.password,
    );
    let form = col()
        .key("login-form")
        .w(520.0)
        .gap(12.0)
        .child(text("Senha do cofre").font(BODY).color(theme::text_on_identity()).a11y_hidden())
        .child(row().gap(8.0).child(input.h(48.0).grow(1.0)).child(open))
        .child(
            row()
                .gap(8.0)
                .child(
                    button(
                        Tone::QuietOnIdentity,
                        "reveal",
                        Some(if shown { &icons::EYE_SLASH } else { &icons::EYE }),
                        if shown { "Esconder senha" } else { "Mostrar senha" },
                    )
                    .on_press(|s: &mut State| {
                        let on = !s.form.password.is_revealed();
                        s.form.reveal(on);
                    }),
                )
                .child(
                    button(Tone::QuietOnIdentity, "other", None, "Trocar de cofre")
                        .on_press(|s: &mut State| s.show(Screen::Vaults)),
                ),
        );
    let key_file = state.needs_key_file.then(|| {
        let name = state.key_file().map_or("Nenhum escolhido".into(), |path| format::short_path(&path));
        row()
            .key("key-file-row")
            .gap(12.0)
            .center_y()
            .child(
                button(Tone::QuietOnIdentity, "key-file", Some(&icons::KEY), "Escolher arquivo-chave")
                    .on_press(|s: &mut State, tx: &mut Tx| s.choose_key_file(tx)),
            )
            .child(text(name).font(BODY).color(theme::text_on_identity_muted()).truncate_head().shrink())
    });
    let form = form.children(key_file);
    let vault = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(text(format::vault_name(&state.path)).font(DISPLAY).color(theme::text_on_identity()).truncate())
        .child(
            text(message)
                .key("message")
                .font(TITLE)
                .color(if failed || wait > 0 { theme::pin_misaligned() } else { theme::text_on_identity_muted() })
                .live_region(rune::LiveRegion::Polite)
                .wrap(),
        );
    col().w_full().h_full().fill(theme::surface_identity()).child(pins).child(
        row().grow(1.0).w_full().px((width * 0.09).min(120.0)).gap(64.0).center_y().child(vault).child(form),
    )
}

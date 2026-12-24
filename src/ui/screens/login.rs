use rune::{Curve, El, ScrollSpec, Tx, col, el, row, text};

use crate::ui::components::{Side, Tone, button, disabled, field, lock_scene};
use crate::ui::format;
use crate::ui::icons;
use crate::ui::layout;
use crate::ui::state::{Screen, State};
use crate::ui::theme::{self, BODY, DISPLAY, HEADLINE, TITLE};

pub fn view(state: &State) -> El {
    let (width, height) = layout::size();
    let compact = layout::compact();
    let failed = state.login_failed && state.typed() == 0;
    let wait = state.seconds_to_retry();
    let wrong = if state.needs_key_file { "Senha ou arquivo-chave incorreto" } else { "Senha incorreta" };
    let message = if wait > 0 {
        format!("{wrong}. Espere {} para tentar de novo.", format::count(wait as usize, "segundo", "segundos"))
    } else if failed {
        format!("{wrong}. Tente de novo.")
    } else {
        state.place(&state.path)
    };
    let pose = state.unlocking.pose();
    let mut scene = lock_scene(width, height, &pose).absolute(0.0, 0.0);
    if state.opening.is_some() {
        scene = scene.on_press(|s: &mut State, tx: &mut Tx| {
            s.skip_unlocking(tx);
        });
    }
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
        .w(if compact { width - 32.0 } else { 520.0 })
        .gap(12.0)
        .child(text("Senha do cofre").font(BODY).color(theme::text_on_identity()).a11y_hidden())
        .child(row().gap(8.0).child(input.h(48.0).grow(1.0)).child(open))
        .child(
            row()
                .gap(8.0)
                .flex_wrap()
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
    let vault = if compact { col().w_full() } else { col().grow(1.0).min_w(0.0) };
    let vault = vault
        .gap(4.0)
        .child(
            text(format::vault_name(&state.path))
                .font(if compact { HEADLINE } else { DISPLAY })
                .color(theme::text_on_identity())
                .truncate(),
        )
        .child(
            text(message)
                .key("message")
                .font(if compact { BODY } else { TITLE })
                .color(if failed || wait > 0 { theme::pin_misaligned() } else { theme::text_on_identity_muted() })
                .live_region(rune::LiveRegion::Polite)
                .wrap(),
        );
    let below = if compact {
        col().px(16.0).pt(20.0).pb(16.0).gap(20.0).scroll(ScrollSpec::default())
    } else {
        row().px((width * 0.09).min(120.0)).gap(64.0).center_y()
    };
    let form = below
        .key("login-row")
        .absolute(0.0, height * layout::lock_share())
        .size(width, height * (1.0 - layout::lock_share()))
        // Never fully clear: that would take the focus and the first letters away.
        .opacity((1.0 - (pose.swing * 1.4).max(pose.apart * 12.0)).max(0.01))
        .opacity_motion(Curve::Instant)
        .child(vault)
        .child(form);
    el().w_full().h_full().child(scene).child(form)
}

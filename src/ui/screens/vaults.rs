use rune::{El, ScrollSpec, Tx, col, el, row, text};

use crate::ui::components::{Tone, VAULT_SIDE, button, logo, padlock};
use crate::ui::format;
use crate::ui::layout;
use crate::ui::state::{Screen, State};
use crate::ui::theme::{self, BODY, DISPLAY, HEADLINE, TITLE};

pub fn view(state: &State) -> El {
    let (width, height) = layout::size();
    let compact = layout::compact();
    let title = if state.settings.vaults.is_empty() { "Crie seu cofre" } else { "Escolha um cofre" };
    let mut list = col().key("vaults").gap(8.0);
    for (index, vault) in state.settings.vaults.iter().enumerate() {
        let path = vault.path.clone();
        let name = format::vault_name(&path);
        let place = if path.exists() { state.place(&path) } else { "Arquivo não encontrado".into() };
        let (fill, ink, muted) = if index == 0 {
            (theme::action_on_identity(), theme::text_on_action_identity(), theme::text_on_action_identity().alpha(0.72))
        } else {
            (theme::surface_raised_identity(), theme::text_on_identity(), theme::text_on_identity_muted())
        };
        list = list.child(
            col()
                .key(format!("vault-{index}"))
                .role("button")
                .label(format!("Abrir {name}, {place}"))
                .focusable(true)
                .mr(if index == 0 { 0.0 } else { 48.0 })
                .h(72.0)
                .px(28.0)
                .gap(2.0)
                .justify_center()
                .corners([36.0, 0.0, 0.0, 36.0])
                .fill(fill)
                .hover(theme::focus().alpha(0.15))
                .focus_ring(3.0, 1.0, theme::focus())
                .on_press(move |s: &mut State, tx: &mut Tx| s.choose_vault(&path, tx))
                .child(text(name).font(TITLE).color(ink).truncate())
                .child(text(place).font(BODY).color(muted).truncate_head()),
        );
    }
    let create = |tone| {
        button(tone, "create", None, "Criar cofre").on_press(|s: &mut State, tx: &mut Tx| {
            s.show(Screen::Create);
            tx.focus_when_shown("name", false);
        })
    };
    let first = state.settings.vaults.is_empty();
    let side = if compact {
        col().w_full().grow(1.0).min_h(0.0).pt(24.0).pb(24.0).pl(16.0)
    } else {
        col().w(VAULT_SIDE).h_full().pt(40.0).pb(40.0).pl(48.0)
    };
    let left = side
        .key("vault-side")
        .fill(theme::surface_identity())
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(logo())
                .child(text("Keepo").font(TITLE).color(theme::text_on_identity())),
        )
        .child(el().grow(1.0).min_h(16.0))
        .child(
            text(title).font(if compact { HEADLINE } else { DISPLAY }).color(theme::text_on_identity()).mb(if first {
                12.0
            } else {
                32.0
            }),
        )
        .child(if first {
            text(format!(
                "O cofre é um arquivo cifrado que fica só neste {}. A senha dele não tem recuperação.",
                if state.app_folder.is_some() { "aparelho" } else { "computador" }
            ))
            .font(BODY)
            .color(theme::text_on_identity_muted())
            .wrap()
            .max_w(380.0)
            .mr(16.0)
        } else {
            if compact {
                list.shrink().min_h(0.0).scroll(ScrollSpec::default())
            } else {
                list.max_h(400.0).scroll(ScrollSpec::default())
            }
        })
        .child(
            row()
                .gap(12.0)
                .pt(24.0)
                .child(create(if first { Tone::PrimaryOnIdentity } else { Tone::QuietOnIdentity }))
                .child(
                    button(Tone::QuietOnIdentity, "find", None, "Buscar arquivo")
                        .on_press(|s: &mut State, tx: &mut Tx| s.find_vault(tx)),
                ),
        )
        .child(el().grow(1.0));
    if compact {
        let above = (height * 0.4).round();
        return col()
            .w_full()
            .h_full()
            .fill(theme::surface_secret())
            .children((!layout::short()).then(|| padlock(width, above, first)))
            .child(left);
    }
    el().w_full()
        .h_full()
        .clip_soft(0.0)
        .fill(theme::surface_secret())
        .child(padlock(width - VAULT_SIDE, height, first).absolute(VAULT_SIDE, 0.0))
        .child(left)
}

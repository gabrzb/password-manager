use rune::{El, ScrollSpec, Tx, col, text};

use super::{backdrop, gap, setting};
use crate::core::settings::Order;
use crate::ui::components::{Side, Tone, button, disabled, name_side, segmented, split, stepper, switch};
use crate::ui::dialog::Dialog;
use crate::ui::state::State;
use crate::ui::theme::{self, TITLE};
use crate::ui::{format, icons};

pub fn view(state: &State) -> El {
    let settings = &state.settings;
    let side = Side::Secret;
    let toggle = |key: &str, label: &str, on: bool, flip: fn(&mut State)| {
        setting(label, switch(side, key, label, on, move |s, _| {
            flip(s);
            s.save_settings();
        }))
    };
    let import = button(Tone::QuietOnSecret, "import", None, if state.busy { "Lendo" } else { "Importar" })
        .label("Importar CSV");
    let import =
        if state.busy { disabled(import) } else { import.on_press(|s: &mut State, tx: &mut Tx| s.choose_csv(tx)) };
    let title = text("Preferências").font(TITLE).color(theme::text_on_identity());
    let list = col()
        .key("list")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(split(name_side().h(72.0).px(24.0).justify_center().child(title), rune::el()))
        .child(setting(
            "Tamanho do texto",
            stepper(side, "text-size", "Tamanho do texto", &format!("{} px", settings.text_size), |s, by| {
                s.settings.text_size = s.settings.text_size.saturating_add_signed(by).clamp(12, 20);
                s.save_settings();
            }),
        ))
        .child(toggle("reduce-motion", "Reduzir movimento", settings.reduce_motion, |s| {
            s.settings.reduce_motion ^= true;
        }))
        .child(setting(
            "Ordem das listas",
            segmented(
                "order",
                "Ordem das listas",
                &[(Order::Name, "Nome"), (Order::Recent, "Mais recentes")],
                settings.order,
                |s, order| {
                    s.settings.order = order;
                    s.save_settings();
                },
            ),
        ))
        .child(gap())
        .child(setting(
            "Tamanho das senhas novas",
            stepper(
                side,
                "password-length",
                "Tamanho das senhas novas",
                &format::count(settings.password_length, "caractere", "caracteres"),
                |s, by| {
                    s.change_length(by);
                    if let Some(session) = &s.session {
                        s.settings.password_length = session.options.length;
                    }
                    s.save_settings();
                },
            ),
        ))
        .child(toggle("new-symbols", "Incluir símbolos", settings.password_symbols, |s| {
            s.settings.password_symbols ^= true;
            if let Some(session) = &mut s.session {
                session.options.symbols = s.settings.password_symbols;
            }
        }))
        .child(toggle("real-length", "Mostrar o tamanho real das senhas", settings.show_real_length, |s| {
            s.settings.show_real_length ^= true;
        }))
        .child(setting(
            "Abrir ao ligar o computador",
            switch(side, "start", "Abrir ao ligar o computador", state.start_on_login, |s, _| s.toggle_start()),
        ))
        .child(gap())
        .child(setting("Importar CSV", import))
        .child(setting(
            "Excluir cofre",
            button(Tone::QuietOnSecret, "delete-vault", Some(&icons::TRASH), "Excluir")
                .label("Excluir cofre")
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.ask(Dialog::DeleteVault);
                    tx.focus_when_shown("dialog-name", false);
                }),
        ));
    col().h_full().child(backdrop(list))
}

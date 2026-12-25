use rune::{El, ScrollSpec, Tx, col, text};

use super::{gap, plain_area, setting};
use crate::core::settings::{Order, Start, Theme};
use crate::ui::components::{Side, Tone, button, name_side, segmented, split, stepper, switch};
use crate::ui::dialog::Dialog;
use crate::ui::state::State;
use crate::ui::theme::{self, TITLE};
use crate::ui::{format, icons, layout};

pub fn view(state: &State) -> El {
    let settings = &state.settings;
    let side = Side::Secret;
    let options = state.default_options();
    let toggle = |key: &str, label: &str, on: bool, flip: fn(&mut State)| {
        setting(label, switch(side, key, label, on, move |s, _| {
            flip(s);
            s.save_settings();
        }))
    };
    let title = text("Preferências").font(TITLE).color(theme::text_on_identity());
    let mut list = col()
        .key("list")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .children(
            (!layout::compact()).then(|| split(name_side().h(72.0).px(24.0).justify_center().child(title), rune::el())),
        )
        .child(setting(
            "Tema",
            segmented(
                Side::Secret,
                "theme",
                "Tema",
                &[
                    (Theme::Contrast, "Contraste"),
                    (Theme::Light, "Claro"),
                    (Theme::Dark, "Escuro"),
                    (Theme::System, "Do sistema"),
                ],
                settings.theme,
                |s, theme| {
                    s.settings.theme = theme;
                    s.save_settings();
                },
            ),
        ))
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
                Side::Secret,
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
        .child(setting(
            "Ao abrir o cofre, mostrar",
            segmented(
                Side::Secret,
                "start-page",
                "Ao abrir o cofre, mostrar",
                &[(Start::Home, "Geral"), (Start::Passwords, "Senhas"), (Start::LastPage, "Última página")],
                settings.start,
                |s, start| {
                    s.settings.start = start;
                    s.save_settings();
                },
            ),
        ))
        .child(gap())
        .child(setting(
            "Senhas novas",
            segmented(
                Side::Secret,
                "by-words",
                "Senhas novas",
                &[(false, "Caracteres"), (true, "Palavras")],
                options.by_words,
                |s, on| s.set_defaults(|options| options.by_words = on),
            ),
        ))
        .child(setting(
            "Tamanho das senhas novas",
            stepper(side, "password-length", "Tamanho das senhas novas", &format::size(&options), |s, by| {
                s.set_defaults(|options| options.step(by));
            }),
        ));
    if !options.by_words {
        let lookalikes = "Evitar parecidos (l, 1, I, O, 0)";
        list = list
            .child(setting(
                "Incluir símbolos",
                switch(side, "new-symbols", "Incluir símbolos", options.symbols, |s, _| {
                    s.set_defaults(|options| options.symbols ^= true);
                }),
            ))
            .child(setting(
                lookalikes,
                switch(side, "new-lookalikes", lookalikes, options.skip_lookalikes, |s, _| {
                    s.set_defaults(|options| options.skip_lookalikes ^= true);
                }),
            ));
    }
    list = list
        .child(toggle("real-length", "Mostrar o tamanho real das senhas", settings.show_real_length, |s| {
            s.settings.show_real_length ^= true;
        }))
        .children(state.app_folder.is_none().then(|| {
            let label = "Abrir ao ligar o computador";
            setting(label, switch(side, "start", label, state.start_on_login, |s, _| s.toggle_start()))
        }))
        .child(gap())
        .child(setting(
            "Excluir cofre",
            button(Tone::QuietOnSecret, "delete-vault", Some(&icons::TRASH), "Excluir")
                .label("Excluir cofre")
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.ask(Dialog::DeleteVault);
                    tx.focus_when_shown("dialog-name", false);
                }),
        ));
    col().h_full().child(plain_area(list))
}

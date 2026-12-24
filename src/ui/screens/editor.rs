use rune::{El, ScrollSpec, Tx, col, row, text};

use super::title_bar;
use crate::core::model::{Id, Kind};
use crate::ui::components::{Side, Tone, button, field, labeled, name_side, section, split, stepper, switch};
use crate::ui::editor::Editor;
use crate::ui::state::{Session, State};
use crate::ui::theme::{self, BODY, TITLE};
use crate::ui::{format, icons, layout};

pub fn view(state: &State, session: &Session) -> El {
    let editor = &state.editor;
    let save = button(Tone::PrimaryOnSecret, "save", None, "Salvar")
        .help("Ctrl+S")
        .on_press(|s: &mut State, tx: &mut Tx| s.save_editor(tx));
    let cancel = button(Tone::QuietOnSecret, "cancel", None, "Cancelar").on_press(|s: &mut State, tx: &mut Tx| {
        let screen = s.screen;
        s.go(screen, tx);
    });
    let heading = text(editor.title()).key("editor-title").font(TITLE).color(theme::text_on_identity());
    let page = col().h_full().child(title_bar(heading, vec![cancel, save]));
    if layout::compact() {
        let both = section(identity(editor, session), secret(editor, session)).key("editor");
        return page.child(both.grow(1.0).min_h(0.0).scroll(ScrollSpec::default()));
    }
    page.child(
        split(
            identity(editor, session).h_full().scroll(ScrollSpec::default()),
            secret(editor, session).h_full().scroll(ScrollSpec::default()),
        )
        .key("editor")
        .grow(1.0)
        .min_h(0.0),
    )
}

fn identity(editor: &Editor, session: &Session) -> El {
    let side = Side::Identity;
    let mut all = name_side().px(layout::margin()).pt(8.0).pb(24.0).gap(16.0);
    if editor.id.is_none() {
        let mut kinds = row().key("kinds").role("radiogroup").label("Tipo").gap(8.0).focus_group();
        for (kind, name) in [(Kind::Password, "Senha"), (Kind::Note, "Nota"), (Kind::Wifi, "Wifi")] {
            let tone = if kind == editor.kind { Tone::PrimaryOnIdentity } else { Tone::QuietOnIdentity };
            kinds = kinds.child(
                button(tone, &format!("kind-{name}"), Some(super::entries::glyph(kind)), name)
                    .role("radio")
                    .checked(kind == editor.kind)
                    .on_press(move |s: &mut State| {
                        s.editor.kind = kind;
                        s.editor.folder = None;
                    }),
            );
        }
        all = all.child(kinds);
    }
    all = all.child(labeled(side, "Nome", field(side, "name", None, "Nome", "", &editor.name, |s| &mut s.editor.name)));
    if editor.kind == Kind::Password {
        all = all
            .child(labeled(
                side,
                "Usuário ou e-mail",
                field(side, "detail", None, "Usuário ou e-mail", "", &editor.detail, |s| &mut s.editor.detail),
            ))
            .child(labeled(side, "Site", field(side, "site", None, "Site", "", &editor.site, |s| &mut s.editor.site)));
    }
    if editor.kind == Kind::Wifi {
        all = all.child(labeled(
            side,
            "Segurança",
            field(side, "detail", None, "Segurança", "WPA2", &editor.detail, |s| &mut s.editor.detail),
        ));
    }
    let mut folders: Vec<_> = session.folders(editor.kind).map(|(id, name)| (Some(*id), name.to_string())).collect();
    if folders.is_empty() {
        return all;
    }
    folders.sort_by_cached_key(|(_, name)| format::fold(name));
    folders.insert(0, (None, "Sem pasta".into()));
    let mut choices = row().key("folders").role("radiogroup").label("Pasta").gap(8.0).flex_wrap().focus_group();
    for (id, name) in folders {
        choices = choices.child(folder_choice(id, &name, id == editor.folder));
    }
    all.child(labeled(side, "Pasta", choices))
}

fn folder_choice(id: Option<Id>, name: &str, on: bool) -> El {
    let tone = if on { Tone::PrimaryOnIdentity } else { Tone::QuietOnIdentity };
    button(tone, &format!("folder-{}", id.map_or("none".into(), |id| format::hex(&id))), None, name)
        .role("radio")
        .checked(on)
        .on_press(move |s: &mut State| s.editor.folder = id)
}

fn secret(editor: &Editor, session: &Session) -> El {
    let side = Side::Secret;
    let mut all = col().key("editor-secret").px(layout::margin()).pt(8.0).pb(24.0).gap(16.0);
    if editor.kind != Kind::Note {
        let shown = editor.secret.is_revealed();
        let input = field(side, "secret", None, "Senha", "", &editor.secret, |s| &mut s.editor.secret);
        all = all
            .child(labeled(
                side,
                "Senha",
                row()
                    .gap(8.0)
                    .flex_wrap()
                    .child(if layout::compact() { input.w_full() } else { input.grow(1.0) })
                    .child(
                        button(
                            Tone::QuietOnSecret,
                            "editor-reveal",
                            Some(if shown { &icons::EYE_SLASH } else { &icons::EYE }),
                            if shown { "Esconder" } else { "Mostrar" },
                        )
                        .on_press(|s: &mut State| {
                            let on = !s.editor.secret.is_revealed();
                            s.editor.secret.set_revealed(on);
                            s.editor.totp.set_revealed(on);
                        }),
                    )
                    .child(
                        button(Tone::QuietOnSecret, "editor-generate", Some(&icons::DICE_FIVE), "Gerar")
                            .on_press(|s: &mut State| s.fill_generated()),
                    ),
            ))
            .child(options(session));
    }
    if editor.kind == Kind::Password {
        let label = "Chave 2FA (opcional)";
        let hint = "Chave em texto ou link otpauth://";
        let warning = "Junta a senha e o segundo fator no mesmo cofre: quem abrir o cofre terá os dois.";
        all = all
            .child(labeled(side, label, field(side, "totp", None, label, hint, &editor.totp, |s| &mut s.editor.totp)))
            .child(text(warning).font(BODY).color(theme::text_on_secret_muted()).wrap());
    }
    let label = if editor.kind == Kind::Note { "Texto" } else { "Anotações" };
    let notes = field(side, "notes", None, label, "", &editor.notes, |s| &mut s.editor.notes);
    let notes = notes.h_fit().min_h(if editor.kind == Kind::Note { 420.0 } else { 160.0 }).pt(12.0).pb(12.0).items_start();
    all.child(labeled(side, label, notes))
}

fn options(session: &Session) -> El {
    let side = Side::Secret;
    let options = session.options;
    let toggle = |key: &'static str, label: &'static str, on: bool, flip: fn(&mut Session)| {
        row()
            .gap(8.0)
            .center_y()
            .child(switch(side, key, label, on, move |s, _| {
                if let Some(session) = &mut s.session {
                    flip(session);
                }
            }))
            .child(text(label).font(BODY).color(theme::text_on_secret()).a11y_hidden())
    };
    let mut all = row()
        .key("options")
        .gap(24.0)
        .center_y()
        .flex_wrap()
        .child(stepper(side, "length", "Tamanho da senha gerada", &format::size(&options), |s, by| s.change_length(by)))
        .child(toggle("by-words", "Palavras", options.by_words, |s| s.options.by_words ^= true));
    if !options.by_words {
        all = all
            .child(toggle("digits", "Números", options.digits, |s| s.options.digits ^= true))
            .child(toggle("symbols", "Símbolos", options.symbols, |s| s.options.symbols ^= true));
    }
    all
}

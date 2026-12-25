use rune::{El, ScrollSpec, Tx, col, row, text};

use super::entries::line_button;
use super::title_bar;
use crate::core::model::{Id, Kind};
use crate::ui::components::{Side, Tone, button, field, labeled, name_side, section, segmented, split, stepper, switch};
use crate::ui::editor::Editor;
use crate::ui::state::{Session, State};
use crate::ui::theme::{self, BODY, TITLE};
use crate::ui::{format, icons, layout};

pub fn view(state: &State, session: &Session) -> El {
    let editor = &state.editor;
    let compact = layout::compact();
    let (main, quiet) = if compact {
        (Tone::PrimaryOnIdentity, Tone::QuietOnIdentity)
    } else {
        (Tone::PrimaryOnSecret, Tone::QuietOnSecret)
    };
    let save = button(main, "save", None, "Salvar")
        .help("Ctrl+S")
        .on_press(|s: &mut State, tx: &mut Tx| s.save_editor(tx));
    let cancel = button(quiet, "cancel", None, "Cancelar").on_press(|s: &mut State, tx: &mut Tx| {
        let screen = s.screen;
        s.go(screen, tx);
    });
    if compact {
        let both = section(identity(editor, session), secret(editor, session)).key("editor");
        let foot = row()
            .key("bar")
            .role("toolbar")
            .h(layout::BOTTOM_BAR)
            .px(16.0)
            .gap(8.0)
            .center_y()
            .fill(theme::surface_navigation())
            .child(cancel.h(52.0).w(120.0))
            .child(save.h(52.0).grow(1.0));
        return col().h_full().child(both.grow(1.0).min_h(0.0).scroll(ScrollSpec::default())).child(foot);
    }
    let heading = text(editor.title()).key("editor-title").font(TITLE).color(theme::text_on_identity());
    let page = col().h_full().child(title_bar(heading, vec![cancel, save]));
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

/// Tall enough for a finger on a phone.
fn tall(field: El) -> El {
    if layout::compact() { field.h(44.0) } else { field }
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
    all = all.child(labeled(side, "Nome", tall(field(side, "name", None, "Nome", "", &editor.name, |s| &mut s.editor.name))));
    if editor.kind == Kind::Password {
        all = all
            .child(labeled(
                side,
                "Usuário ou e-mail",
                tall(field(side, "detail", None, "Usuário ou e-mail", "", &editor.detail, |s| &mut s.editor.detail)),
            ))
            .child(labeled(side, "Site", tall(field(side, "site", None, "Site", "", &editor.site, |s| &mut s.editor.site))));
    }
    if editor.kind == Kind::Wifi {
        all = all.child(labeled(
            side,
            "Segurança",
            tall(field(side, "detail", None, "Segurança", "WPA2", &editor.detail, |s| &mut s.editor.detail)),
        ));
    }
    let mut folders: Vec<_> = session.folders(editor.kind).map(|(id, name)| (Some(*id), name.to_string())).collect();
    if folders.is_empty() {
        return all;
    }
    folders.sort_by_cached_key(|(_, name)| format::fold(name));
    folders.insert(0, (None, "Sem pasta".into()));
    let letters: usize = folders.iter().map(|(_, name)| name.chars().count()).sum();
    // Few and short enough for one line of segments.
    if layout::compact() && letters as f32 * 8.0 + folders.len() as f32 * 28.0 + 8.0 <= layout::page_width() - 32.0 {
        let options: Vec<(Option<Id>, &str)> = folders.iter().map(|(id, name)| (*id, name.as_str())).collect();
        let choices = segmented(side, "folders", "Pasta", &options, editor.folder, |s, id| s.editor.folder = id);
        return all.child(labeled(side, "Pasta", choices));
    }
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
        let input = tall(field(side, "secret", None, "Senha", "", &editor.secret, |s| &mut s.editor.secret));
        let (glyph, show) = if shown { (&icons::EYE_SLASH, "Esconder") } else { (&icons::EYE, "Mostrar") };
        let (reveal, generate) = if layout::compact() {
            (
                line_button(Tone::QuietOnSecret, "editor-reveal", glyph, &format!("{show} senha"), show),
                line_button(Tone::QuietOnSecret, "editor-generate", &icons::DICE_FIVE, "Gerar senha", "Gerar"),
            )
        } else {
            (
                button(Tone::QuietOnSecret, "editor-reveal", Some(glyph), show),
                button(Tone::QuietOnSecret, "editor-generate", Some(&icons::DICE_FIVE), "Gerar"),
            )
        };
        all = all
            .child(labeled(
                side,
                "Senha",
                row()
                    .gap(8.0)
                    .child(input.grow(1.0).min_w(0.0))
                    .child(reveal.on_press(|s: &mut State| {
                        let on = !s.editor.secret.is_revealed();
                        s.editor.secret.set_revealed(on);
                        s.editor.totp.set_revealed(on);
                    }))
                    .child(generate.on_press(|s: &mut State| s.fill_generated())),
            ))
            .child(options(session));
    }
    if editor.kind == Kind::Password {
        let label = "Chave 2FA (opcional)";
        let hint = "Chave em texto ou link otpauth://";
        let warning = "Junta a senha e o segundo fator no mesmo cofre: quem abrir o cofre terá os dois.";
        all = all
            .child(labeled(
                side,
                label,
                tall(field(side, "totp", None, label, hint, &editor.totp, |s| &mut s.editor.totp)),
            ))
            .child(text(warning).font(BODY).color(theme::text_on_secret_muted()).wrap());
    }
    let label = if editor.kind == Kind::Note { "Texto" } else { "Anotações" };
    let notes = field(side, "notes", None, label, "", &editor.notes, |s| &mut s.editor.notes);
    let notes = notes.h_fit().min_h(if editor.kind == Kind::Note { 420.0 } else if layout::compact() { 120.0 } else { 160.0 }).pt(12.0).pb(12.0).items_start();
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
    // Two columns on a phone, the first as wide as the stepper.
    let under_stepper = |toggle: El| if layout::compact() { toggle.w(196.0) } else { toggle };
    let mut all = row()
        .key("options")
        .gap(if layout::compact() { 16.0 } else { 24.0 })
        .center_y()
        .flex_wrap()
        .child(stepper(side, "length", "Tamanho da senha gerada", &format::size(&options), |s, by| s.change_length(by)))
        .child(toggle("by-words", "Palavras", options.by_words, |s| s.options.by_words ^= true));
    if !options.by_words {
        all = all
            .child(under_stepper(toggle("digits", "Números", options.digits, |s| s.options.digits ^= true)))
            .child(toggle("symbols", "Símbolos", options.symbols, |s| s.options.symbols ^= true));
    }
    all
}

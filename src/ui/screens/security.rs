use rune::{El, ScrollSpec, Tx, col, row};

use super::{actions, bar, empty, entries, gap, opened, plain_area, setting};
use crate::core::model::{Content, Entry, Id, Item, Kind};
use crate::ui::components::{Side, Tone, button, key_on_ring, name_side, search_field, segmented, split, switch};
use crate::ui::dialog::Dialog;
use crate::ui::state::{Session, State};
use crate::ui::theme::{self, BODY};
use crate::ui::{format, icons, layout};
use rune::{icon, text};

pub fn view(state: &State, session: &Session) -> El {
    let total = session.total(Some(Kind::Password));
    let hint = format::search_hint("nas", Some(Kind::Password), total);
    let found: Vec<_> = entries::found(session, Some(Kind::Password), &state.search.text, state.settings.order)
        .into_iter()
        .filter(|(id, _)| session.problems.contains_key(*id))
        .collect();
    let mut page = col().h_full().child(bar(search_field(Side::Identity, &hint, &state.search), []));
    let mut list = col().key("list").w_full().h_full().scroll(ScrollSpec::default());
    if found.is_empty() {
        let hint = if state.search.text.is_empty() {
            "Nenhuma senha com aviso. A conta é feita aqui, sem mandar nada para fora."
        } else {
            "Nenhum aviso combina com a busca."
        };
        list = list.child(empty(&icons::SHIELD, theme::pin_note(), "Tudo na linha", hint, []).min_h(260.0));
    } else {
        let current = found.iter().find(|(id, _)| session.open == Some(**id)).unwrap_or(&found[0]);
        let top = warning(state, session, *current.0, current.1);
        if layout::compact() {
            list = list.child(top);
        } else {
            page = page.child(top);
        }
        for (id, entry) in &found {
            list = list.child(warning_row(state, session, **id, entry, id == &current.0));
        }
    }
    let settings = &state.settings;
    let minimizing = if state.app_folder.is_some() { "Bloquear ao sair do app" } else { "Bloquear ao minimizar" };
    list = list
        .child(gap())
        .child(setting(
            "Avisar senhas com mais de 1 ano",
            switch(Side::Secret, "warn-old", "Avisar senhas com mais de 1 ano", settings.warn_old_passwords, |s, _| {
                s.settings.warn_old_passwords ^= true;
                if let Some(session) = &mut s.session {
                    session.rate(s.settings.warn_old_passwords);
                }
                s.save_settings();
            }),
        ))
        .child(setting(
            "Senha do cofre",
            button(Tone::QuietOnSecret, "change-password", None, "Trocar")
                .label("Trocar a senha do cofre")
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.ask(Dialog::ChangePassword);
                    tx.focus_when_shown("dialog-password", false);
                }),
        ))
        // Creating a key file needs a path outside the app, which Android does not give.
        .children((session.has_key_file || state.app_folder.is_none()).then(|| setting("Arquivo-chave", {
            let on = session.has_key_file;
            let label = if on { "Deixar de exigir" } else { "Exigir um arquivo" };
            button(Tone::QuietOnSecret, "key-file", None, label).on_press(move |s: &mut State, tx: &mut Tx| {
                s.ask(if on { Dialog::RemoveKeyFile } else { Dialog::AddKeyFile });
                tx.focus_when_shown("dialog-password", false);
            })
        })))
        .child(setting(
            "Bloquear sem uso",
            segmented(
                "autolock",
                "Bloquear sem uso",
                &[(Some(1), "1 min"), (Some(5), "5 min"), (Some(30), "30 min"), (None, "Nunca")],
                settings.lock_after_minutes,
                |s, minutes| {
                    s.settings.lock_after_minutes = minutes;
                    s.save_settings();
                },
            ),
        ))
        .child(setting(
            minimizing,
            switch(Side::Secret, "lock-minimized", minimizing, settings.lock_on_minimize, |s, _| {
                s.settings.lock_on_minimize ^= true;
                s.save_settings();
            }),
        ))
        .child(setting(
            "Limpar senha copiada",
            segmented(
                "clear-copy",
                "Limpar senha copiada",
                &[(Some(30), "30 s"), (Some(60), "1 min"), (None, "Nunca")],
                settings.clear_copy_after_seconds,
                |s, seconds| {
                    s.settings.clear_copy_after_seconds = seconds;
                    s.save_settings();
                },
            ),
        ))
        .child(setting(
            "Esconder senha mostrada",
            segmented(
                "hide-shown",
                "Esconder senha mostrada",
                &[(Some(15), "15 s"), (Some(30), "30 s"), (None, "Nunca")],
                settings.hide_shown_after_seconds,
                |s, seconds| {
                    s.settings.hide_shown_after_seconds = seconds;
                    s.save_settings();
                },
            ),
        ));
    page.child(plain_area(list))
}

fn reason(session: &Session, id: Id, entry: &Entry) -> String {
    let Some(problem) = session.problems.get(&id) else {
        return String::new();
    };
    if *problem != crate::core::health::Problem::Repeated {
        return format::problem(*problem);
    }
    let twins: Vec<&str> = session
        .entries()
        .filter(|(other, twin)| **other != id && password(twin) == password(entry))
        .map(|(_, twin)| twin.name.as_str())
        .collect();
    match twins.as_slice() {
        [one] => format!("Repetida em {one}"),
        [one, rest @ ..] => format!("Repetida em {one} e mais {}", rest.len()),
        [] => "Repetida".into(),
    }
}

fn password(entry: &Entry) -> Option<&str> {
    match &entry.content {
        Content::Password { password, .. } => Some(password),
        _ => None,
    }
}

fn warning(state: &State, session: &Session, id: Id, entry: &Entry) -> El {
    let teeth = state.teeth(password(entry).unwrap_or_default());
    let why = text(reason(session, id, entry)).font(theme::TITLE).color(theme::text_on_secret()).wrap();
    let key = key_on_ring(Side::Secret, teeth, 96.0, 340.0);
    let secret = if layout::compact() {
        col().gap(8.0).child(key).child(why.px(16.0))
    } else {
        row().gap(16.0).center_y().child(key).child(why.grow(1.0))
    };
    let since = jiff::Timestamp::from_second(entry.password_since()).map_or(String::new(), |at| {
        let when = format::day_and_time(at, jiff::Timestamp::now(), &jiff::tz::TimeZone::system());
        format!("Senha desde: {when}")
    });
    opened(
        &entry.name,
        theme::pin_misaligned(),
        [&format::detail(entry), &since],
        None,
        secret,
        actions([
            button(Tone::PrimaryOnSecret, "fix", None, "Trocar senha").on_press(move |s: &mut State, tx: &mut Tx| {
                s.edit_entry(id, tx);
                s.fill_generated();
                s.tell("Senha nova sorteada. Troque no site antes de salvar aqui; a atual continua no cofre até você salvar.");
            }),
            button(Tone::QuietOnSecret, "ignore", None, "Ignorar aviso").on_press(move |s: &mut State| {
                let Some(entry) = s.session.as_ref().and_then(|session| session.entry(&id)) else { return };
                let entry = Entry { ignored: true, ..entry.clone() };
                s.apply(vec![(id, Item::Entry(entry))], &[]);
            }),
        ]),
    )
}

fn warning_row(state: &State, session: &Session, id: Id, entry: &Entry, current: bool) -> El {
    let ink = theme::text_on_pin();
    let reason = reason(session, id, entry);
    let mut pin = row()
        .key("name-pin")
        .role("button")
        .label(format!("{}, {reason}", entry.name))
        .focusable(true)
        .h(theme::CONTROL_HEIGHT)
        .pl(16.0)
        .pr(24.0)
        .gap(12.0)
        .center_y()
        .corners([theme::RADIUS_PIN, 0.0, 0.0, theme::RADIUS_PIN])
        .fill(theme::pin_misaligned())
        .hover(theme::text_on_identity().alpha(0.18))
        .focus_ring(2.0, 1.0, theme::focus())
        .on_press(move |s: &mut State| {
            if let Some(session) = &mut s.session {
                session.open_entry(id, false);
            }
        })
        .child(icon(entries::glyph(Kind::Password), 18.0).color(ink))
        .child(text(entry.name.clone()).font(BODY).color(ink).truncate().shrink().a11y_hidden())
        .children((!layout::compact()).then(|| {
            text(format::detail(entry))
                .font(BODY)
                .color(ink.alpha(0.78))
                .grow(1.0)
                .align(rune::Align::End)
                .truncate()
                .a11y_hidden()
        }));
    if current {
        pin = pin.border(2.0, theme::text_on_identity());
    }
    let teeth = state.teeth(password(entry).unwrap_or_default());
    let key = (!layout::compact()).then(|| key_on_ring(Side::Secret, teeth, 40.0, 200.0));
    split(
        name_side().h(48.0).pl(layout::margin()).justify_center().child(pin),
        row()
            .h(48.0)
            .gap(12.0)
            .px(if layout::compact() { 12.0 } else { 0.0 })
            .center_y()
            .children(key)
            .child(text(reason).font(BODY).color(theme::text_on_secret()).truncate().shrink().a11y_hidden()),
    )
    .key(format!("warning-{}", format::hex(&id)))
}

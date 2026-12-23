use std::collections::HashSet;
use std::rc::Rc;

use rune::{
    Color, Curve, Cx, Easing, El, GrowthSpec, Icon, ScrollSpec, Shape, Spring, Transition, Tx, canvas, col, el,
    icon, row, text,
};

use super::{actions, backdrop, bar, empty, note, opened};
use crate::core::model::{Content, Entry, Id, Kind};
use crate::core::settings::Order;
use crate::core::totp::Totp;
use crate::ui::components::{
    Side, TYPED, Tone, button, closed_secret, coil, disabled, icon_button, open_secret, search_field, split,
};
use crate::ui::dialog::Dialog;
use crate::ui::state::{Session, State, line};
use crate::ui::theme::{self, BODY, TITLE};
use crate::ui::{format, icons};

const ROW: f32 = 48.0;
const FOLDER_ROW: f32 = 44.0;
const HEADER: f32 = 32.0;
const SQUEEZED: usize = 12;
const STRETCH: Spring = Spring::new(0.307, 0.12);
/// Rows further down enter together with this one, so a long list is never waited for.
const LAST_STAGGERED: usize = 15;

#[derive(Clone)]
struct Dragged(Id);

enum Row {
    Folder { id: Option<Id>, name: String, count: usize },
    /// `order` counts from the top of the folder, or of the list.
    Entry { id: Id, order: usize, in_folder: bool },
    Squeezed { id: Option<Id>, entries: Vec<bool> },
    Gap(usize),
}

pub fn pin_color(kind: Kind) -> Color {
    match kind {
        Kind::Password => theme::pin_password(),
        Kind::Note => theme::pin_note(),
        Kind::Wifi => theme::pin_wifi(),
    }
}

/// The colour of a kind when it draws a thin icon instead of filling a pin.
pub fn mark_color(kind: Kind) -> Color {
    match kind {
        Kind::Password => theme::mark_password(),
        Kind::Note => theme::mark_note(),
        Kind::Wifi => theme::mark_wifi(),
    }
}

pub fn glyph(kind: Kind) -> &'static Icon {
    match kind {
        Kind::Password => &icons::KEY,
        Kind::Note => &icons::NOTE,
        Kind::Wifi => &icons::WIFI_HIGH,
    }
}

pub fn new_button(kind: Option<Kind>) -> El {
    let label = match kind {
        None => "Novo registro",
        Some(Kind::Password) => "Nova senha",
        Some(Kind::Note) => "Nova nota",
        Some(Kind::Wifi) => "Nova rede",
    };
    button(Tone::PrimaryOnSecret, "new", Some(&icons::PLUS), label)
        .help("Ctrl+N")
        .on_press(move |s: &mut State, tx: &mut Tx| s.new_entry(kind.unwrap_or(Kind::Password), None, tx))
}

/// Notes are searched inside their text; passwords are never matched against a search.
fn matches(entry: &Entry, query: &str) -> bool {
    let fields: Vec<&str> = match &entry.content {
        Content::Password { username, site, .. } => vec![&entry.name, username, site],
        Content::Wifi { security, notes, .. } => vec![&entry.name, security, notes],
        Content::Note { text } => vec![&entry.name, text],
    };
    fields.iter().any(|field| format::fold(field).contains(query))
}

pub fn found<'a>(session: &'a Session, kind: Option<Kind>, search: &str, order: Order) -> Vec<(&'a Id, &'a Entry)> {
    let query = format::fold(search.trim());
    let mut entries: Vec<_> = session
        .entries()
        .filter(|(_, entry)| kind.is_none_or(|kind| entry.content.kind() == kind))
        .filter(|(_, entry)| query.is_empty() || matches(entry, &query))
        .collect();
    entries.sort_by_cached_key(|(id, entry)| {
        let newest = if order == Order::Recent { -entry.updated } else { 0 };
        (newest, format::fold(&entry.name), **id)
    });
    entries
}

pub fn view(state: &State, session: &Session, kind: Option<Kind>, cx: &mut Cx<State>) -> El {
    let total = session.total(kind);
    let within = match kind {
        None => "nos",
        Some(Kind::Note) => "no texto das",
        Some(_) => "nas",
    };
    let hint = format::search_hint(within, kind, total);
    let search = search_field(Side::Identity, &hint, &state.search);
    if total == 0 && kind.is_none_or(|kind| session.folders(kind).next().is_none()) {
        return col().h_full().child(bar(search, kind.map(new_folder))).child(backdrop(nothing_yet(state, kind)));
    }
    let page = col().h_full().child(bar(search, toolbar(state, session, kind)));
    let entries = found(session, kind, &state.search.text, state.settings.order);
    if entries.is_empty() && !state.search.text.is_empty() {
        let clear = button(Tone::QuietOnSecret, "clear", None, "Limpar busca")
            .on_press(|s: &mut State| s.search = line());
        return page.child(backdrop(empty(
            &icons::MAGNIFYING_GLASS,
            theme::pin_setting(),
            "Nada achado",
            "Nenhum registro combina com a busca.",
            [clear],
        )));
    }
    let page = match session.open.and_then(|id| Some((id, session.entry(&id)?))) {
        Some((id, entry)) => page.child(open_entry(state, session, id, entry, cx)),
        None => page,
    };
    let rows = match kind {
        Some(kind) if state.search.text.is_empty() => by_folder(session, kind, &entries),
        _ => plain(&entries),
    };
    page.child(backdrop(list(rows)))
}

fn import_button(state: &State) -> El {
    let import = button(Tone::QuietOnSecret, "import", None, if state.busy { "Lendo" } else { "Importar CSV" });
    if state.busy { disabled(import) } else { import.on_press(|s: &mut State, tx: &mut Tx| s.choose_csv(tx)) }
}

fn toolbar(state: &State, session: &Session, kind: Option<Kind>) -> Vec<El> {
    let Some(kind) = kind else { return vec![import_button(state), new_button(None)] };
    if let Some(selected) = &session.selected {
        let count = format::count(selected.len(), "selecionado", "selecionados");
        let label = text(count).font(BODY).color(theme::text_on_secret_muted());
        let done = button(Tone::QuietOnSecret, "organize-done", None, "Concluir").on_press(|s: &mut State| {
            if let Some(session) = &mut s.session {
                session.selected = None;
            }
        });
        let mut all = vec![label];
        if !selected.is_empty() {
            all.push(
                button(Tone::PrimaryOnSecret, "move", None, "Mover para")
                    .on_press(move |s: &mut State| s.ask(Dialog::MoveTo(kind))),
            );
        }
        all.push(done);
        return all;
    }
    let organize = button(Tone::QuietOnSecret, "organize", Some(&icons::CHECK_CIRCLE), "Organizar").on_press(
        |s: &mut State| {
            if let Some(session) = &mut s.session {
                session.close_entry();
                session.selected = Some(HashSet::new());
            }
        },
    );
    vec![organize, new_folder(kind), new_button(Some(kind))]
}

fn new_folder(kind: Kind) -> El {
    button(Tone::QuietOnSecret, "new-folder", Some(&icons::FOLDER_PLUS), "Nova pasta").on_press(
        move |s: &mut State, tx: &mut Tx| {
            s.ask(Dialog::NewFolder(kind));
            tx.focus_when_shown("dialog-name", false);
        },
    )
}

fn nothing_yet(state: &State, kind: Option<Kind>) -> El {
    let (title, hint) = match kind {
        None => ("Cofre vazio", "Crie o primeiro ou traga as senhas do navegador."),
        Some(Kind::Password) => ("Nenhuma senha", "Crie a primeira ou traga as senhas do navegador."),
        Some(Kind::Note) => ("Nenhuma nota", "Guarde códigos e textos que só você deve ler."),
        Some(Kind::Wifi) => ("Nenhuma rede", "Guarde o nome e a senha das suas redes."),
    };
    let mut buttons = vec![new_button(kind)];
    if matches!(kind, None | Some(Kind::Password)) {
        buttons.push(import_button(state));
    }
    let (glyph, color) = kind.map_or((&icons::ROWS, theme::pin_setting()), |kind| (glyph(kind), pin_color(kind)));
    empty(glyph, color, title, hint, buttons)
}

fn plain(entries: &[(&Id, &Entry)]) -> Vec<Row> {
    entries.iter().enumerate().map(|(order, (id, _))| Row::Entry { id: **id, order, in_folder: false }).collect()
}

fn by_folder(session: &Session, kind: Kind, entries: &[(&Id, &Entry)]) -> Vec<Row> {
    let mut folders: Vec<(Option<Id>, String)> =
        session.folders(kind).map(|(id, name)| (Some(*id), name.to_string())).collect();
    if folders.is_empty() {
        return plain(entries);
    }
    folders.sort_by_cached_key(|(_, name)| format::fold(name));
    let known: HashSet<Id> = folders.iter().filter_map(|(id, _)| *id).collect();
    folders.push((None, "Sem pasta".into()));
    let mut rows = Vec::new();
    for (index, (id, name)) in folders.into_iter().enumerate() {
        // An entry whose folder is missing must still show up somewhere.
        let inside: Vec<Id> = entries
            .iter()
            .filter(|(_, entry)| entry.folder.filter(|folder| known.contains(folder)) == id)
            .map(|(id, _)| **id)
            .collect();
        rows.push(Row::Folder { id, name, count: inside.len() });
        if session.collapsed.contains(&id) {
            let warned = inside.iter().map(|id| session.problems.contains_key(id)).collect();
            rows.push(Row::Squeezed { id, entries: warned });
        } else {
            rows.extend(inside.into_iter().enumerate().map(|(order, id)| Row::Entry { id, order, in_folder: true }));
        }
        rows.push(Row::Gap(index));
    }
    rows
}

fn list(rows: Vec<Row>) -> El {
    let rows = Rc::new(rows);
    let keys = rows.clone();
    let rows = col()
        .key("rows")
        .role("list")
        .w_full()
        .growth(GrowthSpec { spring: STRETCH, ..GrowthSpec::default() })
        .virtual_rows(
            rows.len(),
            ROW,
            move |_: &State, i| {
                match &keys[i] {
                    Row::Folder { id, .. } => format!("folder-{}", folder_key(*id)),
                    Row::Entry { id, .. } => format!("entry-{}", format::hex(id)),
                    Row::Squeezed { id, .. } => format!("squeezed-{}", folder_key(*id)),
                    Row::Gap(index) => format!("gap-{index}"),
                }
                .into()
            },
            move |state: &State, i| {
                let Some(session) = &state.session else { return el() };
                match &rows[i] {
                    Row::Folder { id, name, count } => folder(session, *id, name, *count),
                    Row::Entry { id, order, in_folder } => match session.entry(id) {
                        Some(entry) => entry_row(state, session, *id, entry, *order, *in_folder),
                        None => el(),
                    },
                    Row::Squeezed { entries, .. } => squeezed(entries),
                    Row::Gap(_) => el().h(12.0),
                }
            },
        );
    col().key("list").w_full().h_full().scroll(ScrollSpec::default()).child(rows)
}

fn folder_key(id: Option<Id>) -> String {
    id.map_or("none".into(), |id| format::hex(&id))
}

fn folder(session: &Session, id: Option<Id>, name: &str, count: usize) -> El {
    let closed = session.collapsed.contains(&id);
    // The header is always drawn, even over an empty folder.
    if session.stretched == Some(id) {
        session.drawn_flat.set(true);
    }
    let toggle = move |s: &mut State, tx: &mut Tx| {
        let Some(session) = &mut s.session else { return };
        if session.collapsed.remove(&id) {
            session.stretched = Some(id);
            session.drawn_flat.set(false);
            tx.request_poll();
        } else {
            session.collapsed.insert(id);
        }
    };
    let muted = theme::text_on_identity_muted();
    let header = row()
        .key("folder-toggle")
        .role("button")
        .label(format!("{} {name}, {count}", if closed { "Abrir" } else { "Fechar" }))
        .expanded(!closed)
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .h(HEADER)
        .px(4.0)
        .gap(12.0)
        .center_y()
        .radius(theme::RADIUS_CONTROL)
        .hover(theme::text_on_identity().alpha(0.06))
        .focus_ring(2.0, 0.0, theme::focus())
        .on_press(toggle)
        .child(text(name).font(TITLE).color(theme::text_on_identity()).truncate().a11y_hidden())
        .child(text(count.to_string()).font(BODY).color(muted).grow(1.0).a11y_hidden())
        .child(text(if closed { "Abrir" } else { "Fechar" }).font(BODY).color(muted).a11y_hidden());
    let mut name_row = row().h(HEADER).pl(24.0).pr(8.0).gap(8.0).center_y().child(coil(HEADER, 2)).child(header);
    if let Some(id) = id
        && let Some(kind) = session.items.iter().find_map(|(known, item)| match item {
            crate::core::model::Item::Folder { kind, .. } if *known == id => Some(*kind),
            _ => None,
        })
    {
        let old = name.to_string();
        name_row = name_row
            .child(icon_button("rename", &icons::PENCIL_SIMPLE, &format!("Renomear {name}"), muted).on_press(
                move |s: &mut State, tx: &mut Tx| {
                    s.ask(Dialog::RenameFolder(id, kind));
                    s.form.name = rune::TextEdit::new(old.as_str());
                    s.form.name.set_single_line(true);
                    tx.focus_when_shown("dialog-name", false);
                },
            ))
            .child(
                icon_button("remove", &icons::TRASH, &format!("Excluir pasta {name}"), muted)
                    .on_press(move |s: &mut State| s.ask(Dialog::DeleteFolder(id, kind))),
            );
    }
    takes_entries(split(col().w(theme::NAME_WIDTH).child(name_row), el()).h(HEADER), id)
}

/// Dropping an entry on any part of a folder moves it there.
fn takes_entries(row: El, folder: Option<Id>) -> El {
    row.on_payload_drop_as::<State, Dragged>(move |s, dragged, _, tx| {
        tx.animated();
        tx.motion(TYPED);
        s.move_entries(&HashSet::from([dragged.0]), folder);
    })
}

/// A closed folder: its pins pressed together inside the spring.
fn squeezed(entries: &[bool]) -> El {
    let shown = entries.len().min(SQUEEZED);
    let height = (shown as f32 * 5.0).max(5.0);
    let mut shape = Shape::new();
    for (i, warned) in entries.iter().take(shown).enumerate() {
        let y = i as f32 * 5.0;
        let color = if *warned { theme::pin_misaligned() } else { theme::pin_setting() };
        shape = shape.rect([40.0, y, theme::NAME_WIDTH - 40.0, 4.0], color).rect(
            [theme::NAME_WIDTH, y, 256.0, 4.0],
            theme::pin_secret(),
        );
    }
    el().h(height + 4.0)
        .child(canvas(shape).size(theme::NAME_WIDTH + 256.0, height).absolute(0.0, 0.0))
        .child(coil(height + 4.0, (shown / 2).max(1)).absolute(24.0, 0.0))
}

fn entry_row(state: &State, session: &Session, id: Id, entry: &Entry, order: usize, in_folder: bool) -> El {
    let kind = entry.content.kind();
    let problem = session.problems.get(&id);
    let is_open = session.open == Some(id);
    let selected = session.selected.as_ref().map(|all| all.contains(&id));
    let folded = in_folder && order <= LAST_STAGGERED && session.stretched == Some(session.shelf(entry));
    let height = match (folded, in_folder) {
        (true, _) => 1.0,
        (_, true) => FOLDER_ROW,
        _ => ROW,
    };
    let ink = theme::text_on_pin();
    let left_glyph = match selected {
        Some(true) => &icons::CHECK_CIRCLE,
        Some(false) => &icons::CIRCLE,
        None => glyph(kind),
    };
    let detail = format::detail(entry);
    let warning = problem.map(|problem| format::problem(*problem));
    let mut label = format!("{}, {detail}", entry.name);
    if let Some(warning) = &warning {
        label = format!("{label}, {warning}");
    }
    let mut pin = row()
        .key("name-pin")
        .role("button")
        .label(label)
        .focusable(true)
        .h(theme::CONTROL_HEIGHT)
        .grow(1.0)
        .min_w(0.0)
        .pl(if in_folder { 36.0 } else { 16.0 })
        .pr(16.0)
        .gap(12.0)
        .center_y()
        .corners([theme::RADIUS_PIN, 0.0, 0.0, theme::RADIUS_PIN])
        .fill(if problem.is_some() { theme::pin_misaligned() } else { pin_color(kind) })
        .hover(theme::text_on_identity().alpha(0.18))
        .focus_ring(2.0, 1.0, theme::focus())
        .drag_payload(Dragged(id))
        .drag_preview_label(entry.name.clone())
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.request_poll();
            let Some(session) = &mut s.session else { return };
            match &mut session.selected {
                Some(all) => {
                    if !all.remove(&id) {
                        all.insert(id);
                    }
                }
                None if session.open == Some(id) => session.close_entry(),
                None => session.open_entry(id, false),
            }
        })
        .child(icon(left_glyph, 18.0).color(ink))
        .child(text(entry.name.clone()).font(BODY).color(ink).truncate().max_w(220.0).a11y_hidden())
        .child(
            text(detail)
                .font(BODY)
                .color(ink.alpha(0.78))
                .grow(1.0)
                .align(rune::Align::End)
                .truncate()
                .a11y_hidden(),
        );
    if is_open {
        pin = pin.border(2.0, theme::text_on_identity());
    }
    if let Some(on) = selected {
        pin = pin.role("checkbox").checked(on);
    }
    let mut left = el().w(theme::NAME_WIDTH).h(height);
    let mut holder = row().w_full().h_full().center_y().pl(if in_folder { 32.0 } else { 24.0 });
    if problem.is_some() {
        holder = holder.pr(8.0);
    }
    if !state.still.get() {
        // Typing a search also changes the rows, and those must not slide around.
        let arriving = state.search.content_revision() == line().content_revision();
        let slide = Curve::tween(0.24, Easing::EASE_OUT);
        holder = holder
            .key("pin-holder")
            .transition(Transition::asymmetric(Transition::offset(-theme::NAME_WIDTH, 0.0), Transition::opacity()))
            .transition_motion(slide, slide)
            .enter_delay(order.min(LAST_STAGGERED) as f32 * 0.03);
        if arriving {
            holder = holder.enter_in_instant();
        }
    }
    left = left.child(holder.child(pin));
    if in_folder {
        left = left.child(coil(height, 2).absolute(24.0, 0.0));
    }

    let mut right = row().h(height).pr(24.0).gap(12.0).center_y();
    if kind == Kind::Note {
        right = right.child(closed_secret(1, false));
    } else if let Content::Password { password, .. } | Content::Wifi { password, .. } = &entry.content {
        let cells = if state.settings.show_real_length { password.chars().count() } else { 16 };
        right = right.child(closed_secret(cells, false));
    }
    if let Some(warning) = warning {
        right = right.child(text(warning).font(BODY).color(theme::text_on_secret()).truncate().shrink().a11y_hidden());
    }
    right = right.child(el().grow(1.0));
    if selected.is_none() {
        let name = &entry.name;
        right = right
            .child(
                icon_button("copy", &icons::COPY, &format!("Copiar {name}"), theme::text_on_secret_muted())
                    .on_press(move |s: &mut State, tx: &mut Tx| s.copy(id, tx)),
            )
            .child(
                icon_button("show", &icons::EYE, &format!("Mostrar {name}"), theme::text_on_secret_muted()).on_press(
                    move |s: &mut State, tx: &mut Tx| {
                        tx.request_poll();
                        if let Some(session) = &mut s.session {
                            session.open_entry(id, true);
                        }
                    },
                ),
            );
    }
    let row = split(left, right).role("listitem");
    if !in_folder {
        return row.h(height);
    }
    takes_entries(row.animated_height(height, STRETCH).clip_y(), session.shelf(entry))
}

pub fn open_entry(state: &State, session: &Session, id: Id, entry: &Entry, cx: &mut Cx<State>) -> El {
    let shown = session.shown;
    let (lines, secret, extra) = match &entry.content {
        Content::Note { text } => return note::open(session, id, entry, text, cx),
        Content::Password { username, site, password, notes, .. } => ([username.as_str(), site.as_str()], password, notes),
        Content::Wifi { security, password, notes } => ([security.as_str(), ""], password, notes),
    };
    let drawing = if secret.is_empty() {
        row().h(96.0).px(24.0).center_y().child(text("Sem senha").font(TITLE).color(theme::text_on_secret_muted()))
    } else if shown {
        open_secret(secret)
    } else {
        closed_secret(if state.settings.show_real_length { secret.chars().count() } else { 16 }, true)
    };
    let mut body = col().gap(12.0).child(drawing).children(entry.content.totp().map(|totp| one_time_code(id, &totp)));
    if shown && !extra.is_empty() {
        body = body.child(
            text(extra.to_string())
                .font(BODY)
                .color(theme::text_on_secret())
                .px(24.0)
                .wrap()
                .max_h(120.0)
                .scroll(ScrollSpec::default()),
        );
    }
    let mut buttons = vec![
        button(Tone::PrimaryOnSecret, "opened-copy", Some(&icons::COPY), "Copiar senha")
            .on_press(move |s: &mut State, tx: &mut Tx| s.copy(id, tx)),
        show_button(id, shown, if shown { "Esconder" } else { "Mostrar" }),
    ];
    buttons.extend(edit_buttons(id));
    if !entry.history.is_empty() {
        buttons.push(
            button(Tone::QuietOnSecret, "opened-history", Some(&icons::CLOCK), "Senhas antigas")
                .on_press(move |s: &mut State| s.ask(Dialog::History(id))),
        );
    }
    let has_username = entry.content.kind() == Kind::Password && !lines[0].is_empty();
    let copy_username = has_username.then(|| {
        let username = lines[0].to_string();
        icon_button("copy-user", &icons::COPY, "Copiar usuário", theme::text_on_identity_muted()).on_press(
            move |s: &mut State, tx: &mut Tx| {
                tx.copy(username.clone());
                s.tell("Usuário copiado");
            },
        )
    });
    opened(&entry.name, pin_color(entry.content.kind()), lines, copy_username, body, actions(buttons))
}

fn one_time_code(id: Id, totp: &Totp) -> El {
    let now = jiff::Timestamp::now().as_second();
    let code = totp.code(now);
    let (left, right) = code.split_at(code.len() / 2);
    let muted = theme::text_on_secret_muted();
    row()
        .key("one-time-code")
        .px(24.0)
        .gap(12.0)
        .center_y()
        .child(text("Código 2FA").font(BODY).color(muted))
        .child(text(format!("{left} {right}")).font(TITLE).color(theme::text_on_secret()).a11y_hidden())
        .child(
            icon_button("copy-code", &icons::COPY, "Copiar código 2FA", muted)
                .on_press(move |s: &mut State, tx: &mut Tx| s.copy_code(id, tx)),
        )
        .child(text(format!("Troca em {} s", totp.seconds_left(now))).font(BODY).color(muted).a11y_hidden())
}

pub fn show_button(id: Id, shown: bool, label: &str) -> El {
    button(Tone::QuietOnSecret, "opened-show", Some(if shown { &icons::EYE_SLASH } else { &icons::EYE }), label)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.request_poll();
            if let Some(session) = &mut s.session {
                session.open_entry(id, !shown);
            }
        })
}

pub fn edit_buttons(id: Id) -> [El; 2] {
    [
        button(Tone::QuietOnSecret, "opened-edit", Some(&icons::PENCIL_SIMPLE), "Editar")
            .on_press(move |s: &mut State, tx: &mut Tx| s.edit_entry(id, tx)),
        button(Tone::QuietOnSecret, "opened-delete", Some(&icons::TRASH), "Excluir")
            .on_press(move |s: &mut State| s.ask(Dialog::DeleteEntry(id))),
    ]
}


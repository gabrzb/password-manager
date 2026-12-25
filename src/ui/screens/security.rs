use std::collections::HashMap;

use rune::{El, ScrollSpec, Tx, col, el, icon, row, text};

use super::{backdrop, bar, empty, entries, phone_search, plain_area};
use crate::core::model::{Content, Entry, Id, Item, Kind};
use crate::ui::components::{Side, Tone, bracket, button, key_on_ring, search_field};
use crate::ui::state::{Session, State};
use crate::ui::theme::{self, BODY};
use crate::ui::{format, icons, layout};

/// Narrower than this, the reason of a warning goes on its pin, like on a phone.
const REASONS_BESIDE: f32 = 1100.0;
const FIX_WIDTH: f32 = 112.0;
const IGNORE_WIDTH: f32 = 113.0;
const REASON_WIDTH: f32 = 211.0;

pub fn view(state: &State, session: &Session) -> El {
    let total = session.total(Some(Kind::Password));
    let hint = format::search_hint("nas", Some(Kind::Password), total);
    let search = search_field(Side::Identity, &hint, &state.search);
    let found: Vec<_> = entries::found(session, Some(Kind::Password), &state.search.text, state.settings.order)
        .into_iter()
        .filter(|(id, _)| session.problems.contains_key(*id))
        .map(|(id, entry)| (*id, entry))
        .collect();
    let content = if found.is_empty() {
        let hint = if state.search.text.is_empty() {
            "Nenhuma senha com aviso. A conta é feita aqui, sem mandar nada para fora."
        } else {
            "Nenhum aviso combina com a busca."
        };
        let nothing = empty(&icons::SHIELD, theme::pin_note(), "Tudo na linha", hint, []);
        plain_area(nothing)
    } else if layout::compact() {
        let list = col().key("list").w_full().grow(1.0).min_h(0.0).fill(theme::surface_identity());
        let current = found.iter().find(|(id, _)| session.open == Some(*id)).unwrap_or(&found[0]);
        let list = list.scroll(ScrollSpec::default());
        col()
            .grow(1.0)
            .min_h(0.0)
            .child(list.child(warnings_on_phone(state, session, &by_password(&found), current.0)))
            .child(
                row()
                    .key("warning-actions")
                    .role("toolbar")
                    .h(layout::BOTTOM_BAR)
                    .px(16.0)
                    .gap(8.0)
                    .center_y()
                    .fill(theme::surface_navigation())
                    .child(ignore_button(Tone::QuietOnIdentity, current.0, current.1).h(52.0).grow(1.0))
                    .child(fix_button(Tone::PrimaryOnIdentity, current.0, current.1).h(52.0).grow(1.0)),
            )
    } else {
        let list = col().key("list").w_full().h_full().scroll(ScrollSpec::default());
        backdrop(list.child(warnings(state, session, &by_password(&found))))
    };
    col().h_full().child(if layout::compact() { phone_search(search) } else { bar(search, []) }).child(content)
}

type Warned<'a> = (Id, &'a Entry);

/// Entries with the same password hang from the same key.
fn by_password<'a>(found: &[Warned<'a>]) -> Vec<Vec<Warned<'a>>> {
    let mut groups: Vec<Vec<Warned>> = Vec::new();
    let mut known: HashMap<&str, usize> = HashMap::new();
    for (id, entry) in found {
        let group = *known.entry(password(entry).unwrap_or_default()).or_insert(groups.len());
        if group == groups.len() {
            groups.push(Vec::new());
        }
        groups[group].push((*id, entry));
    }
    groups
}

/// The pins of a group at the left, tied to its key.
fn hung(state: &State, group: &[Warned], pins: Vec<El>, look: Hung) -> El {
    let Hung { side, start, end, tall, pitch, reach, key, room } = look;
    let height = pitch * (group.len() - 1) as f32 + tall;
    let teeth = state.teeth(password(group[0].1).unwrap_or_default());
    let middle = (height - key) / 2.0;
    let left = end + reach - key * 0.2;
    let mut all = el().w_full().h(height).child(
        bracket(group.len(), pitch, tall, reach).absolute(end, 0.0),
    );
    for (k, pin) in pins.into_iter().enumerate() {
        all = all.child(pin.absolute(start, pitch * k as f32).size(end - start, tall));
    }
    all.child(key_on_ring(side, teeth, key, room - left).absolute(left, middle))
}

struct Hung {
    side: Side,
    /// Where the pins start and end.
    start: f32,
    end: f32,
    tall: f32,
    pitch: f32,
    /// Distance from the pins to the ring of the key.
    reach: f32,
    key: f32,
    /// Where the longest key ends.
    room: f32,
}

fn warnings(state: &State, session: &Session, groups: &[Vec<Warned>]) -> El {
    const TALL: f32 = 56.0;
    const PITCH: f32 = 68.0;
    let width = layout::page_width();
    let beside = width >= REASONS_BESIDE;
    let buttons = width - layout::margin() - FIX_WIDTH - 8.0 - IGNORE_WIDTH;
    let room = buttons - 20.0 - if beside { REASON_WIDTH } else { 0.0 };
    let mut all = col().key("warnings").w_full().pt(20.0).pb(24.0);
    for (k, group) in groups.iter().enumerate() {
        if k > 0 {
            all = all.child(el().h(if groups[k - 1].len() > 1 { 44.0 } else { 24.0 }));
        }
        let shared = group.len() > 1;
        let pins = group.iter().map(|(id, entry)| {
            let reason = reason(session, *id, entry);
            let under = if beside { format::detail(entry) } else { reason.clone() };
            pin(entry, &under).label(format!("{}, {reason}", entry.name)).role("group")
        });
        let look = Hung {
            side: Side::Secret,
            start: layout::margin(),
            end: layout::name_width() - 40.0,
            tall: TALL,
            pitch: PITCH,
            reach: if shared { 58.0 } else { 38.0 },
            key: if shared && room - layout::name_width() > 260.0 { 96.0 } else { 60.0 },
            room,
        };
        let mut area = hung(state, group, pins.collect(), look);
        for (row_index, (id, entry)) in group.iter().enumerate() {
            let line = row()
                .key(format!("warning-{}", format::hex(id)))
                .absolute(if beside { buttons - REASON_WIDTH } else { buttons }, PITCH * row_index as f32)
                .h(TALL)
                .center_y()
                .children(beside.then(|| {
                    let reason = text(reason(session, *id, entry)).font(BODY).color(theme::text_on_secret());
                    el().w(REASON_WIDTH).pr(12.0).child(reason.wrap().max_lines(2)).a11y_hidden()
                }))
                .child(fix_button(Tone::PrimaryOnSecret, *id, entry).px(0.0).w(FIX_WIDTH))
                .child(el().w(8.0))
                .child(ignore_button(Tone::QuietOnSecret, *id, entry).px(0.0).w(IGNORE_WIDTH));
            area = area.child(line);
        }
        all = all.child(area);
    }
    all
}

fn warnings_on_phone(state: &State, session: &Session, groups: &[Vec<Warned>], current: Id) -> El {
    let width = layout::page_width();
    let mut all = col().key("warnings").w_full().pt(8.0).pb(20.0).gap(16.0);
    for group in groups {
        let pins = group.iter().map(|&(id, entry)| {
            let reason = reason(session, id, entry);
            let mut pin = pin(entry, &reason)
                .key(format!("warning-{}", format::hex(&id)))
                .role("button")
                .label(format!("{}, {reason}", entry.name))
                .focusable(true)
                .hover(theme::text_on_identity().alpha(0.18))
                .focus_ring(2.0, 1.0, theme::focus())
                .on_press(move |s: &mut State| {
                    if let Some(session) = &mut s.session {
                        session.open_entry(id, false);
                    }
                });
            if id == current {
                pin = pin.border(2.0, theme::outline());
            }
            pin
        });
        let shared = group.len() > 1;
        let look = Hung {
            side: Side::Identity,
            start: 16.0,
            end: width - 142.0,
            tall: 54.0,
            pitch: 62.0,
            reach: 30.0,
            key: if shared { 60.0 } else { 50.0 },
            room: width - 12.0,
        };
        all = all.child(hung(state, group, pins.collect(), look));
    }
    all
}

fn pin(entry: &Entry, under: &str) -> El {
    let ink = theme::text_on_pin();
    let compact = layout::compact();
    row()
        .pl(if compact { 16.0 } else { 20.0 })
        .pr(if compact { 4.0 } else { 10.0 })
        .gap(if compact { 10.0 } else { 12.0 })
        .center_y()
        .corners([28.0, 0.0, 0.0, 28.0])
        .fill(theme::pin_misaligned())
        .child(icon(entries::glyph(Kind::Password), 18.0).color(ink))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(entry.name.clone()).font(BODY).color(ink).truncate())
                .child(text(under.to_string()).font(entries::SMALL).color(ink.alpha(0.85)).truncate())
                .a11y_hidden(),
        )
}

fn fix_button(tone: Tone, id: Id, entry: &Entry) -> El {
    button(tone, "fix", None, "Trocar senha").label(format!("Trocar senha de {}", entry.name)).on_press(
        move |s: &mut State, tx: &mut Tx| {
            s.edit_entry(id, tx);
            s.fill_generated();
            s.tell("Senha nova sorteada. Troque no site antes de salvar aqui; a atual continua no cofre até você salvar.");
        },
    )
}

fn ignore_button(tone: Tone, id: Id, entry: &Entry) -> El {
    button(tone, "ignore", None, "Ignorar aviso").label(format!("Ignorar aviso de {}", entry.name)).on_press(
        move |s: &mut State| {
            let Some(entry) = s.session.as_ref().and_then(|session| session.entry(&id)) else { return };
            let entry = Entry { ignored: true, ..entry.clone() };
            s.apply(vec![(id, Item::Entry(entry))], &[]);
        },
    )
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

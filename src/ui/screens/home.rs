use rune::{Align, El, ScrollSpec, Tx, col, el, icon, row, text};

use super::entries::{glyph, mark_color, pin_color};
use crate::core::health::Problem;
use crate::core::model::{Entry, Kind};
use crate::ui::components::{Pin, Side, Tone, VaultLock, button, icon_button, search_field};
use crate::ui::format;
use crate::ui::icons;
use crate::ui::layout;
use crate::ui::state::{Page, Screen, Session, State};
use crate::ui::theme::{self, BODY, DISPLAY, HEADLINE, TITLE};

const SHOWN_USED: usize = 4;
/// Narrowest space for the name over a pin.
const NAME_ROOM: f32 = 92.0;
const USED_HEIGHT: f32 = 110.0;

type Shown<'a> = Vec<(&'a Entry, Option<Problem>)>;

pub fn view(state: &State, session: &Session) -> El {
    if layout::compact() { phone(state, session) } else { desktop(state, session) }
}

/// The entries that have a pin, with the warnings first.
fn shown(session: &Session, slots: usize) -> Shown<'_> {
    let mut all: Shown = session.entries().map(|(id, entry)| (entry, session.problems.get(id).copied())).collect();
    all.sort_by_key(|(entry, problem)| (problem.is_none(), entry.content.kind() as u8, format::fold(&entry.name)));
    all.truncate(slots);
    all
}

fn pins(entries: &Shown) -> Vec<Pin> {
    let pin = |(entry, problem): &(&Entry, Option<Problem>)| {
        let misaligned = problem.is_some();
        Pin { color: if misaligned { theme::pin_misaligned() } else { pin_color(entry.content.kind()) }, misaligned }
    };
    entries.iter().map(pin).collect()
}

fn desktop(state: &State, session: &Session) -> El {
    const CEILING: f32 = 296.0;
    let (width, window) = (layout::page_width(), layout::size().1);
    let line = (window - 400.0).max(436.0);
    let height = window.max(line + 226.0 + USED_HEIGHT);
    let (first, bow) = (76.0, 110.0);
    let to = width - 24.0 - bow;
    let room = to - bow - 32.0 - first;
    let step = (room / 8.0).clamp(NAME_ROOM, 102.0);
    let slots = (room / step + 0.01) as usize + 1;
    let lock = VaultLock {
        from: 20.0,
        to,
        line,
        ceiling: CEILING,
        blade: line + 48.0,
        height: 92.0,
        bow,
        first,
        step,
        pin: 48.0,
        raise: 58.0,
        driver: 32.0,
        slots,
        upright: false,
    };
    let entries = shown(session, slots);
    let mut page = el()
        .key("lock")
        .size(width, height)
        .child(el().absolute(0.0, line).size(width, height - line).fill(theme::surface_identity()))
        .child(lock.view([width, height], &pins(&entries), state.unlocking.arriving() * width).absolute(0.0, 0.0))
        .child(
            row()
                .absolute(0.0, 0.0)
                .w(width)
                .h(72.0)
                .px(24.0)
                .center_y()
                .justify_between()
                .child(search(state, session).w(372.0))
                .child(super::entries::new_button(None)),
        )
        .child(summary(session).absolute(24.0, 84.0).w(width - 48.0));
    for (k, (entry, problem)) in entries.iter().enumerate() {
        let line = |content: String, ink| text(content).font(BODY).color(ink).align(Align::Center).w(step - 4.0);
        page = page.child(
            col()
                .key(format!("pin-name-{k}"))
                .absolute(lock.center(k) - step / 2.0 + 2.0, CEILING - 70.0)
                .size(step - 4.0, 62.0)
                .justify_end()
                .opacity(state.unlocking.name(k))
                .opacity_motion(rune::Curve::Instant)
                .child(line(entry.name.clone(), theme::text_on_secret()).wrap().max_lines(2))
                .children(problem.map(|problem| line(brief(problem).into(), theme::text_on_secret_muted()))),
        );
    }
    page = page.child(used(session, width - 48.0).absolute(24.0, line + 226.0));
    col().h_full().w_full().scroll(ScrollSpec::default()).child(page)
}

fn phone(state: &State, session: &Session) -> El {
    const TOP: f32 = 170.0;
    const PITCH: f32 = 46.0;
    let (width, page) = (layout::page_width(), layout::size().1 - layout::TOP_BAR);
    let slots = (((page - TOP - 200.0) / PITCH) as usize).max(3);
    let entries = shown(session, slots);
    let end = TOP + 14.0 + slots as f32 * PITCH;
    let bow = 51.0;
    let height = page.max(end + 186.0);
    let to = height - bow - 14.0;
    let lock = VaultLock {
        from: TOP - 12.0,
        to,
        line: 78.0,
        ceiling: 0.0,
        blade: width - 86.0,
        height: 70.0,
        bow,
        first: TOP + 34.0,
        step: PITCH,
        pin: 40.0,
        raise: 30.0,
        driver: 26.0,
        slots,
        upright: true,
    };
    let mut content = el()
        .key("lock")
        .size(width, height)
        .child(el().absolute(0.0, end).size(width, height - end).fill(theme::surface_identity()))
        .child(el().absolute(78.0, TOP).size(width - 78.0, end - TOP).fill(theme::surface_identity()))
        .child(lock.view([width, height], &pins(&entries), state.unlocking.arriving() * height).absolute(0.0, 0.0))
        .child(search(state, session).absolute(16.0, 12.0).w(width - 32.0).h(44.0))
        .child(summary(session).absolute(16.0, 66.0).w(width - 32.0));
    for (k, (entry, problem)) in entries.iter().enumerate() {
        let left = if problem.is_some() { 60.0 } else { 90.0 };
        let ink = theme::text_on_pin();
        content = content.child(
            row()
                .key(format!("pin-name-{k}"))
                .absolute(left, lock.center(k) - 20.0)
                .size(width - 100.0 - left, 40.0)
                .gap(8.0)
                .center_y()
                .opacity(state.unlocking.name(k))
                .opacity_motion(rune::Curve::Instant)
                .child(text(entry.name.clone()).font(BODY).color(ink).truncate().grow(1.0).min_w(0.0))
                .children(problem.map(|problem| text(brief(problem)).font(BODY).color(ink))),
        );
    }
    content = content
        .child(used(session, width - 118.0).absolute(16.0, end + 16.0))
        .child(super::entries::new_button(None).absolute(width - bow - 28.0, to - 28.0));
    col().h_full().w_full().scroll(ScrollSpec::default()).child(content)
}

fn search(state: &State, session: &Session) -> El {
    search_field(Side::Secret, &format::search_hint("nos", None, session.total(None)), &state.search)
}

/// A warning that fits over a pin.
fn brief(problem: Problem) -> &'static str {
    match problem {
        Problem::Common => "Muito comum",
        Problem::Short(_) => "Curta",
        Problem::Repeated => "Repetida",
        Problem::Weak => "Fraca",
        Problem::Old => "Antiga",
    }
}

fn summary(session: &Session) -> El {
    let (warnings, total) = (session.problems.len(), session.total(Some(Kind::Password)));
    let import = || {
        button(Tone::PrimaryOnSecret, "import", None, "Importar CSV")
            .on_press(|s: &mut State, tx: &mut Tx| s.choose_csv(tx))
    };
    let (title, detail, action) = if total == 0 {
        let title = if session.total(None) == 0 { "Cofre vazio" } else { "Nenhuma senha" };
        (title.to_string(), "Crie a primeira senha ou traga as do navegador.".into(), Some(import()))
    } else if warnings == 0 {
        ("Tudo na linha".into(), format!("{} sem aviso.", format::kind_count(Some(Kind::Password), total)), None)
    } else {
        let detail = match total - warnings {
            0 => String::new(),
            1 => "A outra está segura.".into(),
            left => format!("As outras {left} estão seguras."),
        };
        let fix = button(Tone::PrimaryOnSecret, "fix", None, "Ver os avisos")
            .on_press(|s: &mut State, tx: &mut Tx| s.go(Screen::Page(Page::Security), tx));
        (format!("{} fora da linha", format::kind_count(Some(Kind::Password), warnings)), detail, Some(fix))
    };
    let compact = layout::compact();
    col()
        .key("summary")
        .gap(10.0)
        .child(
            text(title)
                .font(if compact { HEADLINE } else { DISPLAY })
                .color(theme::text_on_secret())
                .truncate(),
        )
        .child(
            row()
                .gap(if compact { 12.0 } else { 16.0 })
                .center_y()
                .children(action.map(|action| if compact { action.h(44.0) } else { action }))
                .child(text(detail).font(BODY).color(theme::text_on_secret_muted()).wrap().shrink()),
        )
}

fn used(session: &Session, width: f32) -> El {
    let compact = layout::compact();
    let list = col()
        .key("used")
        .w(width)
        .gap(if compact { 4.0 } else { 16.0 })
        .child(text("Usados agora").font(TITLE).color(theme::text_on_identity()));
    if session.used.is_empty() {
        let hint = "Os registros que você usar aparecem aqui até o cofre ser bloqueado.";
        return list.child(text(hint).font(BODY).color(theme::text_on_identity_muted()).wrap());
    }
    let zone = jiff::tz::TimeZone::system();
    let count = if compact { 2 } else { SHOWN_USED };
    let gap = 40.0;
    let cell = if compact { width } else { (width - gap * (count - 1) as f32) / count as f32 };
    let cells = session.used.iter().take(count).filter_map(|(id, at)| {
        let (id, entry) = (*id, session.entry(id)?);
        let kind = entry.content.kind();
        let time = at.to_zoned_datetime(zone.clone());
        let verb = if kind == Kind::Note { "Lida" } else { "Usada" };
        let (ink, muted) = (theme::text_on_identity(), theme::text_on_identity_muted());
        Some(
            row()
                .key(format!("used-{}", format::hex(&id)))
                .w(cell)
                .h(48.0)
                .gap(12.0)
                .center_y()
                .child(icon(glyph(kind), 20.0).color(mark_color(kind)))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(text(entry.name.clone()).font(BODY).color(ink).truncate())
                        .child(
                            text(format!("{verb} às {:02}:{:02}", time.hour(), time.minute())).font(BODY).color(muted),
                        ),
                )
                .child(
                    icon_button("copy", &icons::COPY, &format!("Copiar {}", entry.name), ink)
                        .on_press(move |s: &mut State, tx: &mut Tx| s.copy(id, tx)),
                ),
        )
    });
    if compact { list.children(cells) } else { list.child(row().gap(gap).children(cells)) }
}

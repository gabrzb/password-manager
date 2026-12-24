use rune::{El, ScrollSpec, Tx, col, icon, row, text};

use super::blank;
use super::entries::{glyph, mark_color, pin_color};
use crate::core::model::Kind;
use crate::ui::components::{Pin, Side, Tone, button, icon_button, lock_row, search_field};
use crate::ui::format;
use crate::ui::icons;
use crate::ui::layout;
use crate::ui::state::{Page, Screen, Session, State};
use crate::ui::theme::{self, BODY, DISPLAY, HEADLINE};

const SHOWN_PINS: usize = 60;
const SHOWN_WARNINGS: usize = 4;
const SHOWN_USED: usize = 4;

pub fn view(state: &State, session: &Session) -> El {
    let (width, height) = (layout::page_width(), layout::size().1);
    let compact = layout::compact();
    let top = if compact { 340.0 } else { (height * 0.6).clamp(340.0, 460.0) };
    let pins: Vec<Pin> = session
        .entries()
        .take(SHOWN_PINS)
        .map(|(id, entry)| {
            let misaligned = session.problems.contains_key(id);
            let color = if misaligned { theme::pin_misaligned() } else { pin_color(entry.content.kind()) };
            Pin { color, misaligned }
        })
        .collect();
    let total = session.total(None);
    let search = search_field(Side::Secret, &format::search_hint("nos", None, total), &state.search);
    let margin = layout::margin();
    let (shown, name_room) = if compact { (2, (width - margin * 2.0 - 24.0) / 2.0) } else { (SHOWN_WARNINGS, 180.0) };
    let mut names = row().key("warnings").absolute(margin, 84.0).gap(if compact { 24.0 } else { 32.0 });
    for (id, problem) in session.problems.iter().take(shown) {
        let Some(entry) = session.entry(id) else {
            continue;
        };
        names = names.child(
            col()
                .child(text(entry.name.clone()).font(BODY).color(theme::text_on_secret()).truncate().max_w(name_room))
                .child(
                    text(format::problem(*problem))
                        .font(BODY)
                        .color(theme::text_on_secret_muted())
                        .truncate()
                        .max_w(name_room),
                ),
        );
    }
    let lock = col()
        .key("lock")
        .h(top)
        .child(lock_row(width, top, &pins, state.unlocking.arriving()).absolute(0.0, 0.0))
        .child(
            row()
                .h(72.0)
                .px(margin)
                .gap(12.0)
                .center_y()
                .justify_between()
                .child(if compact { search.grow(1.0).min_w(0.0) } else { search.w(372.0) })
                .children((!compact).then(|| super::entries::new_button(None))),
        )
        .child(names);
    if compact {
        return col().h_full().fill(theme::surface_identity()).scroll(ScrollSpec::default()).child(lock).child(
            col()
                .key("now")
                .w_full()
                .gap(32.0)
                .px(margin)
                .pt(8.0)
                .pb(layout::FLOATING_ROOM)
                .child(pending(session))
                .child(used(session)),
        );
    }
    col().h_full().child(lock).child(
        row()
            .key("now")
            .grow(1.0)
            .min_h(0.0)
            .gap(48.0)
            .padding(24.0)
            .fill(theme::surface_identity())
            .child(pending(session))
            .child(used(session)),
    )
}

fn pending(session: &Session) -> El {
    let (warnings, total) = (session.problems.len(), session.total(Some(Kind::Password)));
    let side = col().gap(16.0).justify_center();
    let side = if layout::compact() { side.w_full() } else { side.w(360.0).h_full() };
    if total == 0 {
        let title = if session.total(None) == 0 { "Cofre vazio" } else { "Nenhuma senha" };
        return side
            .child(
                text(title)
                    .font(if layout::compact() { HEADLINE } else { DISPLAY })
                    .color(theme::text_on_identity())
                    .wrap(),
            )
            .child(
                text("Crie a primeira senha ou traga as do navegador.")
                    .font(BODY)
                    .color(theme::text_on_identity_muted())
                    .wrap(),
            )
            .child(
                button(Tone::PrimaryOnIdentity, "import", None, "Importar CSV")
                    .w_fit()
                    .on_press(|s: &mut State, tx: &mut Tx| s.choose_csv(tx)),
            );
    }
    let (title, detail) = if warnings == 0 {
        ("Tudo na linha".to_string(), format!("{} sem aviso.", format::kind_count(Some(Kind::Password), total)))
    } else {
        let left = total - warnings;
        let detail = match left {
            0 => String::new(),
            1 => "A outra está segura.".into(),
            _ => format!("As outras {left} estão seguras."),
        };
        (format!("{}\nfora da linha", format::kind_count(Some(Kind::Password), warnings)), detail)
    };
    let side = side
        .child(
            text(title)
                .font(if layout::compact() { HEADLINE } else { DISPLAY })
                .color(theme::text_on_identity())
                .wrap(),
        )
        .child(text(detail).font(BODY).color(theme::text_on_identity_muted()));
    if warnings == 0 {
        return side;
    }
    side.child(
        button(Tone::PrimaryOnIdentity, "fix", None, "Ver os avisos")
            .w_fit()
            .on_press(|s: &mut State, tx: &mut Tx| s.go(Screen::Page(Page::Security), tx)),
    )
}

fn used(session: &Session) -> El {
    let mut list = col().key("used").justify_center();
    list = if layout::compact() { list.w_full() } else { list.grow(1.0).min_w(0.0).h_full() };
    if session.used.is_empty() {
        return list.child(blank("Usados agora", "Os registros que você usar aparecem aqui até o cofre ser bloqueado."));
    }
    let zone = jiff::tz::TimeZone::system();
    for (id, at) in session.used.iter().take(SHOWN_USED) {
        let Some(entry) = session.entry(id) else {
            continue;
        };
        let (id, kind) = (*id, entry.content.kind());
        let time = at.to_zoned_datetime(zone.clone());
        let verb = if kind == Kind::Note { "Lida" } else { "Usada" };
        list = list.child(
            row()
                .key(format!("used-{}", format::hex(&id)))
                .h(52.0)
                .gap(12.0)
                .center_y()
                .child(icon(glyph(kind), 20.0).color(mark_color(kind)))
                .child(text(entry.name.clone()).font(BODY).color(theme::text_on_identity()).grow(1.0).truncate())
                .child(
                    text(format!("{verb} às {:02}:{:02}", time.hour(), time.minute()))
                        .font(BODY)
                        .color(theme::text_on_identity_muted()),
                )
                .child(
                    icon_button("copy", &icons::COPY, &format!("Copiar {}", entry.name), theme::text_on_identity())
                        .on_press(move |s: &mut State, tx: &mut Tx| s.copy(id, tx)),
                ),
        );
    }
    list
}

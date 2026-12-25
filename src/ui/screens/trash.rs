use jiff::Timestamp;
use rune::{El, ScrollSpec, col, el, icon, row, text};

use super::entries::{glyph, pin_color};
use super::{backdrop, empty, plain_area, title_bar};
use crate::core::model::{Entry, Id};
use crate::ui::components::{Tone, button, icon_button, info_button, name_side, split};
use crate::ui::dialog::Dialog;
use crate::ui::state::{Session, State};
use crate::ui::theme::{self, BODY, TITLE};
use crate::ui::{format, icons, info, layout};

pub fn view(state: &State, session: &Session) -> El {
    let trash = session.trash();
    let title = text("Lixeira").font(TITLE).color(theme::text_on_identity());
    let info = info::beside_actions(state).then(info_button);
    if trash.is_empty() {
        let nothing = empty(&icons::TRASH, theme::pin_setting(), "Lixeira vazia", []);
        return col().h_full().child(title_bar(title, info.into_iter().collect())).child(plain_area(nothing));
    }
    let clear = button(Tone::QuietOnSecret, "empty-trash", Some(&icons::TRASH), "Esvaziar lixeira")
        .on_press(|s: &mut State| s.ask(Dialog::EmptyTrash));
    let now = Timestamp::now().as_second();
    let mut list = col().key("list").role("list").w_full().h_full().scroll(ScrollSpec::default());
    for (id, entry) in trash {
        list = list.child(deleted_row(id, entry, entry.days_left(now).unwrap_or(0)));
    }
    col().h_full().child(title_bar(title, info.into_iter().chain([clear]).collect())).child(backdrop(list))
}

fn deleted_row(id: Id, entry: &Entry, days: i64) -> El {
    let (ink, name) = (theme::text_on_pin(), &entry.name);
    let detail = text(format::detail(entry)).font(BODY).color(ink.alpha(0.78));
    let compact = layout::compact();
    let pin = row()
        .h(theme::CONTROL_HEIGHT)
        .px(16.0)
        .gap(12.0)
        .center_y()
        .corners([theme::RADIUS_PIN, 0.0, 0.0, theme::RADIUS_PIN])
        .fill(pin_color(entry.content.kind()))
        .child(icon(glyph(entry.content.kind()), 18.0).color(ink))
        .child(text(name.clone()).font(BODY).color(ink).truncate().max_w(220.0).shrink())
        .children((!compact).then(|| detail.grow(1.0).align(rune::Align::End).truncate()));
    let left = name_side().h(48.0).pl(layout::margin()).justify_center().child(pin);
    let restore = move |s: &mut State| s.restore_entry(id);
    let purge = icon_button("purge", &icons::TRASH, &format!("Excluir {name} de vez"), theme::text_on_secret_muted())
        .on_press(move |s: &mut State| s.ask(Dialog::Purge(id)));
    let row_of = |right: El| split(left, right).key(format!("deleted-{}", format::hex(&id))).role("listitem");
    if compact {
        let days = format!("{} d", days.max(1));
        let back = icon_button("restore", &icons::CLOCK, &format!("Restaurar {name}"), theme::text_on_secret());
        return row_of(
            row()
                .h(48.0)
                .pl(8.0)
                .pr(4.0)
                .center_y()
                .child(text(days).font(BODY).color(theme::text_on_secret_muted()).grow(1.0))
                .child(back.on_press(restore))
                .child(purge),
        );
    }
    let left_days = match days {
        0 | 1 => "Some em menos de 1 dia".to_string(),
        _ => format!("Some em {days} dias"),
    };
    let round = theme::RADIUS_PIN;
    let right = row()
        .h(48.0)
        .pr(24.0)
        .gap(12.0)
        .center_y()
        .child(el().w(120.0).h(theme::CONTROL_HEIGHT).corners([0.0, round, round, 0.0]).fill(theme::pin_secret()))
        .child(text(left_days).font(BODY).color(theme::text_on_secret()))
        .child(el().grow(1.0))
        .child(
            button(Tone::QuietOnSecret, "restore", None, "Restaurar")
                .label(format!("Restaurar {name}"))
                .on_press(restore),
        )
        .child(purge);
    row_of(right)
}

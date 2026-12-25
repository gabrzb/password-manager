use rune::{El, Spring, Tx, col, el, text};

use super::entries;
use crate::core::model::{Entry, Id};
use crate::ui::components::{Tone, button};
use crate::ui::icons;
use crate::ui::state::{Session, State};
use crate::ui::theme;
use crate::ui::{format, layout};

const READING: rune::tok::TextStyle = rune::tok::TextStyle::new(20.0, 400.0).lh(28.0);

pub fn open(session: &Session, id: Id, entry: &Entry, note: &str) -> El {
    let shown = session.shown;
    let mut lines = col().key("note").w_full().gap(4.0);
    for (index, line) in note.lines().enumerate() {
        if line.trim().is_empty() {
            lines = lines.child(el().key(format!("line-{index}")).h(36.0));
            continue;
        }
        let key = format!("line-{index}");
        let visible = shown || session.hovered_line == Some(index);
        let body = text(if visible { line.to_string() } else { cover(line) })
            .font(READING)
            .color(if visible { theme::text_on_secret() } else { theme::pin_secret() })
            .wrap()
            .grow(1.0);
        let mut row = el()
            .key(key)
            .pt(4.0)
            .pb(4.0)
            .radius(4.0)
            .on_hover_change(move |s: &mut State, over, _| {
                let Some(session) = &mut s.session else {
                    return;
                };
                if over {
                    session.hovered_line = Some(index);
                } else if session.hovered_line == Some(index) {
                    session.hovered_line = None;
                }
            })
            .child(body);
        row = if visible { row } else { row.fill(theme::pin_secret()).a11y_hidden() };
        lines = lines.child(row.motion(Spring::new(0.18, 0.0)));
    }
    let compact = layout::compact();
    let width = entries::opened_width();
    let tall = if compact { 72.0 } else { 96.0 };
    let count = text(format::detail(entry)).font(entries::VALUE).color(theme::text_on_pin()).pr(tall * 0.24);
    let head = entries::tag(&entry.name, theme::pin_note(), width, tall, tall / 2.0).child(count);
    let copy = button(Tone::PrimaryOnSecret, "opened-copy", Some(&icons::COPY), "Copiar")
        .on_press(move |s: &mut State, tx: &mut Tx| s.copy(id, tx));
    let show = entries::show_button(id, shown, if shown { "Esconder" } else { "Mostrar tudo" });
    let [edit, delete] = entries::edit_buttons(id);
    let (buttons, main) = if compact { (vec![show, edit], Some(copy)) } else { (vec![copy, show, edit], None) };
    entries::opened(head, vec![lines], buttons, delete, main)
}

fn cover(line: &str) -> String {
    line.chars().map(|c| if c.is_whitespace() { ' ' } else { 'n' }).collect()
}

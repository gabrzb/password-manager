use rune::{El, ScrollSpec, Spring, Tx, col, el, text};

use super::{actions, entries, opened};
use crate::core::model::{Entry, Id};
use crate::ui::components::{Tone, button};
use crate::ui::icons;
use crate::ui::state::{Session, State};
use crate::ui::theme;
use crate::ui::{format, layout};

const READING: rune::tok::TextStyle = rune::tok::TextStyle::new(16.0, 400.0);

pub fn open(session: &Session, id: Id, entry: &Entry, note: &str) -> El {
    let shown = session.shown;
    let mut lines = col().key("note").px(layout::margin()).gap(4.0);
    for (index, line) in note.lines().enumerate() {
        if line.trim().is_empty() {
            lines = lines.child(el().key(format!("line-{index}")).h(12.0));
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
            .px(8.0)
            .pt(2.0)
            .pb(2.0)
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
    let height = layout::size().1 * 0.45;
    let buttons = [
        entries::show_button(id, shown, if shown { "Esconder" } else { "Mostrar tudo" }),
        button(Tone::QuietOnSecret, "opened-copy", Some(&icons::COPY), "Copiar")
            .on_press(move |s: &mut State, tx: &mut Tx| s.copy(id, tx)),
    ];
    opened(
        &entry.name,
        theme::pin_note(),
        [&format::detail(entry), ""],
        None,
        if layout::compact() { lines } else { lines.max_h(height).scroll(ScrollSpec::default()) },
        actions(buttons.into_iter().chain(entries::edit_buttons(id))),
    )
}

fn cover(line: &str) -> String {
    line.chars().map(|c| if c.is_whitespace() { ' ' } else { 'n' }).collect()
}

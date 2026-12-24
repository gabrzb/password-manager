use rune::{Color, El, Icon, col, el, icon, row, text};

use super::{Tone, button, logo};
use crate::core::model::Kind;
use crate::ui::state::{Page, Screen, Session, State};
use crate::ui::theme::{self, BODY, TITLE};
use crate::ui::{format, icons};

pub fn sidebar(state: &State, session: &Session, current: Page) -> El {
    let item = |page, glyph, color, label: &str, total: Option<usize>| {
        entry(page, page == current, glyph, color, label, total)
    };
    let muted = theme::text_on_identity_muted();
    let kinds = |kind| Some(session.total(kind));
    let (warnings, deleted) = (session.problems.len(), session.trash().len());
    col()
        .key("sidebar")
        .role("navigation")
        .label("Cofre")
        .w(240.0)
        .h_full()
        .padding(16.0)
        .gap(4.0)
        .fill(theme::surface_navigation())
        .child(
            row()
                .h(56.0)
                .px(12.0)
                .pb(8.0)
                .gap(10.0)
                .center_y()
                .child(logo())
                .child(text("Keepo").font(TITLE).color(theme::text_on_identity())),
        )
        .child(item(Page::Home, &icons::HOUSE, muted, "Geral", None))
        .child(line("line-1"))
        .child(item(Page::All, &icons::ROWS, muted, "Todos os registros", kinds(None)))
        .child(item(Page::Kind(Kind::Password), &icons::KEY, theme::mark_password(), "Senhas", kinds(Some(Kind::Password))))
        .child(item(Page::Kind(Kind::Note), &icons::NOTE, theme::mark_note(), "Notas segredo", kinds(Some(Kind::Note))))
        .child(item(Page::Kind(Kind::Wifi), &icons::WIFI_HIGH, theme::mark_wifi(), "Wifi", kinds(Some(Kind::Wifi))))
        .child(line("line-2"))
        .child(item(Page::Generator, &icons::DICE_FIVE, muted, "Gerador", None))
        .child(item(Page::Backup, &icons::ARCHIVE, muted, "Backup", None))
        .child(item(Page::Security, &icons::SHIELD, muted, "Segurança", (warnings > 0).then_some(warnings)))
        .child(item(Page::Trash, &icons::TRASH, muted, "Lixeira", (deleted > 0).then_some(deleted)))
        .child(item(Page::Preferences, &icons::SLIDERS_HORIZONTAL, muted, "Preferências", None))
        .child(el().key("space").grow(1.0))
        .child(
            col()
                .key("open-vault")
                .padding(12.0)
                .gap(12.0)
                .radius(theme::RADIUS_SURFACE)
                .fill(theme::surface_raised_identity())
                .child(
                    col()
                        .gap(4.0)
                        .child(
                            text(format::vault_name(&state.path))
                                .font(TITLE)
                                .color(theme::text_on_identity())
                                .truncate(),
                        )
                        .child(
                            text(format::short_path(&state.path))
                                .font(BODY)
                                .color(theme::text_on_identity_muted())
                                .truncate_head(),
                        ),
                )
                .child(
                    button(Tone::QuietOnIdentity, "lock", None, "Sair")
                        .help("Bloquear o cofre (Ctrl+L)")
                        .on_press(|s: &mut State, tx: &mut rune::Tx| s.go(Screen::Login, tx)),
                ),
        )
}

fn line(key: &str) -> El {
    el().key(key).h(1.0).ml(12.0).mr(12.0).mt(8.0).mb(8.0).fill(theme::border_on_identity()).a11y_hidden()
}

fn entry(page: Page, current: bool, glyph: &'static Icon, color: Color, label: &str, total: Option<usize>) -> El {
    let ink = if current { theme::text_on_identity() } else { theme::text_on_identity_muted() };
    let color = if current && color == theme::text_on_identity_muted() { ink } else { color };
    let mut item = row()
        .key(format!("page-{label}"))
        .role("link")
        .label(match total {
            Some(total) => format!("{label}, {total}"),
            None => label.into(),
        })
        .focusable(true)
        .h(36.0)
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(theme::RADIUS_CONTROL)
        .focus_ring(2.0, 0.0, theme::focus())
        .on_press(move |s: &mut State, tx: &mut rune::Tx| s.go(Screen::Page(page), tx))
        .child(icon(glyph, 18.0).color(color))
        .child(text(label).font(BODY).color(ink).grow(1.0).a11y_hidden());
    item = if current { item.current(rune::Current::Page).fill(theme::surface_raised_identity()) } else { item.hover_fill(theme::surface_hover()) };
    if let Some(total) = total {
        item = item.child(text(total.to_string()).font(BODY).color(theme::text_on_identity_muted()).a11y_hidden());
    }
    item
}

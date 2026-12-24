use rune::{Color, El, Icon, ScrollSpec, Spring, col, el, icon, row, text};

use super::{Tone, button, logo};
use crate::core::model::Kind;
use crate::ui::state::{Page, Screen, Session, State};
use crate::ui::theme::{self, BODY, TITLE};
use crate::ui::{format, icons, layout};

const BOLT: Spring = Spring::new(0.28, 0.12);

fn item_height() -> f32 {
    if layout::compact() { 44.0 } else { 36.0 }
}

pub fn title(page: Page) -> &'static str {
    match page {
        Page::Home => "Geral",
        Page::All => "Todos os registros",
        Page::Kind(Kind::Password) => "Senhas",
        Page::Kind(Kind::Note) => "Notas segredo",
        Page::Kind(Kind::Wifi) => "Wifi",
        Page::Generator => "Gerador",
        Page::Backup => "Backup",
        Page::Security => "Segurança",
        Page::Trash => "Lixeira",
        Page::Preferences => "Preferências",
    }
}

/// Top of the bolt behind the current page. It has one place for all, so it can slide.
fn bolt_top(page: Page) -> f32 {
    let (index, lines) = match page {
        Page::Home => (0, 0),
        Page::All => (1, 1),
        Page::Kind(Kind::Password) => (2, 1),
        Page::Kind(Kind::Note) => (3, 1),
        Page::Kind(Kind::Wifi) => (4, 1),
        Page::Generator => (5, 2),
        Page::Backup => (6, 2),
        Page::Security => (7, 2),
        Page::Trash => (8, 2),
        Page::Preferences => (9, 2),
    };
    76.0 + index as f32 * (item_height() + 4.0) + lines as f32 * 21.0
}

pub fn sidebar(state: &State, session: &Session, current: Page) -> El {
    let width = if layout::compact() { 288.0 } else { 240.0 };
    let item =
        |page, glyph, color, total: Option<usize>| entry(page, page == current, glyph, color, title(page), total);
    let muted = theme::text_on_identity_muted();
    let kinds = |kind| Some(session.total(kind));
    let (warnings, deleted) = (session.problems.len(), session.trash().len());
    let all = col()
        .key("sidebar")
        .role("navigation")
        .label("Cofre")
        .w(width)
        .h_full()
        .padding(16.0)
        .gap(4.0)
        .fill(theme::surface_navigation())
        .child(
            el().key("bolt")
                .absolute(16.0, bolt_top(current))
                .size(width - 32.0, item_height())
                .radius(theme::RADIUS_CONTROL)
                .fill(theme::surface_raised_identity())
                .motion(BOLT)
                .a11y_hidden(),
        )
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
        .child(item(Page::Home, &icons::HOUSE, muted, None))
        .child(line("line-1"))
        .child(item(Page::All, &icons::ROWS, muted, kinds(None)))
        .child(item(Page::Kind(Kind::Password), &icons::KEY, theme::mark_password(), kinds(Some(Kind::Password))))
        .child(item(Page::Kind(Kind::Note), &icons::NOTE, theme::mark_note(), kinds(Some(Kind::Note))))
        .child(item(Page::Kind(Kind::Wifi), &icons::WIFI_HIGH, theme::mark_wifi(), kinds(Some(Kind::Wifi))))
        .child(line("line-2"))
        .child(item(Page::Generator, &icons::DICE_FIVE, muted, None))
        .child(item(Page::Backup, &icons::ARCHIVE, muted, None))
        .child(item(Page::Security, &icons::SHIELD, muted, (warnings > 0).then_some(warnings)))
        .child(item(Page::Trash, &icons::TRASH, muted, (deleted > 0).then_some(deleted)))
        .child(item(Page::Preferences, &icons::SLIDERS_HORIZONTAL, muted, None))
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
                            text(state.place(&state.path))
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
        );
    if layout::compact() { all.scroll(ScrollSpec::default()) } else { all }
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
        .h(item_height())
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(theme::RADIUS_CONTROL)
        .focus_ring(2.0, 0.0, theme::focus())
        .on_press(move |s: &mut State, tx: &mut rune::Tx| s.go(Screen::Page(page), tx))
        .child(icon(glyph, 18.0).color(color))
        .child(text(label).font(BODY).color(ink).grow(1.0).a11y_hidden());
    item = if current { item.current(rune::Current::Page) } else { item.hover_fill(theme::surface_hover()) };
    if let Some(total) = total {
        item = item.child(text(total.to_string()).font(BODY).color(theme::text_on_identity_muted()).a11y_hidden());
    }
    item
}

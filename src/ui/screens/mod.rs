pub mod backup;
pub mod create;
pub mod dialogs;
pub mod editor;
pub mod entries;
pub mod generator;
pub mod home;
pub mod login;
pub mod note;
pub mod preferences;
pub mod security;
pub mod trash;
pub mod vaults;

use rune::{Color, El, Icon, col, el, icon, row, text};

use super::components::{Side, name_side, section, split};
use super::layout;
use super::theme::{self, BODY, DISPLAY, HEADLINE, TITLE};

const EMPTY_HEIGHT: f32 = 220.0;

fn bar(name: El, actions: impl IntoIterator<Item = El>) -> El {
    if layout::compact() {
        let mut below = row().key("actions").px(16.0).gap(8.0).center_y().flex_wrap();
        let mut any = false;
        for action in actions {
            below = below.child(action.px(10.0).grow(1.0));
            any = true;
        }
        let below = if any { below.pt(8.0).pb(8.0) } else { below };
        return section(name_side().h(56.0).px(16.0).justify_center().child(name), below).key("bar").role("toolbar");
    }
    let mut right = row().key("actions").h(72.0).px(24.0).gap(12.0).center_y().justify_end();
    for action in actions {
        right = right.child(action);
    }
    split(name_side().h(72.0).px(24.0).justify_center().child(name), right).key("bar").role("toolbar")
}

/// A bar with the name of the page, which the top bar of a phone already shows.
fn title_bar(name: El, actions: Vec<El>) -> El {
    if !layout::compact() {
        return bar(name, actions);
    }
    let mut row = row().key("bar").role("toolbar").w_full().px(16.0).gap(8.0);
    if !actions.is_empty() {
        row = row.pt(8.0).pb(8.0);
    }
    for action in actions {
        row = row.child(action.grow(1.0));
    }
    row
}

fn opened(name: &str, color: Color, lines: [&str; 2], mut beside: Option<El>, secret: El, actions: El) -> El {
    let mut data = col().key("data").pl(28.0).gap(4.0);
    for (i, (line, style)) in lines.into_iter().zip([TITLE, BODY]).enumerate() {
        if !line.is_empty() {
            let ink = if i == 0 { theme::text_on_identity() } else { theme::text_on_identity_muted() };
            let line = text(line).font(style).color(ink).wrap().max_lines(2).shrink();
            data = data.child(match beside.take() {
                Some(beside) => row().gap(8.0).center_y().child(line).child(beside),
                None => line,
            });
        }
    }
    let display = if name.chars().count() > 12 { HEADLINE } else { DISPLAY };
    let pin = row()
        .key("opened-name")
        .min_h(96.0)
        .pl(28.0)
        .pr(40.0)
        .center_y()
        .corners([48.0, 0.0, 0.0, 48.0])
        .fill(color)
        .child(text(name).font(display).color(theme::text_on_pin()).wrap().max_lines(2).grow(1.0));
    let left = name_side().pt(16.0).pb(24.0).pl(layout::margin()).gap(16.0).child(pin).child(data);
    let right = col().key("opened-secret").pt(16.0).pb(24.0).gap(16.0).child(secret).child(actions);
    section(left, right).key("opened").min_h(200.0)
}

fn actions(all: impl IntoIterator<Item = El>) -> El {
    let mut row = row().key("opened-actions").px(layout::margin()).gap(12.0).center_y().flex_wrap();
    for one in all {
        row = row.child(one);
    }
    row
}

/// Behind a list, whose names and secrets are always side by side.
fn backdrop(content: El) -> El {
    el().key("list-area")
        .grow(1.0)
        .min_h(0.0)
        .child(el().key("dark").absolute(0.0, 0.0).w(layout::name_width()).h_full().fill(theme::surface_identity()))
        .child(content)
}

fn plain_area(content: El) -> El {
    if layout::compact() { el().key("list-area").grow(1.0).min_h(0.0).child(content) } else { backdrop(content) }
}

fn empty(glyph: &'static Icon, color: Color, title: &str, hint: &str, buttons: impl IntoIterator<Item = El>) -> El {
    let ink = theme::text_on_pin();
    let pin = row()
        .h(96.0)
        .pl(28.0)
        .pr(16.0)
        .gap(16.0)
        .center_y()
        .corners([48.0, 0.0, 0.0, 48.0])
        .fill(color)
        .child(icon(glyph, 28.0).color(ink))
        .child(text(title).font(HEADLINE).color(ink));
    let hint = text(hint).font(BODY).color(theme::text_on_identity_muted()).wrap().ml(28.0).mr(24.0);
    if layout::compact() {
        let left = name_side().pl(16.0).pt(24.0).pb(24.0).gap(20.0).child(pin).child(hint);
        let mut right = col().pt(24.0).pb(24.0).gap(24.0);
        right = right.child(el().w(240.0).h(96.0).corners([0.0, 48.0, 48.0, 0.0]).fill(theme::pin_track()));
        return section(left, right.child(actions(buttons))).key("empty");
    }
    let slot = el().w(320.0).h(96.0).corners([0.0, 48.0, 48.0, 0.0]).fill(theme::pin_track());
    let left = col().h(EMPTY_HEIGHT).pl(24.0).gap(20.0).child(pin).child(hint);
    let right = col().h(EMPTY_HEIGHT).gap(20.0).child(slot).child(actions(buttons));
    split(name_side().h_full().justify_center().child(left), col().h_full().justify_center().child(right))
        .key("empty")
        .h_full()
}

/// The search of a page, over its list on a phone.
fn phone_search(search: El) -> El {
    el().px(16.0).pt(8.0).pb(8.0).fill(theme::surface_identity()).child(search.w_full().h(44.0))
}

/// An underlined setting. `wide` controls go under their label on a phone.
fn setting_line(side: Side, label: &str, wide: bool, control: El) -> El {
    let (ink, border) = match side {
        Side::Identity => (theme::text_on_identity(), theme::border_on_identity()),
        Side::Secret => (theme::text_on_secret(), theme::border_on_secret()),
    };
    let compact = layout::compact();
    let name = text(label).font(BODY).color(ink).a11y_hidden();
    let line = if wide && compact {
        col().pt(16.0).pb(14.0).gap(8.0).child(name).child(control.w_full())
    } else {
        row()
            .min_h(if compact { 64.0 } else { 72.0 })
            .pt(8.0)
            .pb(8.0)
            .gap(8.0)
            .center_y()
            .justify_between()
            .flex_wrap()
            .child(name)
            .child(control)
    };
    line.key(format!("setting-{label}")).w_full().border_sides([0.0, 0.0, 1.0, 0.0], border)
}

fn setting(label: &str, control: El) -> El {
    if layout::compact() {
        return row()
            .key(format!("setting-{label}"))
            .w_full()
            .min_h(56.0)
            .px(16.0)
            .pt(8.0)
            .pb(8.0)
            .gap(8.0)
            .center_y()
            .justify_between()
            .flex_wrap()
            .fill(theme::surface_secret())
            .child(text(label).font(BODY).color(theme::text_on_secret()).a11y_hidden())
            .child(control);
    }
    let pin = row()
        .h(44.0)
        .px(20.0)
        .center_y()
        .corners([22.0, 0.0, 0.0, 22.0])
        .fill(theme::pin_setting())
        .child(text(label).font(BODY).color(theme::text_on_pin()).a11y_hidden());
    split(
        name_side().pl(24.0).pt(4.0).pb(4.0).child(pin),
        row().px(24.0).gap(12.0).center_y().child(control),
    )
    .key(format!("setting-{label}"))
}

fn gap() -> El {
    if layout::compact() {
        return el().w_full().h(24.0).fill(theme::surface_secret());
    }
    split(name_side().h(24.0), el())
}

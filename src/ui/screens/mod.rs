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

use super::components::{name_side, split};
use super::theme::{self, BODY, DISPLAY, HEADLINE, TITLE};

const EMPTY_HEIGHT: f32 = 220.0;

/// The strip on top of every page: search on the name side, actions on the secret side.
fn bar(name: El, actions: impl IntoIterator<Item = El>) -> El {
    let mut right = row().key("actions").h(72.0).px(24.0).gap(12.0).center_y().justify_end();
    for action in actions {
        right = right.child(action);
    }
    split(name_side().h(72.0).px(24.0).justify_center().child(name), right).key("bar").role("toolbar")
}

/// The enlarged item above a list.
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
        .pr(16.0)
        .center_y()
        .corners([48.0, 0.0, 0.0, 48.0])
        .fill(color)
        .child(text(name).font(display).color(theme::text_on_secret()).wrap().max_lines(2).grow(1.0));
    let left = name_side().pt(16.0).pb(24.0).pl(24.0).gap(16.0).child(pin).child(data);
    let right = col().key("opened-secret").pt(16.0).pb(24.0).gap(16.0).child(secret).child(actions);
    split(left, right).key("opened").min_h(200.0)
}

fn actions(all: impl IntoIterator<Item = El>) -> El {
    let mut row = row().key("opened-actions").px(24.0).gap(12.0).center_y().flex_wrap();
    for one in all {
        row = row.child(one);
    }
    row
}

/// Both halves filling whatever the rows above leave empty, behind `content`.
fn backdrop(content: El) -> El {
    el().key("list-area")
        .grow(1.0)
        .min_h(0.0)
        .child(el().key("dark").absolute(0.0, 0.0).w(theme::NAME_WIDTH).h_full().fill(theme::surface_identity()))
        .child(content)
}

/// A pin with nothing to hold yet: what is missing on its name side, an empty slot on the other.
fn empty(glyph: &'static Icon, color: Color, title: &str, hint: &str, buttons: impl IntoIterator<Item = El>) -> El {
    let ink = theme::text_on_secret();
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
    let slot = el().w(320.0).h(96.0).corners([0.0, 48.0, 48.0, 0.0]).fill(theme::pin_track());
    let left = col().h(EMPTY_HEIGHT).pl(24.0).gap(20.0).child(pin).child(hint);
    let right = col().h(EMPTY_HEIGHT).gap(20.0).child(slot).child(actions(buttons));
    split(name_side().h_full().justify_center().child(left), col().h_full().justify_center().child(right))
        .key("empty")
        .h_full()
}

/// What will show up in a dark area that is still blank.
fn blank(title: &str, hint: &str) -> El {
    col()
        .gap(8.0)
        .child(text(title).font(TITLE).color(theme::text_on_identity()))
        .child(text(hint).font(BODY).color(theme::text_on_identity_muted()).wrap())
}

/// One setting: its name on the dark half, its control on the light half.
fn setting(label: &str, control: El) -> El {
    let pin = row()
        .h(44.0)
        .px(20.0)
        .center_y()
        .corners([22.0, 0.0, 0.0, 22.0])
        .fill(theme::pin_setting())
        .child(text(label).font(BODY).color(theme::text_on_secret()).a11y_hidden());
    split(
        name_side().pl(24.0).pt(4.0).pb(4.0).child(pin),
        row().px(24.0).gap(12.0).center_y().child(control),
    )
    .key(format!("setting-{label}"))
}

fn gap() -> El {
    split(name_side().h(24.0), el())
}

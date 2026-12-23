mod access;
mod backups;
pub mod components;
#[cfg(any(test, feature = "inspect"))]
mod demo;
mod dialog;
mod editor;
mod format;
mod icons;
mod jobs;
mod keyfile;
mod screens;
mod state;
#[cfg(test)]
mod tests;
mod theme;

use rune::{
    App, AppSpec, Curve, Cx, Easing, El, KeyEvent, PowerEvent, QuitReason, QuitResponse, Transition, Tx, col, el, row,
    text,
};

use components::{icon_button, sidebar};
use screens::{backup, create, dialogs, editor as editor_screen, entries, generator, home, login, preferences, security, trash, vaults};
use state::{Page, Screen, State};
use theme::{BODY, Palette};

use crate::core::settings::Theme;

/// The system kills apps that hold a shutdown for much longer.
const SHUTDOWN_WAIT: std::time::Duration = std::time::Duration::from_secs(4);
const MIN_SIZE: (f32, f32) = (1100.0, 660.0);

static FONTS: &[&[u8]] = &[include_bytes!("../../assets/fonts/AtkinsonHyperlegibleNext-Regular.ttf")];

pub fn run() {
    rune::set_app_id("app.lacre.Lacre");
    App::new(spec())
        .on_key_capture(|state, _, _| {
            state.touch();
            false
        })
        .on_visibility(|state, visible, tx| {
            if !visible {
                state.minimized(tx);
            }
        })
        .on_power(|state, event, tx| {
            if matches!(event, PowerEvent::WillSleep | PowerEvent::ScreenLocked) {
                if state.session.is_some() {
                    state.lock(tx);
                } else if state.opening.is_some() {
                    state.show(Screen::Login);
                }
            }
        })
        .on_quit_request_with_reason(|state, reason, tx| {
            if state.request_quit(tx) {
                return QuitResponse::Quit;
            }
            if reason == QuitReason::SessionEnd {
                state.wait_for_jobs(SHUTDOWN_WAIT, tx);
                return QuitResponse::Quit;
            }
            QuitResponse::Defer
        })
        .run();
}

fn spec() -> AppSpec<State> {
    AppSpec {
        min_size: Some(MIN_SIZE),
        fonts: FONTS,
        families: ("Atkinson Hyperlegible Next", "ui-monospace"),
        setup: Some(|state, waker| {
            state.jobs.waker = Some(waker);
            state.read_start();
        }),
        poll: Some(|state, _, tx| {
            let finished = state.finish_jobs(tx);
            let followed = state.follow_backup(tx);
            let stretching = state.session.as_mut().is_some_and(|session| session.stretch(tx));
            state.tick(tx) || finished || followed || stretching
        }),
        on_key: Some(shortcut),
        #[cfg(feature = "inspect")]
        scenes: demo::SCENES,
        ..AppSpec::new("Lacre", (1280.0, 760.0), State::load, view)
    }
}

fn shortcut(state: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let Screen::Page(page) = state.screen else { return false };
    if state.dialog.is_some() {
        return false;
    }
    if key.is_command('l') {
        state.go(Screen::Login, tx);
    } else if key.is_command('f') {
        tx.focus("search", true);
    } else if key.is_command('s') && state.editor.active {
        state.save_editor(tx);
    } else if key.is_command('n') && !state.editor.active {
        let kind = if let Page::Kind(kind) = page { kind } else { crate::core::model::Kind::Password };
        state.new_entry(kind, None, tx);
    } else {
        return false;
    }
    true
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    theme::paint_with(match (state.settings.theme, cx.system_dark()) {
        (Theme::Contrast, _) => Palette::Contrast,
        (Theme::Dark, _) | (Theme::System, true) => Palette::Dark,
        (Theme::Light, _) | (Theme::System, false) => Palette::Light,
    });
    // Larger text never shrinks the page below the size its layout needs.
    let (width, height) = cx.window_size();
    let room = state.zoom.get() * (width / MIN_SIZE.0).min(height / MIN_SIZE.1);
    state.zoom.set((state.settings.text_size as f32 / 14.0).min(room.max(1.0)));
    cx.zoom(state.zoom.get());
    let reduce = state.settings.reduce_motion || cx.system_reduced_motion();
    cx.reduced_motion(reduce);
    state.still.set(reduce);
    let mut root = el()
        .key("root")
        .w_full()
        .h_full()
        .fill(theme::surface_secret())
        .on_pointer_move_local(|s: &mut State, _, tx| {
            s.touch();
            tx.live_only();
        })
        .child(match (state.screen, &state.session) {
            (Screen::Create, _) => dissolve("create-screen", create::view(state)),
            (Screen::Login, _) => dissolve("login-screen", login::view(state, cx)),
            (Screen::Page(page), Some(session)) => {
                let content = if state.editor.active {
                    editor_screen::view(state, session)
                } else if page == Page::Home && !state.search.text.is_empty() {
                    entries::view(state, session, None, cx)
                } else {
                    match page {
                        Page::Home => home::view(state, session, cx),
                        Page::All => entries::view(state, session, None, cx),
                        Page::Kind(kind) => entries::view(state, session, Some(kind), cx),
                        Page::Generator => generator::view(session, cx),
                        Page::Backup => backup::view(state, session),
                        Page::Security => security::view(state, session, cx),
                        Page::Trash => trash::view(session),
                        Page::Preferences => preferences::view(state),
                    }
                };
                let shown = dissolve(&format!("{page:?}-{}", state.editor.active), content);
                let page = row()
                    .w_full()
                    .h_full()
                    .child(sidebar(state, session, page))
                    .child(col().key("page").role("main").grow(1.0).min_w(0.0).h_full().child(shown));
                dissolve("vault-screen", page)
            }
            _ => dissolve("vaults-screen", vaults::view(state)),
        });
    if let (Some(dialog), Some(session)) = (&state.dialog, &state.session) {
        root = root.child(dialogs::view(state, session, dialog));
    } else if let Some(notice) = &state.notice {
        root = root.child(notice_bar(notice));
    }
    root
}

/// The new screen stands whole underneath while the old one, drawn above it, fades away.
fn dissolve(key: &str, content: El) -> El {
    // An instant entrance would let every part inside fade in by itself.
    let enter = Curve::tween(0.001, Easing::LINEAR);
    col()
        .key(key)
        .w_full()
        .h_full()
        .transition(Transition::opacity())
        .transition_motion(enter, Curve::tween(0.22, Easing::EASE_IN_OUT))
        .child(content)
}

fn notice_bar(notice: &state::Notice) -> El {
    let (fill, ink) = if notice.error {
        (theme::pin_misaligned(), theme::text_on_pin())
    } else {
        (theme::action_on_identity(), theme::text_on_action_identity())
    };
    row().key("notice-layer").pin_frac(Some(0.0), None, Some(0.0), Some(0.0)).pb(24.0).justify_center().child(
        row()
            .key("notice")
            .max_w(720.0)
            .pl(20.0)
            .pr(8.0)
            .pt(8.0)
            .pb(8.0)
            .gap(12.0)
            .center_y()
            .radius(theme::RADIUS_SURFACE)
            .fill(fill)
            .border(1.0, theme::border_on_identity())
            .child(
                text(notice.text.clone())
                    .key("notice-text")
                    .font(BODY)
                    .color(ink)
                    .wrap()
                    .shrink()
                    .live_region(if notice.error { rune::LiveRegion::Assertive } else { rune::LiveRegion::Polite }),
            )
            .child(icon_button("notice-close", &icons::X, "Fechar aviso", ink).on_press(|s: &mut State| s.notice = None)),
    )
}

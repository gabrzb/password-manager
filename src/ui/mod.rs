mod access;
mod backups;
pub mod components;
#[cfg(any(test, feature = "inspect"))]
mod demo;
mod dialog;
mod editor;
mod files;
mod format;
mod icons;
mod info;
mod jobs;
mod keyfile;
mod layout;
mod screens;
mod state;
#[cfg(test)]
mod tests;
mod theme;
mod unlocking;

use rune::{
    App, AppSpec, ColorScheme, Curve, Cx, Easing, El, Key, KeyEvent, PowerEvent, QuitReason, QuitResponse, Transition,
    Tx, col, el, row, text,
};

use components::{Safe, icon_button, sidebar, title};
use dialog::Dialog;
use screens::{
    backup, create, dialogs, editor as editor_screen, entries, generator, home, login, preferences, security, trash,
    vaults,
};
use state::{Page, Screen, State};
use theme::{BODY, Palette, TITLE};

use crate::core::settings::Theme;

const SHUTDOWN_WAIT: std::time::Duration = std::time::Duration::from_secs(4);

const DISSOLVE: f32 = 0.22;
/// Shorter: the sidebar changes pages often.
const PAGE_DISSOLVE: f32 = 0.12;

static FONTS: &[&[u8]] = &[include_bytes!("../../assets/fonts/AtkinsonHyperlegibleNext-Regular.ttf")];

pub fn run() {
    rune::set_app_id("app.keepo.Keepo");
    if let Err(e) = rune::set_app_icon(include_bytes!("../../assets/logo/icon.png")) {
        eprintln!("Não foi possível definir o ícone da janela: {e}");
    }
    App::new(spec())
        // Keeps secrets out of the recent apps and of screenshots.
        .exclude_from_capture(cfg!(target_os = "android"))
        .on_key_capture(|state, key, tx| {
            state.touch();
            // Android sends its Back gesture as Escape, which a focused field would keep to itself.
            let back = layout::compact() && key.key == Key::Escape && state.dialog.is_none() && !state.menu;
            state.skip_unlocking(tx) || back && state.back(tx)
        })
        .on_visibility(|state, visible, tx| {
            if !visible {
                state.minimized(tx);
            }
        })
        .on_power(|state, event, tx| {
            if matches!(event, PowerEvent::WillSleep | PowerEvent::ScreenLocked) {
                state.computer_locked(tx);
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
        min_size: Some(layout::DESKTOP),
        fonts: FONTS,
        families: ("Atkinson Hyperlegible Next", "ui-monospace"),
        setup: Some(|state, waker| {
            state.jobs.waker = Some(waker);
            state.read_start();
        }),
        poll: Some(|state, clock, tx| {
            if state.app_folder.is_some() {
                // Android draws the clock and the battery over the app, in the colour this asks for.
                tx.set_color_scheme(match state.settings.theme {
                    Theme::Contrast | Theme::Dark => ColorScheme::Dark,
                    Theme::Light => ColorScheme::Light,
                    Theme::System => ColorScheme::System,
                });
            }
            let finished = state.finish_jobs(tx);
            let followed = state.follow_backup(tx);
            let stretching = state.session.as_mut().is_some_and(|session| session.stretch(tx));
            let turning = state.turn_lock(clock, tx);
            state.tick(tx) || turning || finished || followed || stretching
        }),
        on_key: Some(shortcut),
        #[cfg(feature = "inspect")]
        scenes: demo::SCENES,
        ..AppSpec::new("Keepo", (1280.0, 760.0), State::load, view)
    }
}

fn shortcut(state: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let Screen::Page(page) = state.screen else {
        return false;
    };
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
    let (width, height) = cx.window_size();
    let (width, height) = (width * state.zoom.get(), height * state.zoom.get());
    let zoom = layout::zoom((width, height), state.settings.text_size as f32 / 14.0);
    state.zoom.set(zoom);
    cx.zoom(zoom);
    let [top, right, bottom, left] = cx.safe_area();
    let bottom = bottom.max(cx.keyboard_inset());
    let [top, right, bottom, left] = [top, right, bottom, left].map(|inset| inset / zoom);
    layout::measure(width / zoom - left - right, height / zoom - top - bottom);
    let reduce = state.settings.reduce_motion || cx.system_reduced_motion();
    cx.reduced_motion(reduce);
    state.still.set(reduce);
    let mut root = el().key("root").w_full().h_full().fill(theme::surface_navigation()).on_pointer_move_local(
        |s: &mut State, _, tx| {
            s.touch();
            tx.live_only();
        },
    );
    let (width, height) = layout::size();
    // Behind the door of a new vault, its page is small and far away.
    let door = state.session.as_ref().and(state.unlocking.door()).filter(|_| state.unlocking.covers_page());
    let back = el().frame_motion(Curve::Instant).scale_motion(Curve::Instant).origin(0.0, 0.0);
    let back = match &door {
        Some((door, _)) => {
            let (x, y, scale) = Safe::new().page_seen(door);
            back.absolute(x, y).scale(scale)
        }
        None => back.absolute(0.0, 0.0),
    };
    let mut stage =
        el().key("stage").absolute(left, top).size(width, height).clip_soft(0.0).fill(theme::surface_secret()).child(
            back.key("back").w_full().h_full().children(match (state.screen, &state.session) {
                (Screen::Create, _) => {
                    let leave = if state.opening.is_some() { 0.001 } else { DISSOLVE };
                    Some(dissolve_in(leave, "create-screen", create::view(state)))
                },
                (Screen::Login, _) => None,
                (Screen::Page(page), Some(session)) => {
                    let content = if state.editor.active {
                        editor_screen::view(state, session)
                    } else if page == Page::Home && !state.search.text.is_empty() {
                        entries::view(state, session, None)
                    } else {
                        match page {
                            Page::Home => home::view(state, session),
                            Page::All => entries::view(state, session, None),
                            Page::Kind(kind) => entries::view(state, session, Some(kind)),
                            Page::Generator => generator::view(session),
                            Page::Backup => backup::view(state, session),
                            Page::Security => security::view(state, session),
                            Page::Trash => trash::view(state, session),
                            Page::Preferences => preferences::view(state, session),
                        }
                    };
                    let shown = dissolve_in(PAGE_DISSOLVE, &format!("{page:?}-{}", state.editor.active), content);
                    let shown =
                        col().key("page").role("main").grow(1.0).min_w(0.0).min_h(0.0).clip_soft(0.0).child(shown);
                    let all = if layout::compact() {
                        col().child(top_bar(state, page)).child(shown.w_full())
                    } else {
                        row().child(sidebar(state, session, page)).child(shown.h_full())
                    };
                    Some(dissolve("vault-screen", all.w_full().h_full()))
                }
                _ => Some(dissolve_in(0.001, "vaults-screen", vaults::view(state))),
            }),
        );
    // Its own layer: a screen on its way out paints over what comes after it in the same layer.
    let front = (state.screen == Screen::Login).then(|| {
        let leave = if state.opening.is_some() { 0.001 } else { DISSOLVE };
        dissolve_in(leave, "login-screen", login::view(state))
    });
    stage = stage.child(el().key("front").absolute(0.0, 0.0).w_full().h_full().children(front));
    if state.session.is_some() && state.unlocking.covers_page() && !layout::short() {
        stage = stage.child(
            el().key("film")
                .absolute(0.0, 0.0)
                .size(width, height)
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.skip_unlocking(tx);
                })
                .child(match &door {
                    Some((door, typed)) => create::film(state, door, *typed),
                    None => login::view(state).inert().a11y_hidden(),
                }),
        );
    }
    if let (true, Some(session), Screen::Page(page)) = (state.menu, &state.session, state.screen) {
        stage = stage.child(menu(state, session, page));
    }
    if let (Some(dialog), Some(session)) = (&state.dialog, &state.session) {
        stage = stage.child(dialogs::view(state, session, dialog));
    } else if let Some(notice) = &state.notice {
        // On a phone the notice stays clear of the buttons at the bottom, which are two rows on an open entry.
        let below = match (layout::compact() && state.session.is_some(), !state.editor.active && state.opened_alone()) {
            (false, _) => 24.0,
            (true, false) => layout::BOTTOM_BAR + 12.0,
            (true, true) => layout::BOTTOM_BAR + 64.0,
        };
        stage = stage.child(notice_bar(notice, below));
    }
    root = root.child(stage);
    root
}

fn top_bar(state: &State, page: Page) -> El {
    let ink = theme::text_on_identity();
    let entry = state.session.as_ref().and_then(|session| session.open.filter(|_| state.opened_alone()));
    let inside = state.editor.active || entry.is_some();
    let lead = if inside {
        icon_button("leave", &icons::ARROW_LEFT, "Voltar", ink).on_press(|s: &mut State, tx: &mut Tx| {
            s.back(tx);
        })
    } else {
        icon_button("menu", &icons::LIST, "Abrir o menu", ink).on_press(|s: &mut State| s.menu = true)
    };
    let name = if state.editor.active { state.editor.title() } else { title(page) };
    row()
        .key("top-bar")
        .w_full()
        .h(layout::TOP_BAR)
        .px(4.0)
        .gap(4.0)
        .center_y()
        .fill(theme::surface_navigation())
        .child(lead)
        .child(text(name).font(TITLE).color(ink).truncate().grow(1.0).min_w(0.0))
        .children(info::about(state).map(|_| {
            icon_button("info", &icons::INFO, "Sobre esta página", ink).on_press(|s: &mut State| s.ask(Dialog::Info))
        }))
}

fn menu(state: &State, session: &state::Session, page: Page) -> El {
    let slide = Curve::tween(0.2, Easing::EASE_OUT);
    el().key("menu-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(theme::overlay())
        .transition(Transition::opacity())
        .transition_motion(slide, slide)
        .child(
            el().key("menu-side")
                .h_full()
                .w_fit()
                .modal_tx(true, |s: &mut State, _| s.menu = false)
                .transition(Transition::offset(-288.0, 0.0))
                .transition_motion(slide, slide)
                .child(sidebar(state, session, page)),
        )
}

fn dissolve(key: &str, content: El) -> El {
    dissolve_in(DISSOLVE, key, content)
}

fn dissolve_in(leave: f32, key: &str, content: El) -> El {
    let enter = Curve::tween(0.001, Easing::LINEAR);
    col()
        .key(key)
        .w_full()
        .h_full()
        .transition(Transition::opacity())
        .transition_motion(enter, Curve::tween(leave, Easing::EASE_IN_OUT))
        .child(content)
}

fn notice_bar(notice: &state::Notice, below: f32) -> El {
    let (fill, ink) = if notice.error {
        (theme::pin_misaligned(), theme::text_on_pin())
    } else {
        (theme::action_on_identity(), theme::text_on_action_identity())
    };
    row()
        .key("notice-layer")
        .pin_frac(Some(0.0), None, Some(0.0), Some(0.0))
        .px(layout::margin())
        .pb(below)
        .justify_center()
        .child(
            row()
                .key("notice")
                .max_w(720.0)
                .min_w(0.0)
                .shrink()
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
                .child(
                    icon_button("notice-close", &icons::X, "Fechar aviso", ink)
                        .on_press(|s: &mut State| s.notice = None),
                ),
        )
}

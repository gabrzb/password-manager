use rune::{Align, El, ScrollSpec, Tx, col, el, row, text, text_input};

use crate::ui::components::{LoginLock, Tone, UNDER_PLACE, button, disabled};
use crate::ui::state::{Screen, State};
use crate::ui::theme::{self, BODY, DISPLAY, HEADLINE, TITLE};
use crate::ui::{format, icons, layout};

/// Width of the character that hides each one typed, for a font size of 1.
const BULLET: f32 = 0.438;
const MONO: f32 = 0.6;
const TYPED: rune::tok::TextStyle = rune::tok::TextStyle::new(28.0, 400.0);

pub fn view(state: &State) -> El {
    let (width, height) = layout::size();
    let compact = layout::compact();
    let failed = state.login_failed && state.typed() == 0;
    let wait = state.seconds_to_retry();
    let wrong = if state.needs_key_file { "Senha ou arquivo-chave incorreto" } else { "Senha incorreta" };
    let message = if wait > 0 {
        Some(format!("{wrong}. Espere {} para tentar de novo.", format::count(wait as usize, "segundo", "segundos")))
    } else {
        failed.then(|| format!("{wrong}. Tente de novo."))
    };
    let foot = match (compact, state.needs_key_file) {
        (false, false) => 174.0,
        (false, true) => 226.0,
        (true, false) => 200.0,
        (true, true) => 260.0,
    };
    let lock = LoginLock::new(width, height, foot);
    let pose = state.unlocking.pose();
    let [up, down] = lock.parting(&pose);
    let mut scene = lock.view(&pose, failed).absolute(0.0, 0.0);
    if state.opening.is_some() {
        scene = scene.on_press(|s: &mut State, tx: &mut Tx| {
            s.skip_unlocking(tx);
        });
    }

    let name = (!compact || lock.ceiling > 0.0).then(|| {
        let name_room = if compact { width - 32.0 } else { lock.first - lock.step - 40.0 };
        col()
            .key("login-vault")
            .absolute(if compact { 16.0 } else { 40.0 }, if compact { 24.0 } else { 48.0 } + up)
            .w(name_room)
            .gap(4.0)
            .child(
                text(format::vault_name(&state.path))
                    .font(if compact { HEADLINE } else { DISPLAY })
                    .color(theme::text_on_secret())
                    .wrap()
                    .max_lines(if compact { 1 } else { 2 }),
            )
            .children((!compact || lock.ceiling >= UNDER_PLACE).then(|| {
                text(state.place(&state.path)).font(BODY).color(theme::text_on_secret_muted()).truncate_head()
            }))
    });

    el().w_full()
        .h_full()
        .child(scene)
        .children(name)
        .children(password(state, &lock, pose.turn))
        .child(open_button(state, &lock, width, down, wait > 0))
        .child(foot_view(state, &lock, message, height, down))
}

/// The field is the blade of the key itself, with each character under its pin.
fn password(state: &State, lock: &LoginLock, turn: f32) -> Vec<El> {
    let ink = theme::text_on_pin();
    let edit = &state.form.password;
    let revealed = edit.is_revealed();
    let size = if revealed { 20.0 } else { TYPED.size };
    let advance = size * if revealed { MONO } else { BULLET };
    let style = rune::tok::TextStyle { size, ..TYPED }.tracking(lock.step - advance);
    let style = if revealed { style.mono() } else { style };
    let left = lock.first - advance / 2.0;
    let (height, top) = (44.0, lock.axis() + 3.0);
    // It fades in place while the halves slide, so it can be typed into at any time.
    // Never fully clear: that would take the focus and the first letters away.
    let ink_left = (1.0 - turn * 2.2).max(0.01);
    let input = text_input(edit, style)
        .key("password")
        .label("Senha do cofre")
        .color(ink)
        .single_line()
        .align_y(Align::Center)
        .absolute(left, top)
        .size(lock.step * lock.slots as f32 + 4.0, height)
        .opacity(ink_left)
        .opacity_motion(rune::Curve::Instant)
        .on_submit(|s: &mut State, tx: &mut Tx| s.submit(tx))
        .on_edit(|s: &mut State| &mut s.form.password);
    let note = |key: &str, content: &str, x: f32| {
        row()
            .key(key)
            .absolute(x, top)
            .h(height)
            .center_y()
            .opacity(ink_left)
            .opacity_motion(rune::Curve::Instant)
            .inert()
            .child(text(content).font(BODY).color(ink).a11y_hidden())
    };
    let mut all = vec![input];
    if !layout::compact() {
        all.push(note("password-label", "Senha do cofre", 296.0));
    }
    if state.typed() == 0 && state.opening.is_none() {
        all.push(note("password-hint", "Digite a senha", left + 8.0));
    }
    all
}

fn open_button(state: &State, lock: &LoginLock, width: f32, down: f32, waiting: bool) -> El {
    let open = button(Tone::PrimaryOnIdentity, "open", None, if state.busy || state.session.is_some() { "Abrindo" } else { "Abrir" });
    let open = if layout::compact() {
        open.absolute(16.0, lock.channel + 20.0 + down).size(width - 32.0, 52.0)
    } else {
        open.absolute(width - 112.0, lock.axis() - 28.0 + down).size(96.0, 56.0)
    };
    if state.opening.is_some() {
        open.inert()
    } else if state.busy || waiting {
        disabled(open)
    } else {
        open.on_press(|s: &mut State, tx: &mut Tx| s.unlock(tx))
    }
}

fn foot_view(state: &State, lock: &LoginLock, message: Option<String>, height: f32, down: f32) -> El {
    let compact = layout::compact();
    let shown = state.form.password.is_revealed();
    let mut buttons = [
        button(
            Tone::QuietOnIdentity,
            "reveal",
            Some(if shown { &icons::EYE_SLASH } else { &icons::EYE }),
            if shown { "Esconder senha" } else { "Mostrar senha" },
        )
        .on_press(|s: &mut State| {
            let on = !s.form.password.is_revealed();
            s.form.reveal(on);
        }),
        button(Tone::QuietOnIdentity, "other", None, "Trocar de cofre")
            .on_press(|s: &mut State| s.show(Screen::Vaults)),
    ];
    if compact {
        buttons = buttons.map(|button| button.h(48.0).px(8.0).grow(1.0));
    }
    let key_file = state.needs_key_file.then(|| {
        let name = state.key_file().map_or("Nenhum escolhido".into(), |path| format::short_path(&path));
        row()
            .key("key-file-row")
            .gap(12.0)
            .center_y()
            .child(
                button(Tone::QuietOnIdentity, "key-file", Some(&icons::KEY), "Escolher arquivo-chave")
                    .on_press(|s: &mut State, tx: &mut Tx| s.choose_key_file(tx)),
            )
            .child(text(name).font(BODY).color(theme::text_on_identity_muted()).truncate_head().shrink())
    });
    let message = message.map(|message| {
        text(message)
            .key("message")
            .font(if compact { BODY } else { TITLE })
            .color(theme::pin_misaligned())
            .live_region(rune::LiveRegion::Polite)
            .wrap()
    });
    let (left, top) = if compact { (16.0, lock.channel + 84.0) } else { (lock.first - 18.0, lock.channel + 24.0) };
    col()
        .key("login-foot")
        .absolute(left, top + down)
        .size(layout::size().0 - left - 16.0, (height - top).max(0.0))
        .gap(if compact { 12.0 } else { 16.0 })
        .scroll(ScrollSpec::default())
        .children(message)
        .children(key_file)
        .child(row().gap(8.0).children(buttons))
}

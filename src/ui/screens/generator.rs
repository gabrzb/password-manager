use std::f32::consts::{PI, TAU};

use rune::{Cursor, Cx, Drag, El, Phase, ScrollSpec, Tx, col, row, text};

use super::blank;
use crate::core::generator::{MAX_LENGTH, MIN_LENGTH};
use crate::core::model::Kind;
use crate::ui::components::{Side, Tone, button, dial, icon_button, segmented, stepper, switch};
use crate::ui::state::{Session, State};
use crate::ui::theme::{self, BODY, DISPLAY, TITLE};
use crate::ui::{format, icons};

pub fn view(session: &Session, cx: &mut Cx<State>) -> El {
    let (window, height) = cx.window_size();
    let width = window - 240.0;
    let options = session.options;
    let toggle = |key: &'static str, label: &'static str, on: bool, flip: fn(&mut Session)| {
        row()
            .gap(10.0)
            .center_y()
            .child(switch(Side::Identity, key, label, on, move |s, _| {
                if let Some(session) = &mut s.session {
                    flip(session);
                }
                s.generate();
            }))
            .child(text(label).font(BODY).color(theme::text_on_identity()).a11y_hidden())
    };
    let length = session.generated.chars().count();
    let cell = ((width - 48.0) / length.max(1) as f32).min(32.0);
    let mut letters = row().key("letters").pl(24.0).a11y_hidden();
    for c in session.generated.chars() {
        letters = letters.child(
            text(c.to_string())
                .font(if cell < 20.0 { BODY } else { TITLE })
                .color(theme::text_on_secret())
                .size(cell, 56.0)
                .align(rune::Align::Center)
                .align_y(rune::Align::Center),
        );
    }
    let mut characters = row().gap(24.0).center_y().flex_wrap();
    if !options.by_words {
        characters = characters
            .child(toggle("lower", "Minúsculas", options.lower, |s| s.options.lower ^= true))
            .child(toggle("upper", "Maiúsculas", options.upper, |s| s.options.upper ^= true))
            .child(toggle("digits", "Números", options.digits, |s| s.options.digits ^= true))
            .child(toggle("symbols", "Símbolos", options.symbols, |s| s.options.symbols ^= true));
    }
    let mode = segmented(
        "by-words",
        "Tipo de senha",
        &[(false, "Caracteres"), (true, "Palavras")],
        options.by_words,
        |s, on| {
            if let Some(session) = &mut s.session {
                session.options.by_words = on;
            }
            s.generate();
        },
    );
    let mut wheel = dial((height * 0.37).clamp(220.0, 300.0), length, session.dial, session.trimming);
    if !options.by_words {
        wheel = wheel.cursor(Cursor::Grab).help("Gire para mudar o tamanho").on_drag(turn);
    }
    let machine = col()
        .key("machine")
        .child(
            col()
                .h(150.0)
                .fill(theme::surface_secret())
                .justify_between()
                .child(row().px(24.0).pt(16.0).child(mode))
                .child(letters),
        )
        .child(
            row()
                .padding(24.0)
                .gap(48.0)
                .center_y()
                .fill(theme::surface_identity())
                .child(wheel)
                .child(
                    col().key("options").grow(1.0).min_w(0.0).gap(32.0).child(characters).child(stepper(
                        Side::Identity,
                        "length",
                        "Tamanho da senha",
                        &format::size(&options),
                        |s, by| {
                            s.change_length(by);
                            s.generate();
                        },
                    )),
                ),
        );
    col().h_full().fill(theme::surface_identity()).child(machine).child(
        row()
            .grow(1.0)
            .min_h(0.0)
            .gap(48.0)
            .padding(24.0)
            .child(result(session))
            .child(previous(session)),
    )
}

/// Clockwise adds characters, and the dial stops with the hand at the shortest and the longest.
fn turn(s: &mut State, drag: &mut Drag, _: &mut Tx) {
    const STEP: f32 = TAU / 24.0;
    let Some(session) = &mut s.session else { return };
    let angle = (drag.y - drag.h / 2.0).atan2(drag.x - drag.w / 2.0);
    if drag.phase != Phase::Move {
        session.trimming = false;
        drag.data_xy = [angle, 0.0];
        return;
    }
    let [last, pending] = drag.data_xy;
    let moved = (angle - last + PI).rem_euclid(TAU) - PI;
    let pending = pending + moved;
    let steps = (pending / STEP).trunc();
    let before = session.options.length;
    let wanted = (before as f32 + steps).clamp(MIN_LENGTH as f32, MAX_LENGTH as f32) as usize;
    let blocked = (before == MIN_LENGTH && pending < 0.0) || (before == MAX_LENGTH && pending > 0.0);
    drag.data_xy = [angle, if blocked { 0.0 } else { pending - steps * STEP }];
    if blocked {
        return;
    }
    session.dial += moved;
    s.trim(wanted);
}

fn result(session: &Session) -> El {
    let bits = session.options.bits();
    let (title, detail) = match bits {
        0..50 => ("Fraca", format!("{bits} bits. Ligue mais tipos ou aumente o tamanho.")),
        50..75 => ("Boa", format!("{bits} bits de sorteio")),
        75..100 => ("Forte", format!("{bits} bits de sorteio")),
        _ => ("Muito forte", format!("{bits} bits de sorteio")),
    };
    col()
        .w(440.0)
        .h_full()
        .gap(16.0)
        .justify_center()
        .child(text(title).key("rating").font(DISPLAY).color(theme::text_on_identity()))
        .child(text(detail).font(TITLE).color(theme::text_on_identity_muted()).wrap())
        .child(
            row()
                .gap(12.0)
                .child(
                    button(Tone::PrimaryOnIdentity, "use", None, "Salvar em registro").on_press(
                        |s: &mut State, tx: &mut Tx| {
                            let Some(session) = &s.session else { return };
                            let secret = rune::TextEdit::new(session.generated.as_str()).secure();
                            s.new_entry(Kind::Password, None, tx);
                            s.editor.secret = secret;
                        },
                    ),
                )
                .child(button(Tone::QuietOnIdentity, "copy-new", Some(&icons::COPY), "Copiar").on_press(
                    |s: &mut State, tx: &mut Tx| {
                        let Some(session) = &s.session else { return };
                        let secret = session.generated.to_string();
                        s.copy_secret(secret, "Senha copiada", tx);
                    },
                ))
                .child(
                    button(Tone::QuietOnIdentity, "again", Some(&icons::DICE_FIVE), "Sortear outra")
                        .on_press(|s: &mut State| s.generate()),
                ),
        )
}

fn previous(session: &Session) -> El {
    let mut list = col().key("previous").grow(1.0).min_w(0.0).h_full().scroll(ScrollSpec::default());
    if session.previous.is_empty() {
        return list.justify_center().child(blank("Anteriores", "As senhas que você descartar aqui ficam à mão até o cofre ser bloqueado."));
    }
    list = list.child(
        text("As anteriores somem quando o cofre é bloqueado.")
            .font(BODY)
            .color(theme::text_on_identity_muted())
            .mb(8.0),
    );
    let zone = jiff::tz::TimeZone::system();
    for (index, (password, at)) in session.previous.iter().enumerate() {
        let time = at.to_zoned_datetime(zone.clone());
        let length = format::count(password.chars().count(), "caractere", "caracteres");
        list = list.child(
            row()
                .key(format!("previous-{index}"))
                .h(48.0)
                .gap(12.0)
                .center_y()
                .child(text(length.clone()).font(BODY).color(theme::text_on_identity()).grow(1.0))
                .child(
                    text(format!("Sorteada às {:02}:{:02}", time.hour(), time.minute()))
                        .font(BODY)
                        .color(theme::text_on_identity_muted()),
                )
                .child(
                    icon_button("copy", &icons::COPY, &format!("Copiar a de {length}"), theme::text_on_identity())
                        .on_press(move |s: &mut State, tx: &mut Tx| {
                            let Some(session) = &s.session else { return };
                            let Some((password, _)) = session.previous.get(index) else { return };
                            let secret = password.to_string();
                            s.copy_secret(secret, "Senha copiada", tx);
                        }),
                ),
        );
    }
    list
}

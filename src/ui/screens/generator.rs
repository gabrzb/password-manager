use rune::tok::TextStyle;
use rune::{Cursor, Drag, El, Phase, ScrollSpec, Tx, col, el, row, text};

use crate::core::generator::{MAX_LENGTH, MAX_WORDS, MIN_LENGTH, MIN_WORDS, Options};
use crate::core::model::Kind;
use crate::ui::components::{Dial, Scale, Side, Tone, button, icon_button, segmented, stepper, switch};
use crate::ui::state::{Session, State};
use crate::ui::theme::{self, BODY, DISPLAY, TITLE};
use crate::ui::{format, icons, layout};

pub fn view(session: &Session) -> El {
    let (width, height) = (layout::page_width(), layout::size().1);
    let (compact, margin) = (layout::compact(), layout::margin());
    let (dial, options) = (Dial::on_page(), session.options);
    let mode = segmented(
        Side::Secret,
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
    let sizes = stepper(Side::Identity, "length", "Tamanho da senha", &format::size(&options), |s, by| {
        s.change_length(by);
        s.generate();
    });
    let drawing = dial.view(&session.generated, options.by_words, &scale(&options), session.dial, session.trimming);
    let grips = dial.grips().into_iter().map(|[x, y, wide, high]| {
        el().absolute(x, y)
            .size(wide, high)
            .cursor(Cursor::Grab)
            .on_drag(move |s: &mut State, drag: &mut Drag, _: &mut Tx| turn(s, drag, [x, y]))
    });
    let sizes = row().w_full().justify_center().child(sizes);
    let all = col().key("machine").w_full().fill(theme::surface_secret());
    if compact {
        let ground = dial.knob_top() + 200.0;
        return col().h_full().fill(theme::surface_identity()).scroll(ScrollSpec::default()).child(
            all.child(drawing)
                .child(el().absolute(0.0, ground).size(width, 4000.0).fill(theme::surface_identity()))
                .children(grips)
                .child(col().w_full().h(dial.knob_top()).pt(8.0).child(row().w_full().justify_center().child(mode)))
                .child(
                    col()
                        .w_full()
                        .px(margin)
                        .pt(26.0)
                        .pb(24.0)
                        .gap(20.0)
                        .child(sizes)
                        .child(result(session, DISPLAY))
                        .children(kinds(&options))
                        .child(previous(session)),
                ),
        );
    }
    let rating = TextStyle::new(80.0 * dial.size().min(1.2), 400.0);
    // The page under the dial is as tall as the window, so its parts share what is left.
    let space = |share: f32| el().grow(share).min_h(8.0);
    all.h_full()
        .child(drawing)
        .child(el().absolute(0.0, dial.ground()).size(width, height).fill(theme::surface_identity()))
        .children(grips)
        .child(col().w_full().h(dial.knob_top()).px(margin).pt(16.0).child(row().child(mode)))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .pt(26.0 * dial.size())
                .pb(24.0)
                .child(sizes)
                .child(space(30.0))
                .child(result(session, rating))
                .child(space(50.0))
                .child(row().w_full().h(26.0).children(kinds(&options)))
                .child(space(66.0))
                .child(row().w_full().px(margin).child(previous(session))),
        )
}

fn scale(options: &Options) -> Scale {
    if options.by_words {
        return Scale { marks: MIN_WORDS..=MAX_WORDS, value: options.words, every: 1, step: 9_f32.to_radians() };
    }
    let step: f32 = if layout::compact() { 3.2 } else { 2.0 };
    Scale { marks: MIN_LENGTH..=MAX_LENGTH, value: options.length, every: 5, step: step.to_radians() }
}

/// The scale follows the hand, and stops with it at the shortest and the longest.
fn turn(s: &mut State, drag: &mut Drag, [left, top]: [f32; 2]) {
    let Some(session) = &mut s.session else {
        return;
    };
    let dial = Dial::on_page();
    let (x, y) = (left + drag.x, top + drag.y);
    let angle = dial.angle(x, y);
    if drag.phase != Phase::Move {
        session.trimming = false;
        session.dial = 0.0;
        drag.data_xy = [angle, if dial.holds(x, y) { 1.0 } else { 0.0 }];
        return;
    }
    let [last, held] = drag.data_xy;
    if held == 0.0 {
        return;
    }
    drag.data_xy[0] = angle;
    let Scale { marks, value, step, .. } = scale(&session.options);
    let moved = session.dial + angle - last;
    let wanted = (value as f32 - (moved / step).round()).clamp(*marks.start() as f32, *marks.end() as f32);
    let by = wanted as i32 - value as i32;
    let rest = moved + by as f32 * step;
    session.dial = rest.clamp(-step / 2.0, step / 2.0);
    s.trim(by);
}

fn kinds(options: &Options) -> Option<El> {
    if options.by_words {
        return None;
    }
    let compact = layout::compact();
    let toggle = |key: &'static str, label: &'static str, on: bool, flip: fn(&mut Session)| {
        let ink = if on { theme::text_on_identity() } else { theme::text_on_identity_muted() };
        let all = row()
            .gap(10.0)
            .center_y()
            .child(switch(Side::Identity, key, label, on, move |s, _| {
                if let Some(session) = &mut s.session {
                    flip(session);
                }
                s.generate();
            }))
            .child(text(label).font(BODY).color(ink).a11y_hidden());
        if compact { all.grow(1.0).flex_basis(0.0) } else { all }
    };
    let lower = toggle("lower", "Minúsculas", options.lower, |s| s.options.lower ^= true);
    let upper = toggle("upper", "Maiúsculas", options.upper, |s| s.options.upper ^= true);
    let digits = toggle("digits", "Números", options.digits, |s| s.options.digits ^= true);
    let symbols = toggle("symbols", "Símbolos", options.symbols, |s| s.options.symbols ^= true);
    Some(if compact {
        let pair = |a, b| row().w_full().gap(12.0).child(a).child(b);
        col().key("options").w_full().gap(20.0).child(pair(lower, upper)).child(pair(digits, symbols))
    } else {
        row().key("options").w_full().justify_center().gap(32.0).children([lower, upper, digits, symbols])
    })
}

fn result(session: &Session, rating: TextStyle) -> El {
    let bits = session.options.bits();
    let (title, detail) = match bits {
        0..50 => ("Fraca", format!("{bits} bits. Ligue mais tipos ou aumente o tamanho.")),
        50..75 => ("Boa", format!("{bits} bits de sorteio")),
        75..100 => ("Forte", format!("{bits} bits de sorteio")),
        _ => ("Muito forte", format!("{bits} bits de sorteio")),
    };
    let compact = layout::compact();
    let action = |tone, key: &str, glyph, label: &str| {
        if compact {
            button(tone, key, None, label).h(48.0).px(8.0).grow(1.0).flex_basis(0.0)
        } else {
            button(tone, key, glyph, label)
        }
    };
    let save = action(Tone::PrimaryOnIdentity, "use", None, if compact { "Salvar" } else { "Salvar em registro" });
    let centered = |line: El| row().w_full().justify_center().child(line);
    col()
        .w_full()
        .child(centered(text(title).key("rating").font(rating).color(theme::text_on_identity())))
        .child(centered(
            text(detail)
                .font(if compact { BODY } else { TITLE })
                .color(theme::text_on_identity_muted())
                .align(rune::Align::Center)
                .wrap()
                .mt(if compact { 6.0 } else { 12.0 }),
        ))
        .child(
            row()
                .w_full()
                .justify_center()
                .gap(8.0)
                .mt(if compact { 20.0 } else { 28.0 })
                .child(save.on_press(|s: &mut State, tx: &mut Tx| {
                    let Some(session) = &s.session else { return };
                    let secret = rune::TextEdit::new(session.generated.as_str()).secure();
                    s.new_entry(Kind::Password, None, tx);
                    s.editor.secret = secret;
                }))
                .child(action(Tone::QuietOnIdentity, "copy-new", Some(&icons::COPY), "Copiar").on_press(
                    |s: &mut State, tx: &mut Tx| {
                        let Some(session) = &s.session else { return };
                        let secret = session.generated.to_string();
                        s.copy_secret(secret, "Senha copiada", tx);
                    },
                ))
                .child(
                    action(Tone::QuietOnIdentity, "again", Some(&icons::DICE_FIVE), "Sortear outra")
                        .on_press(|s: &mut State| s.generate()),
                ),
        )
}

fn previous(session: &Session) -> El {
    const GAP: f32 = 32.0;
    let compact = layout::compact();
    let line = || el().h(1.0).w_full().fill(theme::border_on_identity()).a11y_hidden();
    let note = if session.previous.is_empty() {
        "As senhas que você descartar aqui ficam à mão até o cofre ser bloqueado."
    } else {
        "As anteriores somem quando o cofre é bloqueado."
    };
    let note = text(note).font(BODY).color(theme::text_on_identity_muted()).wrap();
    let zone = jiff::tz::TimeZone::system();
    let columns = ((layout::page_width() - layout::margin() * 2.0 + GAP) / (264.0 + GAP)).round().max(1.0);
    let wide = (layout::page_width() - layout::margin() * 2.0 + GAP) / columns - GAP;
    let made = session.previous.iter().enumerate().map(|(index, (password, at))| {
        let time = at.to_zoned_datetime(zone.clone());
        let length = format::count(password.chars().count(), "caractere", "caracteres");
        let size = text(length.clone()).font(BODY).color(theme::text_on_identity());
        let drawn = text(format!("Sorteada às {:02}:{:02}", time.hour(), time.minute()))
            .font(BODY)
            .color(theme::text_on_identity_muted());
        let copy = icon_button("copy", &icons::COPY, &format!("Copiar a de {length}"), theme::text_on_identity())
            .on_press(move |s: &mut State, tx: &mut Tx| {
                let Some(session) = &s.session else { return };
                let Some((password, _)) = session.previous.get(index) else {
                    return;
                };
                let secret = password.to_string();
                s.copy_secret(secret, "Senha copiada", tx);
            });
        let item = row().key(format!("previous-{index}")).center_y();
        if compact {
            item.w_full().h(52.0).gap(12.0).child(size.grow(1.0)).child(drawn).child(copy)
        } else {
            item.w(wide).h(48.0).child(col().gap(4.0).grow(1.0).child(size).child(drawn)).child(copy)
        }
    });
    if compact {
        return col().key("previous").w_full().child(line()).child(note.mt(16.0).mb(4.0)).children(made);
    }
    // Rows past the last one that fits are a scroll away.
    let rows = if layout::size().1 >= 1000.0 { 2.0 } else { 1.0 };
    let list = row().key("previous").w_full().h(rows * 56.0 - 8.0).gap(GAP).flex_wrap().scroll(ScrollSpec::default());
    col().w_full().child(note.mb(12.0)).child(line()).child(list.mt(13.0).children(made))
}

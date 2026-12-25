use std::path::Path;

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use rune::{Color, Curve, Easing, El, ScrollSpec, Tx, canvas, col, el, row, text};

use super::{empty, plain_area, title_bar};
use crate::core::vault::backup::{Backup, State as Copy};
use crate::core::vault::retention::Keep;
use crate::ui::components::pen::{Pen, rounded};
use crate::ui::components::{
    Frame, Place, Side, Tone, button, corridor, disabled, places, search_field, segmented, stepper, switch,
};
use crate::ui::screens::entries::VALUE;
use crate::ui::state::{BACKUP_CELLS, Session, State};
use crate::ui::theme::{self, BODY, DISPLAY, HEADLINE, TITLE};
use crate::ui::{format, icons, layout};

const SETTINGS: f32 = 96.0;
const SEARCH: f32 = 72.0;
/// Empty frames behind the oldest copy.
const SPARE: usize = 14;
/// Older than this, the routine keeps one copy a week or a month, and they get darker.
const DAILY: SignedDuration = SignedDuration::from_hours(7 * 24);

pub fn view(state: &State, session: &Session) -> El {
    if state.app_folder.is_some() {
        let save = button(
            Tone::PrimaryOnSecret,
            "save-copy",
            Some(&icons::ARCHIVE),
            if session.backing_up { "Gravando" } else { "Salvar uma cópia" },
        );
        let save = if session.backing_up {
            disabled(save)
        } else {
            save.on_press(|s: &mut State, tx: &mut Tx| s.choose_copy_place(tx))
        };
        return col().h_full().child(title_bar(el(), Vec::new())).child(plain_area(empty(
            &icons::ARCHIVE,
            theme::pin_setting(),
            "Cópia do cofre",
            "O cofre some se o app for desinstalado. Guarde uma cópia em outro lugar. Ela é cifrada com a senha do cofre, e você abre em Trocar de cofre, Buscar arquivo.",
            [save],
        )));
    }
    let Some(folder) = state.backup_folder() else {
        let choose = button(Tone::PrimaryOnSecret, "choose", None, "Escolher pasta")
            .on_press(|s: &mut State, tx: &mut Tx| s.choose_backup_folder(false, tx));
        return col().h_full().child(title_bar(el(), Vec::new())).child(plain_area(empty(
            &icons::ARCHIVE,
            theme::pin_setting(),
            "Sem backup",
            "Escolha uma pasta, de preferência em outro disco. O Keepo só grava nela quando você mandar ou ligar o backup automático. As cópias são cifradas com a senha do cofre.",
            [choose],
        )));
    };
    let compact = layout::compact();
    let (width, height) = (layout::page_width(), layout::size().1);
    let has_copies = session.backups.as_ref().is_some_and(|all| !all.is_empty());
    let search = search_field(Side::Secret, "Buscar por data", &state.search);
    let page = col().h_full();
    if compact {
        let room = height - layout::TOP_BAR;
        let settings = settings_on_phone(state, session, &folder);
        let list = col().key("list").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default());
        if !has_copies {
            let below = if state.automatic_backup() { 184.0 } else { 152.0 };
            return page.child(list.child(no_copies(session, [width, (room - below).max(420.0)])).child(settings));
        }
        let search = el().px(16.0).pt(12.0).pb(12.0).child(search.w_full().h(44.0));
        let make = back_up_button(Tone::PrimaryOnIdentity, session).h(52.0).grow(1.0);
        let foot = row().h(layout::BOTTOM_BAR).px(16.0).center_y().fill(theme::surface_identity()).child(make);
        let least = room - 68.0 - layout::BOTTOM_BAR - 200.0;
        return page
            .child(list.child(search).child(copies(state, session, [width, least])).child(settings))
            .child(foot);
    }
    let settings = settings(state, session, &folder);
    let list = col().key("list").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default());
    if !has_copies {
        return page.child(list.child(no_copies(session, [width, height - SETTINGS]))).child(settings);
    }
    let bar = row()
        .key("bar")
        .role("toolbar")
        .h(SEARCH)
        .px(24.0)
        .center_y()
        .justify_between()
        .child(search.w(372.0))
        .child(back_up_button(Tone::PrimaryOnSecret, session));
    page.child(bar).child(list.child(copies(state, session, [width, height - SETTINGS - SEARCH]))).child(settings)
}

fn back_up_button(tone: Tone, session: &Session) -> El {
    let make = button(tone, "backup", Some(&icons::ARCHIVE), if session.backing_up { "Gravando" } else { "Fazer backup" });
    if session.backing_up { disabled(make) } else { make.on_press(|s: &mut State| s.back_up(false)) }
}

/// How much of the running backup is written, on the edge of the settings.
fn progress(session: &Session) -> El {
    let width = layout::page_width();
    let reach = width * session.backup_shown as f32 / BACKUP_CELLS as f32;
    el().key(format!("filling-{}", session.backup_run))
        .absolute(0.0, 0.0)
        .size(width, 4.0)
        .a11y_hidden()
        .opacity(if session.backing_up { 1.0 } else { 0.0 })
        .opacity_motion(Curve::tween(0.8, Easing::EASE_IN))
        .child(el().key("filled").h(4.0).fill(theme::text_on_identity()).animated_width(reach, Curve::tween(0.4, Easing::LINEAR)))
}

/// Each copy in the folder, the newest one in front.
fn copies(state: &State, session: &Session, [width, least]: [f32; 2]) -> El {
    let (now, zone) = (Timestamp::now(), TimeZone::system());
    let query = format::fold(state.search.text.trim());
    let mut backups: Vec<(&Backup, String)> = session
        .backups
        .iter()
        .flatten()
        .map(|backup| (backup, format::day_and_time(backup.taken, now, &zone)))
        .filter(|(_, when)| format::fold(when).contains(&query))
        .collect();
    backups.sort_by_key(|(backup, _)| std::cmp::Reverse(backup.taken));
    if backups.is_empty() {
        let nothing = text("Nenhuma cópia combina com a busca.").font(BODY).color(theme::text_on_secret());
        return el().w_full().h(least).px(layout::margin()).pt(24.0).fill(theme::copy_new()).child(nothing);
    }
    let compact = layout::compact();
    let automatic = state.automatic_backup();
    let current =
        backups.iter().position(|(backup, _)| session.backup_open == Some(backup.taken)).unwrap_or_default();
    let (row, open) = if compact { (40.0, 104.0) } else { (42.0, 124.0) };
    let ([left, right, floor], [spare_top, spare_left, spare_right, spare_floor]) =
        if compact { ([4.0, 7.0, 2.3], [2.0, 1.0, 1.9, 1.4]) } else { ([14.0, 30.0, 6.0], [3.0, 4.0, 8.0, 2.0]) };
    // Many copies would close the corridor before its end.
    let closing = (width * 0.33 / ((left + right) * backups.len() as f32)).min(1.0);
    let recent = backups.iter().filter(|(backup, _)| now.duration_since(backup.taken) < DAILY).count();
    let mut frames: Vec<Frame> = Vec::with_capacity(backups.len() + SPARE);
    for (k, (backup, _)) in backups.iter().enumerate() {
        let tone = if k == 0 || k == current {
            theme::surface_raised_secret()
        } else if k < recent {
            theme::copy_new().mix(theme::copy_week(), (k - 1) as f32 / (recent.max(7) - 2) as f32)
        } else {
            let share = (k - recent) as f32 / (backups.len() - recent) as f32;
            theme::copy_old().mix(theme::corridor_end(), share * 0.5)
        };
        frames.push(Frame {
            tone: if backup.state == Copy::Corrupt { theme::pin_misaligned() } else { tone },
            top: if k == current { open } else { row },
            left: left * closing,
            right: right * closing,
            floor: floor * closing,
        });
    }
    for k in 0..SPARE {
        frames.push(Frame {
            tone: theme::copy_old().mix(theme::corridor_end(), 0.5 + 0.5 * k as f32 / SPARE as f32),
            top: spare_top,
            left: spare_left,
            right: spare_right,
            floor: spare_floor,
        });
    }
    let taken: f32 = frames.iter().map(|frame| frame.top + frame.floor).sum();
    let back = if automatic { 100.0 } else { 60.0 };
    let size = [width, least.max(taken + back)];
    let places = places(size, &frames);
    let mut all = el()
        .key("copies")
        .role("list")
        .size(size[0], size[1])
        .child(corridor(size, &frames, theme::corridor_end(), false));
    for (k, (backup, when)) in backups.iter().enumerate() {
        let light = k == current || k < recent.max(1);
        let ink = if backup.state == Copy::Corrupt {
            theme::text_on_pin()
        } else if light {
            theme::text_on_secret()
        } else {
            theme::text_on_safe()
        };
        all = all.child(copy_row(backup, when, k == current, ink, places[k], frames[k].top));
    }
    if automatic {
        all = all.child(keep(state, width, places[frames.len()]));
    }
    all
}

fn copy_row(backup: &Backup, when: &str, current: bool, ink: Color, [left, top, right, _]: Place, height: f32) -> El {
    let (detail, usable) = match backup.state {
        Copy::Intact { entries } => (format::count(entries, "registro", "registros"), true),
        Copy::OtherPassword => ("Proteção antiga".into(), true),
        Copy::Corrupt => ("Arquivo corrompido".into(), false),
    };
    let compact = layout::compact();
    let (before, after) = if compact { (16.0, 23.0) } else { (24.0, 54.0) };
    let line = row()
        .key(format!("backup-{}", backup.taken.as_second()))
        .absolute(left, top)
        .size(right - left, height)
        .frame_motion(Curve::Instant)
        .pl(before)
        .pr(after)
        .gap(12.0)
        .center_y();
    if !current {
        let taken = backup.taken;
        return line
            .role("button")
            .label(format!("{when}, {detail}"))
            .focusable(true)
            .hover(ink.alpha(0.08))
            .focus_ring(2.0, -2.0, ink)
            .on_press(move |s: &mut State| {
                if let Some(session) = &mut s.session {
                    session.backup_open = Some(taken);
                }
            })
            .child(text(when).font(BODY).color(ink).truncate().grow(1.0).min_w(0.0).a11y_hidden())
            .child(text(detail).font(BODY).color(ink).a11y_hidden());
    }
    let title = if !compact { DISPLAY } else if when.chars().count() > 24 { BODY } else { TITLE };
    let mut line = line.role("listitem").child(
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(4.0)
            .child(text(when).font(title).color(ink).truncate())
            .child(text(detail).font(BODY).color(ink.alpha(0.78))),
    );
    if usable {
        let path = backup.path.clone();
        line = line.child(
            button(Tone::QuietOnSecret, "restore", None, "Restaurar")
                .h(44.0)
                .label(format!("Restaurar {when}"))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.ask_restore(path.clone());
                    tx.focus_when_shown("dialog-password", false);
                }),
        );
    }
    line
}

/// How long the routine keeps the copies, at the end of the corridor.
fn keep(state: &State, width: f32, [left, top, right, bottom]: Place) -> El {
    let center = (left + right) / 2.0;
    let half = center.min(width - center);
    let label = "Guardar cópias por";
    let fit = |control: El| if layout::compact() { control.w(302.0) } else { control };
    col()
        .absolute(center - half, top)
        .size(half * 2.0, bottom - top)
        .gap(12.0)
        .center()
        .child(text(label).font(if layout::compact() { BODY } else { VALUE }).color(theme::text_on_safe()).a11y_hidden())
        .child(fit(segmented(
            Side::Identity,
            "backup-keep",
            label,
            &[(Keep::Week, "1 semana"), (Keep::Month, "1 mês"), (Keep::Year, "1 ano"), (Keep::Forever, "Sempre")],
            state.known().backup_keep,
            |s, keep| {
                s.settings.remember(&s.path).backup_keep = keep;
                s.save_settings();
            },
        )))
}

/// An empty corridor, with the place of the first copy marked in front.
fn no_copies(session: &Session, size: [f32; 2]) -> El {
    let compact = layout::compact();
    let [width, height] = size;
    let front = if compact { 184.0 } else { 168.0 };
    let steps: [(usize, [f32; 4]); 3] = if compact {
        [(6, [34.0, 4.0, 7.0, 4.0]), (4, [24.0, 4.0, 7.0, 4.0]), (12, [4.0, 2.0, 4.0, 3.0])]
    } else {
        [(6, [40.0, 14.0, 30.0, 8.0]), (4, [28.0, 14.0, 30.0, 8.0]), (12, [7.0, 6.0, 12.0, 2.0])]
    };
    let [_, sides @ ..] = steps[0].1;
    let all: Vec<[f32; 4]> = std::iter::once([front, sides[0], sides[1], sides[2]])
        .chain(steps.iter().flat_map(|(count, step)| std::iter::repeat_n(*step, *count)))
        .collect();
    let taken: f32 = all[1..].iter().map(|[top, _, _, floor]| top + floor).sum();
    let share = ((height - front - 60.0) / taken).min(1.0);
    let count = all.len() as f32;
    let frames: Vec<Frame> = all
        .into_iter()
        .enumerate()
        .map(|(k, [top, left, right, floor])| Frame {
            tone: theme::corridor().mix(theme::corridor_end(), k as f32 / count),
            top: if k == 0 { top } else { top * share },
            left,
            right,
            floor: floor * share,
        })
        .collect();
    let (margin, over) = if compact { (12.0, 14.0) } else { (24.0, 46.0) };
    let inside = [width - margin - over, front - if compact { 24.0 } else { 36.0 }];
    let mut pen = Pen::new();
    pen.dashed(&rounded(1.0, 1.0, inside[0] - 2.0, inside[1] - 2.0, [14.0; 2]), 2.0, 10.0, theme::text_on_safe());
    let ink = theme::text_on_safe();
    let hint = if session.backups.is_some() { "0 cópias nesta pasta" } else { "A pasta ainda não foi lida" };
    let words = col()
        .gap(4.0)
        .child(text("Nenhum").font(if compact { HEADLINE } else { DISPLAY }).color(ink))
        .child(text(hint).font(VALUE).color(ink));
    let make = back_up_button(Tone::PrimaryOnIdentity, session);
    let content = if compact {
        col().px(16.0).justify_center().gap(16.0).child(words).child(make.h(52.0).w_full())
    } else {
        row().px(28.0).center_y().justify_between().child(words).child(make.h(56.0).px(24.0))
    };
    el().size(width, height)
        .child(corridor(size, &frames, theme::corridor_end(), true))
        .child(
            el().absolute(margin, if compact { 12.0 } else { 20.0 })
                .size(inside[0], inside[1])
                .child(canvas(pen.shape).size(inside[0], inside[1]).absolute(0.0, 0.0).a11y_hidden())
                .child(content.absolute(0.0, 0.0).size(inside[0], inside[1])),
        )
}

fn place(session: &Session, folder: &Path) -> El {
    let count = session.backups.as_ref().map(Vec::len).filter(|count| *count > 0);
    let count = count.map(|count| format::count(count, "cópia nesta pasta", "cópias nesta pasta"));
    col()
        .min_w(0.0)
        .shrink()
        .gap(4.0)
        .child(
            text(format::short_path(folder))
                .font(if layout::compact() { BODY } else { VALUE })
                .color(theme::text_on_identity())
                .truncate(),
        )
        .children(count.map(|count| text(count).font(BODY).color(theme::text_on_identity_muted())))
}

fn change_button() -> El {
    button(Tone::QuietOnIdentity, "change", None, "Trocar destino")
        .h(44.0)
        .on_press(|s: &mut State, tx: &mut Tx| s.choose_backup_folder(false, tx))
}

fn automatic_label(on: bool) -> El {
    let (ink, muted) = (theme::text_on_identity(), theme::text_on_identity_muted());
    let when = if on { "Todo dia e ao fechar o cofre" } else { "Só quando você mandar" };
    col()
        .gap(4.0)
        .child(text("Backup automático").font(BODY).color(ink).a11y_hidden())
        .child(text(when).font(BODY).color(muted))
}

fn automatic_switch(on: bool) -> El {
    switch(Side::Identity, "automatic", "Backup automático", on, move |s, tx| s.set_automatic_backup(!on, tx))
}

fn hour(state: &State) -> El {
    let hour = format!("{:02}:00", state.known().backup_hour);
    stepper(Side::Identity, "backup-hour", "Horário do backup", &hour, |s, by| s.change_backup_hour(by))
}

fn hour_label() -> El {
    text("Horário do backup").font(BODY).color(theme::text_on_identity()).a11y_hidden()
}

fn settings(state: &State, session: &Session, folder: &Path) -> El {
    let on = state.automatic_backup();
    let mut line = row()
        .key("backup-settings")
        .w_full()
        .h(SETTINGS)
        .px(24.0)
        .gap(16.0)
        .center_y()
        .fill(theme::surface_identity())
        .child(progress(session))
        .child(place(session, folder))
        .child(change_button())
        .child(el().grow(1.0))
        .child(automatic_label(on))
        .child(automatic_switch(on));
    if on {
        let label = (layout::page_width() >= 1100.0).then(|| hour_label().ml(24.0));
        line = line.children(label).child(hour(state).w(168.0));
    }
    line
}

fn settings_on_phone(state: &State, session: &Session, folder: &Path) -> El {
    let on = state.automatic_backup();
    let line = || row().w_full().min_h(64.0).gap(12.0).center_y().justify_between();
    col()
        .key("backup-settings")
        .w_full()
        .px(16.0)
        .pt(12.0)
        .pb(12.0)
        .fill(theme::surface_identity())
        .child(progress(session))
        .child(line().child(place(session, folder)).child(change_button()))
        .child(line().child(automatic_label(on)).child(automatic_switch(on)))
        .children(on.then(|| line().child(hour_label()).child(hour(state))))
}

use jiff::Timestamp;
use jiff::tz::TimeZone;
use rune::{El, ScrollSpec, Tx, col, el, icon, row, text};

use super::{actions, backdrop, bar, empty, gap, opened, plain_area, setting, title_bar};
use crate::core::vault::backup::{Backup, State as Copy};
use crate::core::vault::retention::Keep;
use crate::ui::components::{Side, Tone, button, closed_secret, disabled, filling_secret, name_side, search_field, segmented, split, stepper, switch};
use crate::ui::state::{BACKUP_CELLS, Session, State};
use crate::ui::theme::{self, BODY};
use crate::ui::{format, icons};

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
    let now = Timestamp::now();
    let zone = TimeZone::system();
    let query = format::fold(state.search.text.trim());
    let mut backups: Vec<(&Backup, String)> = session
        .backups
        .iter()
        .flatten()
        .map(|backup| (backup, format::day_and_time(backup.taken, now, &zone)))
        .collect();
    backups.sort_by_key(|(backup, _)| std::cmp::Reverse(backup.taken));
    let latest = backups.first().map(|(_, when)| when.clone());
    let total = backups.len();
    backups.retain(|(_, when)| format::fold(when).contains(&query));

    let make = button(
        Tone::PrimaryOnSecret,
        "backup",
        Some(&icons::ARCHIVE),
        if session.backing_up { "Gravando" } else { "Fazer backup" },
    );
    let make = if session.backing_up { disabled(make) } else { make.on_press(|s: &mut State| s.back_up(false)) };
    let automatic = state.automatic_backup();
    let hour = format!("{:02}:00", state.known().backup_hour);
    let routine =
        if automatic { format!("Todo dia às {hour} e ao fechar o cofre") } else { "Só quando você mandar".into() };
    let change = button(Tone::QuietOnSecret, "change", None, "Trocar destino")
        .on_press(|s: &mut State, tx: &mut Tx| s.choose_backup_folder(false, tx));
    let place = format::short_path(&folder);
    let summary = opened(
        latest.as_deref().unwrap_or("Nenhum"),
        theme::pin_setting(),
        [&place, &routine],
        None,
        filling_secret(session.backup_run, session.backup_shown, BACKUP_CELLS),
        actions([
            text(format::count(total, "cópia nesta pasta", "cópias nesta pasta"))
                .font(theme::TITLE)
                .color(theme::text_on_secret()),
            change,
        ]),
    );
    let mut list = col().key("list").role("list").w_full().h_full().scroll(ScrollSpec::default());
    list = list.child(setting(
        "Backup automático",
        switch(Side::Secret, "automatic", "Backup automático", automatic, move |s, tx| {
            s.set_automatic_backup(!automatic, tx);
        }),
    ));
    if automatic {
        list = list
            .child(setting(
                "Horário do backup",
                stepper(Side::Secret, "backup-hour", "Horário do backup", &hour, |s, by| s.change_backup_hour(by)),
            ))
            .child(setting(
                "Guardar cópias por",
                segmented(
                Side::Secret,
                    "backup-keep",
                    "Guardar cópias por",
                    &[(Keep::Week, "1 semana"), (Keep::Month, "1 mês"), (Keep::Year, "1 ano"), (Keep::Forever, "Sempre")],
                    state.known().backup_keep,
                    |s, keep| {
                        s.settings.remember(&s.path).backup_keep = keep;
                        s.save_settings();
                    },
                ),
            ));
    }
    list = list.child(gap());
    for (backup, when) in &backups {
        list = list.child(copy_row(backup, when));
    }
    col()
        .h_full()
        .child(bar(search_field(Side::Identity, "Buscar por data", &state.search), [make]))
        .child(summary)
        .child(backdrop(list))
}

fn copy_row(backup: &Backup, when: &str) -> El {
    let (detail, usable) = match backup.state {
        Copy::Intact { entries } => (format::count(entries, "registro", "registros"), true),
        Copy::OtherPassword => ("Proteção antiga".into(), true),
        Copy::Corrupt => ("Arquivo corrompido".into(), false),
    };
    let ink = theme::text_on_pin();
    let pin = row()
        .h(theme::CONTROL_HEIGHT)
        .px(16.0)
        .gap(12.0)
        .center_y()
        .corners([theme::RADIUS_PIN, 0.0, 0.0, theme::RADIUS_PIN])
        .fill(if usable { theme::pin_setting() } else { theme::pin_misaligned() })
        .child(icon(&icons::ARCHIVE, 18.0).color(ink))
        .child(text(when).font(BODY).color(ink))
        .child(text(detail).font(BODY).color(ink.alpha(0.78)).grow(1.0).align(rune::Align::End));
    let mut right = row().h(48.0).pr(24.0).gap(12.0).center_y().child(closed_secret(16)).child(el().grow(1.0));
    if usable {
        let path = backup.path.clone();
        right = right.child(
            button(Tone::QuietOnSecret, "restore", None, "Restaurar")
                .label(format!("Restaurar {when}"))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.ask_restore(path.clone());
                    tx.focus_when_shown("dialog-password", false);
                }),
        );
    }
    split(name_side().h(48.0).pl(24.0).justify_center().child(pin), right)
        .key(format!("backup-{}", backup.taken.as_second()))
        .role("listitem")
}

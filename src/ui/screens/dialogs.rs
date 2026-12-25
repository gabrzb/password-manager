use rune::{El, ScrollSpec, Tx, col, el, row, text};

use crate::core::model::{Id, Kind, TRASH_DAYS};
use crate::ui::components::{Side, Tone, button, disabled, field, icon_button, labeled, password_rules};
use crate::ui::dialog::Dialog;
use crate::ui::state::{Session, State};
use crate::ui::theme::{self, BODY, TITLE};
use crate::ui::{format, icons, info, layout};

fn password_field(key: &str, label: &str, edit: &rune::TextEdit, lens: fn(&mut State) -> &mut rune::TextEdit) -> El {
    labeled(Side::Secret, label, field(Side::Secret, key, None, label, "", edit, lens))
}

fn name_field(label: &str, state: &State) -> El {
    let input = field(Side::Secret, "dialog-name", None, label, "", &state.form.name, |s| &mut s.form.name);
    labeled(Side::Secret, label, input)
}

pub fn view(state: &State, session: &Session, dialog: &Dialog) -> El {
    let name = |id| session.entry(id).map_or("", |entry| entry.name.as_str());
    let form = &state.form;
    let current = || password_field("dialog-password", "Senha atual", &form.password, |s| &mut s.form.password);
    let mut fields: Vec<El> = Vec::new();
    let (title, body, confirm) = match dialog {
        Dialog::DeleteEntry(id) => (
            format!("Excluir {}?", name(id)),
            format!("O registro fica {TRASH_DAYS} dias na Lixeira e depois some de vez."),
            "Excluir",
        ),
        Dialog::Purge(id) => (
            format!("Excluir {} de vez?", name(id)),
            "Não dá para desfazer. Só os backups já gravados ainda podem ter este registro.".into(),
            "Excluir de vez",
        ),
        Dialog::EmptyTrash => (
            "Esvaziar a Lixeira?".into(),
            format!(
                "{} de vez. Não dá para desfazer.",
                match session.trash().len() {
                    1 => "1 registro some".to_string(),
                    n => format!("{n} registros somem"),
                }
            ),
            "Esvaziar",
        ),
        Dialog::History(id) => {
            fields.push(old_passwords(session, *id));
            (
                format!("Senhas antigas de {}", name(id)),
                String::new(),
                "Apagar todas",
            )
        }
        Dialog::NewFolder(_) => {
            fields.push(name_field("Nome da pasta", state));
            ("Nova pasta".into(), String::new(), "Criar pasta")
        }
        Dialog::RenameFolder(..) => {
            fields.push(name_field("Nome da pasta", state));
            ("Renomear pasta".into(), String::new(), "Renomear")
        }
        Dialog::DeleteFolder(id, kind) => {
            let folder = session.folders(*kind).find(|(known, _)| *known == id).map_or("", |(_, name)| name);
            let things = match kind {
                Kind::Password => "As senhas vão",
                Kind::Note => "As notas vão",
                Kind::Wifi => "As redes vão",
            };
            (format!("Excluir a pasta {folder}?"), format!("{things} para Sem pasta."), "Excluir pasta")
        }
        Dialog::MoveTo(kind) => {
            fields.push(destinations(session, *kind));
            ("Mover para".into(), String::new(), "")
        }
        Dialog::ChangePassword => {
            fields.push(current());
            fields.push(password_field("dialog-new", "Senha nova", &form.new, |s| &mut s.form.new));
            fields.push(password_rules(Side::Secret, &form.new.text));
            fields.push(password_field("dialog-repeat", "Senha nova de novo", &form.repeat, |s| &mut s.form.repeat));
            (
                "Trocar a senha do cofre".into(),
                "Não existe recuperação: sem a senha nova, o cofre não abre mais.".into(),
                if state.busy { "Trocando" } else { "Trocar" },
            )
        }
        Dialog::Import(plan) => {
            let mut lines = vec![format::count(plan.new, "registro novo", "registros novos")];
            if plan.repeated > 0 {
                lines.push(format::count(plan.repeated, "repetido, que fica de fora", "repetidos, que ficam de fora"));
            }
            if plan.invalid > 0 {
                lines.push(format::count(plan.invalid, "linha sem dados para importar", "linhas sem dados para importar"));
            }
            if plan.extras > 0 {
                lines.push(format::count(
                    plan.extras,
                    "com campo extra, que vai para as anotações",
                    "com campos extras, que vão para as anotações",
                ));
            }
            lines.push("O CSV guarda as senhas abertas. Apague o arquivo depois de importar.".into());
            ("Importar senhas?".into(), lines.join("\n"), if plan.new == 0 { "" } else { "Importar" })
        }
        Dialog::AddKeyFile => {
            fields.push(current());
            (
                "Exigir um arquivo-chave?".into(),
                "Além da senha, o cofre passa a pedir um arquivo. Sem ele, nem a senha certa abre o cofre, e não existe recuperação. Guarde em um pendrive, longe do cofre, e faça uma cópia em outro lugar seguro.\nOs backups que já existem continuam abrindo só com a senha.".into(),
                if state.busy { "Ligando" } else { "Escolher onde guardar" },
            )
        }
        Dialog::RemoveKeyFile => {
            fields.push(current());
            (
                "Deixar de exigir o arquivo-chave?".into(),
                "O cofre volta a abrir só com a senha. Guarde o arquivo: os backups feitos até agora com ele ainda o pedem.".into(),
                if state.busy { "Desligando" } else { "Desligar" },
            )
        }
        Dialog::Restore { needs_key_file, .. } => {
            fields.push(password_field("dialog-password", "Senha do backup", &form.password, |s| &mut s.form.password));
            if *needs_key_file {
                let name = match &form.key_file {
                    Some(path) => format::file_name(path),
                    None if session.has_key_file => "O mesmo deste cofre".into(),
                    None => "Nenhum escolhido".into(),
                };
                let choose = button(Tone::QuietOnSecret, "dialog-key-file", None, "Escolher arquivo")
                    .on_press(|s: &mut State, tx: &mut Tx| s.choose_key_file(tx));
                let name = text(name).font(BODY).color(theme::text_on_secret()).truncate().shrink();
                fields.push(labeled(Side::Secret, "Arquivo-chave", row().gap(12.0).center_y().child(choose).child(name)));
            }
            (
                "Restaurar este backup?".into(),
                "O cofre volta a ser como era na data da cópia. O cofre atual é guardado em um arquivo ao lado.".into(),
                if state.busy { "Restaurando" } else { "Restaurar" },
            )
        }
        Dialog::DeleteVault => {
            let vault = format::vault_name(&state.path);
            fields.push(name_field("Nome do cofre", state));
            (
                format!("Excluir o cofre {vault}?"),
                format!("Todos os registros somem. Os backups já gravados continuam. Digite {vault} para confirmar."),
                if state.busy { "Excluindo" } else { "Excluir cofre" },
            )
        }
        Dialog::Info => {
            let (title, body) = info::about(state).unwrap_or_default();
            (title.into(), body, "")
        }
        Dialog::Discard(_) => {
            ("Descartar as alterações?".into(), String::new(), "Descartar")
        }
    };

    let ink = theme::text_on_secret();
    let mut panel = col()
        .key("dialog")
        .role("dialog")
        .label(title.clone())
        .w((layout::size().0 - layout::margin() * 2.0).min(480.0))
        .max_h(layout::size().1 - layout::margin() * 2.0)
        .scroll(ScrollSpec::default())
        .padding(if layout::compact() { 20.0 } else { 24.0 })
        .gap(16.0)
        .radius(theme::RADIUS_SURFACE)
        .fill(theme::surface_secret())
        .modal_tx(false, |s: &mut State, _| {
            if !s.busy {
                s.dialog = None;
                s.form = Default::default();
            }
        })
        .child(text(title).font(TITLE).color(ink).wrap());
    if !body.is_empty() {
        let line = |line: &str| text(line.to_string()).font(BODY).color(theme::text_on_secret_muted()).wrap();
        panel = panel.child(col().gap(8.0).children(body.lines().map(line)));
    }
    for field in fields {
        panel = panel.child(field);
    }
    if let Some(notice) = state.notice.as_ref().filter(|notice| notice.error) {
        panel = panel.child(
            text(notice.text.clone())
                .key("dialog-error")
                .font(BODY)
                .color(theme::text_on_pin())
                .wrap()
                .live_region(rune::LiveRegion::Assertive)
                .padding(12.0)
                .radius(theme::RADIUS_CONTROL)
                .fill(theme::pin_misaligned()),
        );
    }
    let cancel = button(Tone::QuietOnSecret, "dialog-cancel", None, if matches!(dialog, Dialog::History(_) | Dialog::Info) { "Fechar" } else { "Cancelar" });
    let cancel = if state.busy {
        disabled(cancel)
    } else {
        cancel.on_press(|s: &mut State| {
            s.dialog = None;
            s.form = Default::default();
        })
    };
    let mut buttons = row().gap(12.0).flex_wrap().justify_end().child(cancel);
    if !confirm.is_empty() {
        let action = button(Tone::PrimaryOnSecret, "dialog-confirm", None, confirm);
        buttons = buttons.child(if state.busy {
            disabled(action)
        } else {
            action.on_press(|s: &mut State, tx: &mut Tx| s.confirm(tx))
        });
    }
    el().key("dialog-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(theme::overlay())
        .child(panel.child(buttons))
}

fn old_passwords(session: &Session, id: Id) -> El {
    let mut all = col().key("old-passwords").role("list").max_h(320.0).scroll(ScrollSpec::default());
    let zone = jiff::tz::TimeZone::system();
    for (index, old) in session.entry(&id).map_or(&[][..], |entry| &entry.history).iter().enumerate() {
        let until = jiff::Timestamp::from_second(old.until)
            .map_or(String::new(), |at| format::day_and_time(at, jiff::Timestamp::now(), &zone));
        let copy =
            icon_button("copy-old", &icons::COPY, &format!("Copiar a trocada em {until}"), theme::text_on_secret())
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    let Some(entry) = s.session.as_ref().and_then(|session| session.entry(&id)) else {
                        return;
                    };
                    let Some(old) = entry.history.get(index) else {
                        return;
                    };
                    let secret = old.password.to_string();
                    s.copy_secret(secret, "Senha antiga copiada", tx);
                    s.dialog = None;
                });
        all = all.child(
            row()
                .key(format!("old-{index}"))
                .role("listitem")
                .h(48.0)
                .gap(12.0)
                .center_y()
                .child(text(format!("Trocada: {until}")).font(BODY).color(theme::text_on_secret()).grow(1.0))
                .child(copy),
        );
    }
    all
}

fn destinations(session: &Session, kind: Kind) -> El {
    let mut folders: Vec<_> = session.folders(kind).map(|(id, name)| (Some(*id), name.to_string())).collect();
    folders.sort_by_cached_key(|(_, name)| format::fold(name));
    folders.push((None, "Sem pasta".into()));
    let mut all = col().key("destinations").gap(8.0).max_h(320.0).scroll(ScrollSpec::default());
    for (id, name) in folders {
        let key = format!("to-{}", id.map_or("none".into(), |id| format::hex(&id)));
        all = all.child(
            button(Tone::QuietOnSecret, &key, None, &name).on_press(move |s: &mut State| s.move_selected(id)),
        );
    }
    all
}

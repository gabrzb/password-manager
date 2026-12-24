use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::PathBuf;

use jiff::Timestamp;
use rune::{FileDialogOptions, FileHandle, Tx};
use zeroize::Zeroizing;

use super::editor::Editor;
use super::format;
use super::layout;
use super::state::{Page, Screen, State, fresh_id, line};
use crate::core::import::{self, Plan};
use crate::core::keyfile;
use crate::core::model::{Entry, Id, Item, Kind};
use crate::core::vault::restore::restore;
use crate::core::vault::{Error, Vault};

const LARGEST_CSV: u64 = 64 * 1024 * 1024;

pub enum Dialog {
    DeleteEntry(Id),
    History(Id),
    Purge(Id),
    EmptyTrash,
    NewFolder(Kind),
    RenameFolder(Id, Kind),
    DeleteFolder(Id, Kind),
    MoveTo(Kind),
    ChangePassword,
    Import(Plan),
    AddKeyFile,
    RemoveKeyFile,
    Restore { backup: PathBuf, needs_key_file: bool },
    DeleteVault,
    Discard(Screen),
}

impl State {
    pub fn ask(&mut self, dialog: Dialog) {
        self.form = Default::default();
        self.notice = None;
        self.menu = false;
        self.dialog = Some(dialog);
    }

    pub fn ask_restore(&mut self, backup: PathBuf) {
        let needs_key_file = Vault::needs_key_file(&backup).unwrap_or(false);
        self.ask(Dialog::Restore { backup, needs_key_file });
    }

    pub fn go(&mut self, screen: Screen, tx: &mut Tx) {
        if self.editor.is_dirty() {
            return self.ask(Dialog::Discard(screen));
        }
        self.leave_to(screen, tx);
    }

    /// With one column, an open entry takes the place of the list it came from.
    pub fn opened_alone(&self) -> bool {
        let listed = matches!(self.screen, Screen::Page(Page::All | Page::Kind(_)))
            || self.screen == Screen::Page(Page::Home) && !self.search.text.is_empty();
        layout::compact() && listed && self.session.as_ref().is_some_and(|session| session.open.is_some())
    }

    /// The page shows a list that a new entry can join.
    pub fn creates(&self) -> bool {
        let choosing = self.session.as_ref().is_some_and(|session| session.selected.is_some());
        matches!(self.screen, Screen::Page(Page::Home | Page::All | Page::Kind(_)))
            && !self.editor.active
            && !choosing
            && !self.opened_alone()
    }

    /// One step out of where the user is. False when there is nowhere left to go.
    pub fn back(&mut self, tx: &mut Tx) -> bool {
        let alone = self.opened_alone();
        match self.screen {
            Screen::Vaults => return false,
            Screen::Create | Screen::Login => self.show(Screen::Vaults),
            Screen::Page(_) if self.editor.active => self.go(self.screen, tx),
            Screen::Page(page) => {
                let Some(session) = &mut self.session else {
                    return false;
                };
                if alone {
                    if let Some(id) = session.open {
                        tx.scroll_center_in_instant("list", format!("entry-{}", format::hex(&id)));
                    }
                    session.close_entry();
                } else if session.selected.is_some() {
                    session.selected = None;
                } else if !self.search.text.is_empty() {
                    self.search = line();
                } else if page != Page::Home {
                    self.go(Screen::Page(Page::Home), tx);
                } else {
                    return false;
                }
            }
        }
        true
    }

    fn leave_to(&mut self, screen: Screen, tx: &mut Tx) {
        self.editor = Editor::default();
        match screen {
            Screen::Login => self.lock(tx),
            _ => {
                self.show(screen);
                if screen == Screen::Page(Page::Trash) {
                    self.drop_expired();
                }
                if screen == Screen::Page(Page::Backup) {
                    self.refresh_backups();
                }
                let empty = self.session.as_ref().is_some_and(|session| session.generated.is_empty());
                if screen == Screen::Page(Page::Generator) && empty {
                    self.generate();
                }
            }
        }
    }

    pub fn confirm(&mut self, tx: &mut Tx) {
        if self.busy {
            return;
        }
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        match dialog {
            Dialog::Discard(screen) => self.leave_to(screen, tx),
            Dialog::DeleteEntry(id) => {
                if self.trash_entry(id) {
                    self.tell("Registro na lixeira");
                }
            }
            Dialog::Purge(id) => {
                if self.apply(Vec::new(), &[id]) {
                    self.tell("Registro excluído de vez");
                }
            }
            Dialog::EmptyTrash => {
                let all: Vec<Id> =
                    self.session.iter().flat_map(|session| session.trash()).map(|(id, _)| id).collect();
                if self.apply(Vec::new(), &all) {
                    self.tell("Lixeira vazia");
                }
            }
            Dialog::History(id) => self.clear_history(id),
            Dialog::NewFolder(kind) | Dialog::RenameFolder(_, kind) => self.save_folder(dialog, kind),
            Dialog::DeleteFolder(id, _) => self.delete_folder(id),
            Dialog::Import(plan) => {
                let total = plan.new;
                if self.apply(plan.save, &[]) {
                    let total = format::count(total, "registro importado", "registros importados");
                    self.tell(format!("{total}. O CSV ainda guarda as senhas abertas: apague o arquivo."));
                }
            }
            Dialog::ChangePassword => self.change_password(),
            Dialog::AddKeyFile => self.choose_new_key_file(tx),
            Dialog::RemoveKeyFile => self.remove_key_file(),
            Dialog::Restore { backup, needs_key_file } => self.restore(backup, needs_key_file),
            Dialog::DeleteVault => self.delete_vault(),
            Dialog::MoveTo(_) => {}
        }
    }

    fn set_deleted(&mut self, id: Id, deleted: Option<i64>) -> bool {
        let Some(entry) = self.session.as_ref().and_then(|session| session.entry(&id)) else {
            return false;
        };
        let entry = Entry { deleted, ..entry.clone() };
        self.apply(vec![(id, Item::Entry(entry))], &[])
    }

    pub fn trash_entry(&mut self, id: Id) -> bool {
        self.set_deleted(id, Some(Timestamp::now().as_second()))
    }

    pub fn restore_entry(&mut self, id: Id) {
        if self.set_deleted(id, None) {
            self.tell("Registro restaurado");
        }
    }

    pub fn drop_expired(&mut self) {
        let now = Timestamp::now().as_second();
        let Some(session) = &self.session else { return };
        let due: Vec<Id> = session
            .trash()
            .into_iter()
            .filter(|(_, entry)| entry.days_left(now) == Some(0))
            .map(|(id, _)| id)
            .collect();
        if !due.is_empty() {
            self.apply(Vec::new(), &due);
        }
    }

    fn clear_history(&mut self, id: Id) {
        let Some(entry) = self.session.as_ref().and_then(|session| session.entry(&id)) else {
            return;
        };
        let entry = Entry { history: Vec::new(), ..entry.clone() };
        if self.apply(vec![(id, Item::Entry(entry))], &[]) {
            self.tell("Senhas antigas apagadas");
        }
    }

    fn save_folder(&mut self, dialog: Dialog, kind: Kind) {
        let name = self.form.name.text.trim().to_string();
        let editing = if let Dialog::RenameFolder(id, _) = dialog { Some(id) } else { None };
        let taken = self.session.as_ref().is_some_and(|session| {
            session.folders(kind).any(|(id, known)| Some(*id) != editing && format::fold(known) == format::fold(&name))
        });
        let problem = if name.is_empty() {
            Some("Dê um nome à pasta")
        } else if taken {
            Some("Já existe uma pasta com esse nome")
        } else {
            None
        };
        if let Some(problem) = problem {
            self.dialog = Some(dialog);
            return self.fail(problem);
        }
        match editing.map_or_else(fresh_id, Ok) {
            Ok(id) => {
                self.apply(vec![(id, Item::Folder { name, kind })], &[]);
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    fn delete_folder(&mut self, folder: Id) {
        let Some(session) = &self.session else { return };
        let inside: HashSet<Id> =
            session.entries().filter(|(_, entry)| entry.folder == Some(folder)).map(|(id, _)| *id).collect();
        let moved = session.moved(&inside, None);
        self.apply(moved, &[folder]);
    }

    pub fn move_selected(&mut self, folder: Option<Id>) {
        self.dialog = None;
        let Some(ids) = self.session.as_mut().and_then(|session| session.selected.take()) else {
            return;
        };
        self.move_entries(&ids, folder);
    }

    pub fn move_entries(&mut self, ids: &HashSet<Id>, folder: Option<Id>) {
        let Some(session) = &self.session else { return };
        let moved = session.moved(ids, folder);
        if !moved.is_empty() {
            self.apply(moved, &[]);
        }
    }

    fn change_password(&mut self) {
        let problem = if self.form.new.text != self.form.repeat.text {
            Some("As senhas novas não são iguais")
        } else if self.form.new.text.is_empty() {
            Some("Digite a senha nova")
        } else {
            None
        };
        self.dialog = Some(Dialog::ChangePassword);
        if let Some(problem) = problem {
            return self.fail(problem);
        }
        let Some(session) = &self.session else { return };
        let vault = session.vault.clone();
        let current = Zeroizing::new(self.form.password.text.clone());
        let new = Zeroizing::new(self.form.new.text.clone());
        self.notice = None;
        self.busy = true;
        self.run(
            move || vault.lock().unwrap_or_else(|e| e.into_inner()).change_password(&current, &new),
            |state, result, _| {
                state.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(session) = &mut state.session {
                            session.changed = true;
                        }
                        state.dialog = None;
                        state.form = Default::default();
                        state.tell("Senha do cofre trocada. Os backups antigos ainda abrem com a senha anterior.");
                    }
                    Err(e) => state.fail(e.to_string()),
                }
            },
        );
    }

    fn restore(&mut self, backup: PathBuf, needs_key_file: bool) {
        let password = Zeroizing::new(self.form.password.text.clone());
        let path = self.path.clone();
        let chosen = self.form.key_file.clone();
        let Some(vault) = self.session.as_ref().map(|session| session.vault.clone()) else {
            return;
        };
        self.dialog = Some(Dialog::Restore { backup: backup.clone(), needs_key_file });
        self.notice = None;
        self.busy = true;
        self.run(
            move || {
                let mut vault = vault.lock().unwrap_or_else(|e| e.into_inner());
                let key = match &chosen {
                    Some(path) => Some(keyfile::read(path)?),
                    None => vault.key_file().cloned(),
                };
                let now = Timestamp::now();
                Ok((vault.while_closed(|target| restore(&backup, &password, key.as_ref(), target, now))?, chosen))
            },
            move |state, result: Result<_, Error>, tx| {
                if state.path == path {
                    state.busy = false;
                }
                match result {
                    Ok((kept, chosen)) => {
                        if chosen.is_some() {
                            state.settings.remember(&path).key_file = chosen;
                            state.save_settings();
                        }
                        if state.path == path {
                            state.close_session(tx);
                        }
                        state.tell(match kept {
                            Some(path) => format!(
                                "Backup restaurado. O cofre anterior ficou em {}",
                                format::short_path(&path)
                            ),
                            None => "Backup restaurado".into(),
                        });
                    }
                    Err(e) => state.fail(e.to_string()),
                }
            },
        );
    }

    fn delete_vault(&mut self) {
        if self.form.name.text.trim() != format::vault_name(&self.path) {
            self.dialog = Some(Dialog::DeleteVault);
            return self.fail("O nome digitado é diferente do nome do cofre");
        }
        let Some(vault) = self.session.as_ref().map(|session| session.vault.clone()) else {
            return;
        };
        let path = self.path.clone();
        self.dialog = Some(Dialog::DeleteVault);
        self.notice = None;
        self.busy = true;
        self.run(
            move || {
                let mut vault = vault.lock().unwrap_or_else(|e| e.into_inner());
                vault.while_closed(|path| Ok(fs::remove_file(path)?))
            },
            move |state, result, tx| {
                if state.path == path {
                    state.busy = false;
                }
                if let Err(e) = result {
                    return state.fail(format!("Não foi possível excluir o cofre. {e}"));
                }
                state.settings.vaults.retain(|vault| vault.path != path);
                if state.path == path {
                    state.close_session(tx);
                    state.show(Screen::Vaults);
                }
                state.tell("Cofre excluído. Os backups continuam onde estavam.");
                state.save_settings();
            },
        );
    }

    pub fn choose_csv(&mut self, tx: &mut Tx) {
        // Android gives CSV files another type than the one this filter asks for, and greys them out.
        let filters =
            if self.app_folder.is_some() { vec![] } else { vec![("Senhas em CSV".into(), vec!["csv".into()])] };
        let options = FileDialogOptions { title: "Importar CSV".into(), filters, ..Default::default() };
        self.picking = true;
        tx.pick_file(options, |state: &mut State, result, _| {
            if let Some(file) = state.picked(result) {
                state.read_csv(file);
            }
        });
    }

    pub fn read_csv(&mut self, file: FileHandle) {
        let Some(session) = &self.session else { return };
        let items = session.items.clone();
        self.busy = true;
        self.run(
            move || -> Result<Plan, String> {
                let mut bytes = Zeroizing::new(Vec::new());
                if file.size().is_some_and(|size| size > LARGEST_CSV) {
                    return Err("Este arquivo é grande demais para uma lista de senhas".into());
                }
                let file = file.reader().map_err(|e| format!("Não foi possível ler o arquivo: {e}"))?;
                file.take(LARGEST_CSV).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
                let parsed = import::parse(&bytes, Timestamp::now().as_second()).map_err(|e| e.to_string())?;
                import::plan(parsed, &items).map_err(|e| e.to_string())
            },
            |state, result, _| {
                state.busy = false;
                match result {
                    Ok(plan) if state.session.is_some() => state.ask(Dialog::Import(plan)),
                    Ok(_) => {}
                    Err(e) => state.fail(e),
                }
            },
        );
    }
}

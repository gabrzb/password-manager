use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use rune::{FileDialogOptions, Tx};

use super::state::{BACKUP_CELLS, Session, State};
use crate::core::settings::KnownVault;
use crate::core::vault::backup::Backup;
use crate::core::vault::retention::{Keep, is_due};
use crate::core::vault::{Error, Vault};

const CHECK_EVERY: SignedDuration = SignedDuration::from_mins(1);
const RETRY_AFTER: SignedDuration = SignedDuration::from_hours(1);

fn write(
    vault: Arc<Mutex<Vault>>,
    folder: &PathBuf,
    prune: Option<Keep>,
    progress: impl Fn(usize, usize),
) -> Result<Vec<Backup>, Error> {
    let (snapshot, archive) = {
        let mut vault = vault.lock().unwrap_or_else(PoisonError::into_inner);
        (vault.snapshot()?, vault.archive()?)
    };
    drop(vault);
    let now = Timestamp::now();
    archive.save(&snapshot, folder, now, progress)?;
    // Only the automatic routine deletes old copies; a manual backup never removes files.
    if let Some(keep) = prune {
        archive.prune(folder, now, &TimeZone::system(), keep)?;
    }
    archive.list(folder)
}

impl State {
    pub fn known(&self) -> KnownVault {
        self.settings.known(&self.path).cloned().unwrap_or_default()
    }

    pub fn backup_folder(&self) -> Option<PathBuf> {
        self.known().backup_folder
    }

    pub fn automatic_backup(&self) -> bool {
        let known = self.known();
        known.automatic_backup && known.backup_folder.is_some()
    }

    pub fn set_automatic_backup(&mut self, on: bool, tx: &mut Tx) {
        if on && self.backup_folder().is_none() {
            return self.choose_backup_folder(true, tx);
        }
        self.settings.remember(&self.path).automatic_backup = on;
        self.save_settings();
        if let Some(session) = &mut self.session {
            session.next_backup_check = Timestamp::now();
        }
    }

    pub fn change_backup_hour(&mut self, by: i32) {
        let known = self.settings.remember(&self.path);
        known.backup_hour = (i32::from(known.backup_hour) + by).rem_euclid(24) as i8;
        self.save_settings();
    }

    /// Picking a folder never turns the automatic backup on by itself.
    pub fn choose_backup_folder(&mut self, turn_on: bool, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Onde guardar os backups".into(),
            directory: self.backup_folder(),
            ..Default::default()
        };
        tx.open_folder(options, move |state: &mut State, result, _| match result {
            Ok(Some(folder)) => {
                let known = state.settings.remember(&state.path);
                known.backup_folder = Some(folder);
                known.automatic_backup |= turn_on;
                state.save_settings();
                state.refresh_backups();
            }
            Ok(None) => {}
            Err(e) => state.fail(format!("Não foi possível abrir a janela de pastas: {e}")),
        });
    }

    pub fn refresh_backups(&mut self) {
        let Some(folder) = self.backup_folder() else { return };
        let Some(session) = &self.session else { return };
        let vault = session.vault.clone();
        let owner = Arc::downgrade(&vault);
        self.run(
            move || {
                let archive = vault.lock().unwrap_or_else(PoisonError::into_inner).archive()?;
                drop(vault);
                archive.list(&folder)
            },
            move |state, result, _| {
                let Some(session) = state.same_session(&owner) else { return };
                session.next_backup_check = Timestamp::now();
                match result {
                    Ok(list) => session.backups = Some(list),
                    Err(e) => {
                        session.backups = None;
                        session.next_backup_check = Timestamp::now() + RETRY_AFTER;
                        state.fail(format!("Pasta de backup indisponível. {e}"));
                    }
                }
            },
        );
    }

    /// The session a finished job belongs to, unless it was locked meanwhile.
    pub fn same_session(&mut self, vault: &Weak<Mutex<Vault>>) -> Option<&mut Session> {
        self.session.as_mut().filter(|session| Arc::as_ptr(&session.vault) == vault.as_ptr())
    }

    pub fn back_up(&mut self, automatic: bool) {
        let Some(folder) = self.backup_folder() else { return };
        let prune = automatic.then_some(self.known().backup_keep);
        let Some(session) = &mut self.session else { return };
        if session.backing_up {
            return;
        }
        session.backing_up = true;
        session.changed = false;
        session.backup_run += 1;
        session.backup_shown = 0;
        session.backup_cells = Arc::default();
        let (cells, waker) = (session.backup_cells.clone(), self.jobs.waker.clone());
        let progress = move |done: usize, total: usize| {
            let filled = done * BACKUP_CELLS / total.max(1);
            if cells.swap(filled, Ordering::Relaxed) != filled
                && let Some(waker) = &waker
            {
                waker();
            }
        };
        let vault = session.vault.clone();
        let owner = Arc::downgrade(&vault);
        self.run(
            move || write(vault, &folder, prune, progress),
            move |state, result, tx| {
                if let Some(session) = state.same_session(&owner) {
                    session.backing_up = false;
                    session.backup_shown = BACKUP_CELLS;
                    tx.animated();
                    match &result {
                        Ok(_) => session.next_backup_check = Timestamp::now() + CHECK_EVERY,
                        Err(_) => {
                            session.changed = true;
                            session.next_backup_check = Timestamp::now() + RETRY_AFTER;
                        }
                    }
                }
                match result {
                    Ok(list) => {
                        if let Some(session) = state.same_session(&owner) {
                            session.backups = Some(list);
                        }
                        state.tell("Backup gravado");
                    }
                    Err(e) => {
                        state.quitting = false;
                        state.fail(format!("O backup não foi gravado. {e}"));
                    }
                }
            },
        );
    }

    pub fn follow_backup(&mut self, tx: &mut Tx) -> bool {
        let Some(session) = self.session.as_mut().filter(|session| session.backing_up) else { return false };
        let filled = session.backup_cells.load(Ordering::Relaxed);
        let moved = std::mem::replace(&mut session.backup_shown, filled) != filled;
        if moved {
            tx.animated();
        }
        moved
    }

    pub fn back_up_when_due(&mut self, now: Timestamp) -> bool {
        let automatic = self.automatic_backup();
        let hour = self.known().backup_hour;
        let Some(session) = &mut self.session else { return false };
        if now < session.next_backup_check || session.backing_up {
            return false;
        }
        session.next_backup_check = now + CHECK_EVERY;
        if !automatic {
            return false;
        }
        let Some(backups) = &session.backups else {
            self.refresh_backups();
            return false;
        };
        let last = backups.iter().map(|backup| backup.taken).max();
        let due = is_due(last, &now.to_zoned_datetime(TimeZone::system()), hour).unwrap_or(false);
        if due {
            self.back_up(true);
        }
        due
    }

    /// True when a backup started; the vault's key lives until it ends.
    pub fn back_up_on_close(&mut self) -> bool {
        let (true, Some(folder)) = (self.automatic_backup(), self.backup_folder()) else { return false };
        let Some(session) = &self.session else { return false };
        if !session.changed {
            return session.backing_up;
        }
        let vault = session.vault.clone();
        let prune = Some(self.known().backup_keep);
        self.run(
            move || write(vault, &folder, prune, |_, _| {}).map(drop),
            |state, result, _| match result {
                Ok(()) => state.tell("Backup gravado ao fechar o cofre"),
                Err(e) => {
                    state.quitting = false;
                    state.fail(format!("O backup ao fechar não foi gravado. {e}"));
                }
            },
        );
        true
    }

    /// Whether the app may quit now. Asking a second time always quits.
    pub fn request_quit(&mut self, tx: &mut Tx) -> bool {
        if self.quitting {
            return true;
        }
        self.keep_draft();
        let waiting = self.back_up_on_close();
        if self.session.is_some() {
            self.close_session(tx);
        }
        self.quitting = waiting;
        if waiting {
            self.tell("Gravando o backup antes de fechar");
        }
        !waiting
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::testing::{LIGHT, PASSWORD, TempDir, login, new_id};

    #[test]
    fn a_slow_backup_does_not_hold_the_vault() {
        let dir = TempDir::new();
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[(new_id(), login("A", "one"))], &[]).unwrap();
        let vault = Arc::new(Mutex::new(vault));
        let owner = vault.clone();
        let saved = std::cell::Cell::new(false);
        let list = write(vault, &dir.0, None, |_, _| {
            assert_eq!(Arc::strong_count(&owner), 1);
            owner.try_lock().unwrap().apply(&[(new_id(), login("B", "two"))], &[]).unwrap();
            saved.set(true);
        })
        .unwrap();
        assert!(saved.get());
        assert_eq!(list[0].state, crate::core::vault::backup::State::Intact { entries: 1 });
        assert_eq!(owner.lock().unwrap().items().unwrap().len(), 2);
    }
}

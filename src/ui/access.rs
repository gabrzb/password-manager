use std::path::PathBuf;
use std::time::{Duration, Instant};

use jiff::{SignedDuration, Timestamp};
use rune::{FileDialogOptions, Tx};
use zeroize::Zeroizing;

use super::editor::Editor;
use super::state::{Form, Screen, Session, State, fresh_id};
use crate::core::{crypto, keyfile};
use crate::core::model::{Item, Kind};
use crate::core::vault::{Error, Vault};

/// How long the lock takes to turn before the vault shows.
const TURN: Duration = Duration::from_millis(320);
const FREE_ATTEMPTS: u32 = 3;
const LONGEST_WAIT: u32 = 30;

/// Seconds to wait after this many wrong passwords in a row.
fn wait(failures: u32) -> u32 {
    match failures.checked_sub(FREE_ATTEMPTS) {
        Some(extra) => (1 << extra.min(5)).min(LONGEST_WAIT),
        None => 0,
    }
}

fn vault_filter() -> Vec<(String, Vec<String>)> {
    vec![("Cofre do Lacre".into(), vec!["lacre".into()])]
}

impl State {
    pub fn unlock(&mut self, tx: &mut Tx) {
        if self.busy || self.form.password.text.is_empty() || self.seconds_to_retry() > 0 {
            return;
        }
        let key_file = self.needs_key_file.then(|| self.key_file()).flatten();
        if self.needs_key_file && key_file.is_none() {
            return self.fail(Error::NeedsKeyFile.to_string());
        }
        let password = Zeroizing::new(self.form.password.text.clone());
        let (path, options) = (self.path.clone(), self.default_options());
        self.busy = true;
        self.notice = None;
        let visit = self.visit;
        self.run(
            move || {
                let open = || {
                    let key = key_file.as_deref().map(keyfile::read).transpose()?;
                    Session::load(Vault::open_with(&path, &password, key)?, options)
                };
                (open(), path, key_file)
            },
            move |state, (result, path, key_file), tx| {
                // The user may have left, or the computer locked, meanwhile.
                if state.visit != visit {
                    return;
                }
                state.busy = false;
                if result.is_ok() {
                    state.settings.remember(&path).key_file = key_file;
                }
                match result {
                    Ok(session) if state.still.get() => state.enter(session),
                    Ok(session) => {
                        state.busy = true;
                        state.opening = Some((session, Instant::now() + TURN));
                        tx.animated();
                    }
                    Err(Error::Crypto(crypto::Error::Unopened)) => state.refuse(tx),
                    Err(e) => state.fail(e.to_string()),
                }
            },
        );
        tx.request_poll();
    }

    fn refuse(&mut self, tx: &mut Tx) {
        tx.animated();
        self.failures += 1;
        self.login_failed = true;
        self.form.password.clear();
        self.retry_at = Timestamp::now() + SignedDuration::from_secs(wait(self.failures).into());
        tx.focus("password", false);
    }

    pub fn seconds_to_retry(&self) -> i64 {
        let left = self.retry_at.duration_since(Timestamp::now());
        // A clock set back must not lock the user out for longer than the rule.
        (left.as_millis() as f64 / 1000.0).ceil().clamp(0.0, LONGEST_WAIT.into()) as i64
    }

    pub fn create(&mut self, tx: &mut Tx) {
        if self.busy {
            return;
        }
        let name = self.form.name.text.trim().replace(['/', '\0'], "-");
        if name.is_empty() {
            return self.fail("Dê um nome ao cofre");
        }
        if !crypto::is_strong_master(&self.form.new.text) {
            return self.fail("Senha fraca. Junte quatro ou mais palavras que não combinam entre si");
        }
        if self.form.new.text != self.form.repeat.text {
            return self.fail("As duas senhas não são iguais");
        }
        let documents = std::env::home_dir().map(|home| {
            let documents = home.join("Documentos");
            if documents.is_dir() { documents } else { home }
        });
        let options = FileDialogOptions {
            title: "Onde guardar o cofre".into(),
            directory: documents,
            file_name: Some(format!("{name}.lacre")),
            filters: vault_filter(),
            ..Default::default()
        };
        tx.save_file(options, |state: &mut State, result, _| match result {
            Ok(Some(path)) => state.create_at(path),
            Ok(None) => {}
            Err(e) => state.fail(format!("Não foi possível abrir a janela de arquivos: {e}")),
        });
    }

    pub fn create_at(&mut self, mut path: PathBuf) {
        if path.extension().is_none_or(|extension| extension != "lacre") {
            path.as_mut_os_string().push(".lacre");
        }
        let password = Zeroizing::new(self.form.new.text.clone());
        let (target, options) = (path.clone(), self.default_options());
        self.busy = true;
        self.notice = None;
        let visit = self.visit;
        self.run(
            move || Session::load(Vault::create(&target, &password)?, options),
            move |state, result, tx| {
                if state.visit != visit {
                    if result.is_ok() {
                        state.settings.remember(&path);
                        state.save_settings();
                        state.tell("Cofre criado. Abra com a senha que você escolheu");
                    }
                    return;
                }
                state.busy = false;
                match result {
                    Ok(session) => {
                        state.path = path;
                        state.enter(session);
                        tx.animated();
                    }
                    Err(Error::File(e)) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        state.fail("Já existe um arquivo com esse nome. Escolha outro");
                    }
                    Err(e) => state.fail(e.to_string()),
                }
            },
        );
    }

    pub fn find_vault(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Buscar cofre".into(),
            filters: vault_filter(),
            ..Default::default()
        };
        tx.open_file(options, |state: &mut State, result, tx| match result {
            Ok(Some(path)) => state.choose_vault(&path, tx),
            Ok(None) => {}
            Err(e) => state.fail(format!("Não foi possível abrir a janela de arquivos: {e}")),
        });
    }

    /// Backs up when the user turned that on, then forgets every secret.
    pub fn lock(&mut self, tx: &mut Tx) {
        self.keep_draft();
        self.back_up_on_close();
        self.close_session(tx);
    }

    /// Locks the open vault, or gives up on one still being opened or created.
    pub fn computer_locked(&mut self, tx: &mut Tx) {
        if self.session.is_some() {
            self.lock(tx);
        } else if self.busy {
            self.show(if self.screen == Screen::Create { Screen::Vaults } else { self.screen });
        }
    }

    /// Wayland does not tell a minimized window from one on another desktop: both lock.
    pub fn minimized(&mut self, tx: &mut Tx) {
        if self.settings.lock_on_minimize && (self.session.is_some() || self.busy) {
            self.computer_locked(tx);
            self.tell("Cofre bloqueado ao minimizar");
        }
    }

    /// Unsaved work becomes a separate entry, so a half-typed password never replaces a good one.
    pub fn keep_draft(&mut self) {
        if !self.editor.is_dirty() {
            return;
        }
        let Ok(id) = fresh_id() else { return };
        let draft = self.editor.draft(Timestamp::now().as_second());
        self.apply(vec![(id, Item::Entry(draft))], &[]);
    }

    pub fn close_session(&mut self, tx: &mut Tx) {
        self.remember_page();
        self.session = None;
        self.editor = Editor::default();
        self.form = Form::default();
        self.busy = false;
        tx.clear_secret_clipboard();
        self.show(Screen::Login);
        tx.focus_when_shown("password", false);
    }

    pub fn touch(&mut self) {
        self.last_activity = Timestamp::now();
    }

    fn idle_deadline(&self) -> Option<Timestamp> {
        let minutes = self.settings.lock_after_minutes?;
        Some(self.last_activity + SignedDuration::from_mins(minutes.into()))
    }

    /// Covers a password left on screen. Notes stay, since reading them takes longer.
    fn hide_when_due(&mut self, now: Timestamp, tx: &mut Tx) -> bool {
        let (Some(session), Some(seconds)) = (&mut self.session, self.settings.hide_shown_after_seconds) else {
            return false;
        };
        let note = session.open.and_then(|id| session.entry(&id)).is_none_or(|entry| entry.content.kind() == Kind::Note);
        if !session.shown || note {
            return false;
        }
        let due = session.shown_at + SignedDuration::from_secs(seconds as i64);
        if now < due {
            tx.wake_at_unix(due.as_millisecond() + 1);
            return false;
        }
        session.shown = false;
        tx.animated();
        true
    }

    /// Wall clock on purpose: time asleep counts as idle.
    pub fn tick(&mut self, tx: &mut Tx) -> bool {
        let now = Timestamp::now();
        let mut changed = false;
        if let Some((_, due)) = &self.opening {
            let left = due.saturating_duration_since(Instant::now());
            if left.is_zero() {
                let session = self.opening.take().map(|(session, _)| session);
                session.into_iter().for_each(|session| self.enter(session));
                tx.animated();
                changed = true;
            } else {
                tx.wake_after(left);
            }
        }
        if self.session.is_some() {
            if now < self.last_activity {
                self.last_activity = now;
            }
            if self.idle_deadline().is_some_and(|deadline| now >= deadline) {
                self.lock(tx);
                self.tell("Cofre bloqueado por falta de uso");
                return true;
            }
            changed |= self.hide_when_due(now, tx);
            changed |= self.back_up_when_due(now);
            let second = now + SignedDuration::from_secs(1);
            let next = self.session.as_ref().map_or(now, |session| session.next_backup_check).max(second);
            let counting = self.session.as_ref().is_some_and(|session| {
                session.open.and_then(|id| session.entry(&id)).is_some_and(|entry| entry.content.totp().is_some())
            });
            let next = if counting { second } else { next };
            changed |= counting;
            tx.wake_at_unix(self.idle_deadline().map_or(next, |deadline| deadline.min(next)).as_millisecond());
        }
        if self.screen == Screen::Login && self.seconds_to_retry() > 0 {
            tx.wake_after(Duration::from_millis(250));
            changed = true;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_grows_only_after_a_few_mistakes_and_has_a_ceiling() {
        let waits: Vec<_> = (0..10).map(wait).collect();
        assert_eq!(waits, [0, 0, 0, 1, 2, 4, 8, 16, 30, 30]);
        assert_eq!(wait(u32::MAX), 30);
    }
}

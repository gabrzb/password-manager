use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError};

use rune::{FileDialogOptions, Tx};
use zeroize::Zeroizing;

use super::dialog::Dialog;
use super::format;
use super::state::State;
use crate::core::crypto::Key;
use crate::core::keyfile;
use crate::core::vault::{Error, Vault};

impl State {
    /// The file chosen on this screen, or the one that opened the vault last time.
    pub fn key_file(&self) -> Option<PathBuf> {
        self.form.key_file.clone().or_else(|| self.known().key_file)
    }

    pub fn choose_key_file(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions { title: "Escolher o arquivo-chave".into(), ..Default::default() };
        tx.open_file(options, |state: &mut State, result, _| match result {
            Ok(Some(path)) => {
                state.form.key_file = Some(path);
                state.notice = None;
            }
            Ok(None) => {}
            Err(e) => state.fail(format!("Não foi possível abrir a janela de arquivos: {e}")),
        });
    }

    pub fn choose_new_key_file(&mut self, tx: &mut Tx) {
        self.dialog = Some(Dialog::AddKeyFile);
        if self.form.password.text.is_empty() {
            return self.fail("Digite a senha atual");
        }
        self.notice = None;
        let options = FileDialogOptions {
            title: "Onde guardar o arquivo-chave".into(),
            file_name: Some(format!("{}.key", format::vault_name(&self.path))),
            ..Default::default()
        };
        tx.save_file(options, |state: &mut State, result, _| match result {
            Ok(Some(path)) => state.add_key_file(path),
            Ok(None) => {}
            Err(e) => state.fail(format!("Não foi possível abrir a janela de arquivos: {e}")),
        });
    }

    pub fn add_key_file(&mut self, file: PathBuf) {
        let kept = file.clone();
        let path = self.path.clone();
        self.change_key_file(Some(kept), move |vault, password| {
            let key = Key::random()?;
            keyfile::write(&file, &key)?;
            vault.set_key_file(password, Some(key)).inspect_err(|_| {
                // Kept unless the vault surely does without it: losing it would lose the vault.
                if matches!(Vault::needs_key_file(&path), Ok(false)) {
                    let _ = fs::remove_file(&file);
                }
            })
        });
    }

    pub fn remove_key_file(&mut self) {
        self.dialog = Some(Dialog::RemoveKeyFile);
        self.change_key_file(None, |vault, password| vault.set_key_file(password, None));
    }

    fn change_key_file(
        &mut self,
        file: Option<PathBuf>,
        change: impl FnOnce(&mut Vault, &str) -> Result<(), Error> + Send + 'static,
    ) {
        let Some(session) = &self.session else { return };
        let vault = session.vault.clone();
        let owner = Arc::downgrade(&vault);
        let path = self.path.clone();
        let password = Zeroizing::new(self.form.password.text.clone());
        self.notice = None;
        self.busy = true;
        self.run(
            move || change(&mut vault.lock().unwrap_or_else(PoisonError::into_inner), &password),
            move |state, result, _| {
                let on = file.is_some();
                if result.is_ok() {
                    state.settings.remember(&path).key_file = file;
                    state.save_settings();
                }
                // The vault may have been locked meanwhile; its login screen must ask for the right things.
                let Some(session) = state.same_session(&owner) else {
                    state.refresh_login();
                    return;
                };
                if result.is_ok() {
                    session.has_key_file = on;
                    session.changed = true;
                }
                state.busy = false;
                match result {
                    Ok(()) => {
                        state.dialog = None;
                        state.form = Default::default();
                        state.tell(if on {
                            "Arquivo-chave ligado. Faça agora uma cópia dele em outro lugar seguro."
                        } else {
                            "O cofre voltou a abrir só com a senha."
                        });
                    }
                    Err(e) => state.fail(e.to_string()),
                }
            },
        );
    }
}

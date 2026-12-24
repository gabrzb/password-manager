//! Vaults on Android, where the file windows give the contents of a file but never its path.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;

use jiff::Timestamp;
use rune::{FileDialogOptions, FileHandle, Tx};
use zeroize::Zeroizing;

use super::format;
use super::state::{State, fresh_id};
use crate::core::vault::backup::file_name;
use crate::core::vault::partial::PartialFile;
use crate::core::vault::{Error, Vault};

/// The only folder where the app can open files by path.
#[cfg(target_os = "android")]
pub fn app_folder() -> Option<PathBuf> {
    rune::android::files_dir()
}

#[cfg(not(target_os = "android"))]
pub fn app_folder() -> Option<PathBuf> {
    None
}

impl State {
    pub fn picked(&mut self, result: Result<Option<FileHandle>, impl Display>) -> Option<FileHandle> {
        self.picking = false;
        result.unwrap_or_else(|e| {
            self.fail(format!("Não foi possível abrir a janela de arquivos: {e}"));
            None
        })
    }

    pub fn pick_vault(&mut self, folder: PathBuf, tx: &mut Tx) {
        let options = FileDialogOptions { title: "Buscar cofre".into(), ..Default::default() };
        self.picking = true;
        tx.pick_file(options, |state: &mut State, result, _| {
            if let Some(file) = state.picked(result) {
                state.bring_vault(file, folder);
            }
        });
    }

    pub fn bring_vault(&mut self, file: FileHandle, folder: PathBuf) {
        let name = PathBuf::from(file.name()).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let target = folder.join(format!("{}.keepo", if name.is_empty() { "Cofre" } else { &name }));
        if target.exists() {
            return self.fail(format!("Já existe um cofre chamado {name} neste aparelho"));
        }
        let visit = self.visit;
        self.run(
            move || -> Result<PathBuf, Error> {
                let partial = PartialFile::create(&target)?;
                fs::write(partial.path(), file.read_bytes()?)?;
                Vault::needs_key_file(partial.path())?;
                partial.finish()?;
                Ok(target)
            },
            move |state, result, tx| match result {
                Ok(path) if state.visit == visit => state.choose_vault(&path, tx),
                Ok(path) => {
                    state.settings.remember(&path);
                    state.save_settings();
                }
                Err(e) => state.fail(e.to_string()),
            },
        );
    }

    pub fn pick_key_file(&mut self, folder: PathBuf, tx: &mut Tx) {
        let options = FileDialogOptions { title: "Escolher o arquivo-chave".into(), ..Default::default() };
        self.picking = true;
        tx.pick_file(options, move |state: &mut State, result, _| {
            if let Some(file) = state.picked(result) {
                state.bring_key_file(file, folder);
            }
        });
    }

    fn bring_key_file(&mut self, file: FileHandle, folder: PathBuf) {
        self.run(
            move || -> Result<PathBuf, Error> {
                let id = fresh_id()?;
                let folder = folder.join("keys").join(format::hex(&id));
                fs::create_dir_all(&folder)?;
                let target = folder.join(PathBuf::from(file.name()).file_name().unwrap_or("chave".as_ref()));
                let partial = PartialFile::create(&target)?;
                fs::write(partial.path(), &*Zeroizing::new(file.read_bytes()?))?;
                crate::core::keyfile::read(partial.path())?;
                partial.finish()?;
                Ok(target)
            },
            |state, result, _| match result {
                Ok(path) => {
                    state.form.key_file = Some(path);
                    state.notice = None;
                }
                Err(e) => state.fail(e.to_string()),
            },
        );
    }

    /// The vault lives in a folder that goes away with the app: this is how a copy gets out.
    pub fn choose_copy_place(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Onde guardar a cópia".into(),
            file_name: Some(file_name(&self.path, Timestamp::now(), "")),
            ..Default::default()
        };
        self.picking = true;
        tx.pick_save_file(options, |state: &mut State, result, _| {
            if let Some(file) = state.picked(result) {
                state.save_copy(file);
            }
        });
    }

    pub fn save_copy(&mut self, file: FileHandle) {
        let Some(session) = &mut self.session else {
            return self.fail("O cofre foi bloqueado antes de gravar a cópia. Abra o cofre e tente de novo.");
        };
        if session.backing_up {
            return;
        }
        session.backing_up = true;
        let vault = session.vault.clone();
        let owner = std::sync::Arc::downgrade(&vault);
        self.run(
            move || -> Result<(), Error> {
                let snapshot = vault.lock().unwrap_or_else(|e| e.into_inner()).snapshot()?;
                file.write_bytes(snapshot.bytes())?;
                if file.read_bytes()? == snapshot.bytes() { Ok(()) } else { Err(Error::BadCopy) }
            },
            move |state, result, _| {
                if let Some(session) = state.same_session(&owner) {
                    session.backing_up = false;
                }
                match result {
                    Ok(()) => state.tell("Cópia gravada"),
                    Err(e) => state.fail(format!("A cópia não foi gravada. {e}")),
                }
            },
        );
    }
}

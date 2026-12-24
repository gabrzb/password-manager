use std::path::{Path, PathBuf};
use std::{fs, io};

use jiff::Timestamp;

use super::backup::file_name;
use super::partial::PartialFile;
use crate::core::crypto::Key;
use super::{Error, Meta, check_integrity, connect_read_only, read_items};

/// Replaces the vault at `target`, which must not be open. Returns where the previous file was kept.
pub fn restore(
    backup: &Path,
    password: &str,
    key_file: Option<&Key>,
    target: &Path,
    now: Timestamp,
) -> Result<Option<PathBuf>, Error> {
    let partial = PartialFile::copy_of(backup, target)?;
    let copy = connect_read_only(partial.path())?;
    let meta = Meta::read(&copy)?;
    // An unreadable vault is exactly what a backup must be able to replace.
    if connect_read_only(target).and_then(|c| Meta::read(&c)).is_ok_and(|m| m.vault_id != meta.vault_id) {
        return Err(Error::OtherVault);
    }
    let key = meta.unlock(password, key_file)?;
    check_integrity(&copy)?;
    read_items(&copy, &key)?;
    drop(copy);

    let previous = keep_previous(target, now)?;
    partial.finish()?;
    Ok(previous)
}

fn keep_previous(target: &Path, now: Timestamp) -> Result<Option<PathBuf>, Error> {
    if !target.exists() {
        return Ok(None);
    }
    let previous = target.with_file_name(file_name(target, now, "-before-restore"));
    if previous.exists() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists).into());
    }
    PartialFile::copy_of(target, &previous)?.finish()?;
    // A crash leftover belongs to the old file: SQLite would apply it to the restored one.
    match fs::rename(journal(target), journal(&previous)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(Some(previous)),
    }
}

fn journal(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push("-journal");
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::crypto;
    use crate::core::testing::{LIGHT, OTHER, PASSWORD, TempDir, login, new_id};
    use crate::core::vault::Vault;

    const NOW: Timestamp = Timestamp::constant(1_798_000_000, 0);

    fn backed_up(dir: &TempDir) -> (Vault, PathBuf) {
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[(new_id(), login("A", "one"))], &[]).unwrap();
        let backup = vault.back_up(&dir.0, NOW).unwrap();
        (vault, backup)
    }

    fn files(dir: &TempDir) -> usize {
        fs::read_dir(&dir.0).unwrap().count()
    }

    #[test]
    fn restores_and_keeps_the_previous_vault() {
        let dir = TempDir::new();
        let (mut vault, backup) = backed_up(&dir);
        let saved = vault.items().unwrap();
        vault.apply(&[(new_id(), login("B", "two"))], &[saved[0].0]).unwrap();
        let newer = vault.items().unwrap();

        let previous = vault.while_closed(|path| restore(&backup, PASSWORD, None, path, NOW)).unwrap().unwrap();
        assert!(Vault::open(&dir.vault(), PASSWORD).unwrap().items().unwrap() == saved);
        assert!(Vault::open(&previous, PASSWORD).unwrap().items().unwrap() == newer);
        assert!(matches!(vault.apply(&[], &[]), Err(Error::ChangedOutside)));
        assert_eq!(files(&dir), 3);
    }

    #[test]
    fn an_old_backup_needs_its_own_password() {
        let dir = TempDir::new();
        let (mut vault, backup) = backed_up(&dir);
        vault.change_password_with(PASSWORD, OTHER, LIGHT).unwrap();
        drop(vault);
        let before = fs::read(dir.vault()).unwrap();
        assert!(matches!(
            restore(&backup, OTHER, None, &dir.vault(), NOW),
            Err(Error::Crypto(crypto::Error::Unopened))
        ));
        assert!(fs::read(dir.vault()).unwrap() == before);
        restore(&backup, PASSWORD, None, &dir.vault(), NOW).unwrap();
        assert!(Vault::open(&dir.vault(), PASSWORD).is_ok());
    }

    #[test]
    fn a_bad_backup_changes_nothing() {
        let (dir, elsewhere) = (TempDir::new(), TempDir::new());
        let (_vault, backup) = backed_up(&dir);
        let (_other, foreign) = backed_up(&elsewhere);
        let before = fs::read(dir.vault()).unwrap();
        let bytes = fs::read(&backup).unwrap();

        assert!(matches!(restore(&foreign, PASSWORD, None, &dir.vault(), NOW), Err(Error::OtherVault)));
        for len in [0, 100, 4096, bytes.len() / 2, bytes.len() - 1] {
            fs::write(&backup, &bytes[..len]).unwrap();
            assert!(restore(&backup, PASSWORD, None, &dir.vault(), NOW).is_err(), "cut at {len}");
        }
        fs::write(&backup, &bytes).unwrap();
        rusqlite::Connection::open(&backup).unwrap()
            .execute_batch("UPDATE items SET data = zeroblob(300)").unwrap();
        assert!(restore(&backup, PASSWORD, None, &dir.vault(), NOW).is_err());

        assert!(fs::read(dir.vault()).unwrap() == before);
        assert_eq!(files(&dir), 2);
    }

    #[test]
    fn replaces_a_missing_or_corrupt_vault_and_its_stale_journal() {
        let dir = TempDir::new();
        let (vault, backup) = backed_up(&dir);
        drop(vault);
        fs::write(dir.vault(), "junk").unwrap();
        fs::write(journal(&dir.vault()), "stale").unwrap();
        let previous = restore(&backup, PASSWORD, None, &dir.vault(), NOW).unwrap().unwrap();
        assert_eq!(fs::read(&previous).unwrap(), b"junk");
        assert_eq!(fs::read(journal(&previous)).unwrap(), b"stale");
        assert!(!journal(&dir.vault()).exists());

        fs::remove_file(dir.vault()).unwrap();
        assert_eq!(restore(&backup, PASSWORD, None, &dir.vault(), NOW).unwrap(), None);
        assert!(Vault::open(&dir.vault(), PASSWORD).is_ok());
    }

    #[test]
    fn the_kept_vault_is_not_listed_as_a_backup() {
        let dir = TempDir::new();
        let (vault, backup) = backed_up(&dir);
        drop(vault);
        restore(&backup, PASSWORD, None, &dir.vault(), NOW).unwrap();
        let vault = Vault::open(&dir.vault(), PASSWORD).unwrap();
        assert_eq!(vault.archive().unwrap().list(&dir.0).unwrap().len(), 1);
    }
}

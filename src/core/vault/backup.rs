use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::{fs, io};

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::Timestamp;

use super::partial::PartialFile;
use super::retention::Keep;
use super::{Error, Meta, Vault, check_integrity, connect_read_only, read_items, read_items_with, retention};
use crate::core::model::Item;

const STAMP: &str = "%Y%m%dT%H%M%SZ";

#[derive(Debug, PartialEq)]
pub struct Backup {
    pub path: PathBuf,
    pub taken: Timestamp,
    pub state: State,
}

#[derive(Debug, PartialEq)]
pub enum State {
    Intact { entries: usize },
    /// Made before a password change: only its own password can verify it.
    OtherPassword,
    Corrupt,
}

impl Vault {
    /// The copy only gets its final name after being reopened and fully decrypted.
    pub fn back_up(&self, folder: &Path, now: Timestamp) -> Result<PathBuf, Error> {
        self.back_up_with(folder, now, |_, _| {})
    }

    /// `progress` receives the items of the copy checked so far and their total.
    pub fn back_up_with(
        &self,
        folder: &Path,
        now: Timestamp,
        progress: impl Fn(usize, usize),
    ) -> Result<PathBuf, Error> {
        self.fingerprint.check(&self.path)?;
        let target = folder.join(file_name(&self.path, now, ""));
        if target.exists() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists).into());
        }
        let partial = PartialFile::create(&target)?;
        let destination = partial.path().to_str().ok_or(io::Error::from(io::ErrorKind::InvalidFilename))?;
        self.connection.execute("VACUUM INTO ?1", [destination])?;

        let copy = connect_read_only(partial.path())?;
        check_integrity(&copy)?;
        let items = self.items()?;
        let matches = Meta::read(&copy)? == Meta::read(&self.connection)?
            && read_items_with(&copy, &self.key, |done| progress(done, items.len()))? == items;
        if !matches {
            return Err(Error::BadCopy);
        }
        drop(copy);
        partial.finish()?;
        Ok(target)
    }

    /// Newest first. Backups of other vaults in the same folder are left out.
    pub fn backups(&self, folder: &Path) -> Result<Vec<Backup>, Error> {
        let own = Meta::read(&self.connection)?;
        let mut backups = Vec::new();
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            let Some((stem, taken)) = parse_name(&path) else { continue };
            let state = match connect_read_only(&path).and_then(|c| Ok((Meta::read(&c)?, c))) {
                Ok((meta, _)) if meta.vault_id != own.vault_id => continue,
                Ok((meta, copy)) => self.state_of(&meta == &own, &copy),
                Err(_) if self.path.file_stem() == Some(OsStr::new(&stem)) => State::Corrupt,
                Err(_) => continue,
            };
            backups.push(Backup { path, taken, state });
        }
        backups.sort_by(|a, b| b.taken.cmp(&a.taken));
        Ok(backups)
    }

    fn state_of(&self, same_key: bool, copy: &rusqlite::Connection) -> State {
        if check_integrity(copy).is_err() {
            return State::Corrupt;
        }
        if !same_key {
            return State::OtherPassword;
        }
        match read_items(copy, &self.key) {
            Ok(items) => State::Intact {
                entries: items.iter().filter(|(_, i)| matches!(i, Item::Entry(entry) if entry.deleted.is_none())).count(),
            },
            Err(_) => State::Corrupt,
        }
    }

    /// Corrupt backups are never deleted and never count as a kept copy.
    pub fn prune_backups(&self, folder: &Path, now: Timestamp, zone: &TimeZone, keep: Keep) -> Result<(), Error> {
        let mut backups = self.backups(folder)?;
        backups.retain(|b| b.state != State::Corrupt);
        let taken: Vec<_> = backups.iter().map(|b| b.taken).collect();
        let expired = retention::expired(&taken, now, zone, keep);
        for backup in backups.iter().filter(|b| expired.contains(&b.taken)) {
            fs::remove_file(&backup.path)?;
        }
        Ok(())
    }
}

pub(super) fn file_name(vault: &Path, at: Timestamp, suffix: &str) -> String {
    let stem = vault.file_stem().unwrap_or_default().to_string_lossy();
    format!("{stem}-{}{suffix}.lacre", at.strftime(STAMP))
}

fn parse_name(path: &Path) -> Option<(String, Timestamp)> {
    let name = path.file_name()?.to_str()?;
    let (stem, stamp) = name.strip_suffix(".lacre")?.rsplit_once('-')?;
    if stem.starts_with('.') {
        return None;
    }
    let taken = DateTime::strptime(STAMP, stamp).ok()?.to_zoned_datetime(TimeZone::UTC).ok()?;
    Some((stem.into(), taken.timestamp()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::testing::{LIGHT, OTHER, PASSWORD, TempDir, login, new_id};

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(1_798_000_000 + second).unwrap()
    }

    fn vault(dir: &TempDir) -> Vault {
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[(new_id(), login("A", "one")), (new_id(), login("B", "two"))], &[]).unwrap();
        vault
    }

    fn states(vault: &Vault, dir: &TempDir) -> Vec<State> {
        vault.backups(&dir.0).unwrap().into_iter().map(|b| b.state).collect()
    }

    #[test]
    fn a_backup_opens_on_its_own() {
        let dir = TempDir::new();
        let vault = vault(&dir);
        let path = vault.back_up(&dir.0, at(0)).unwrap();
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::MetadataExt::mode(&fs::metadata(&path).unwrap()) & 0o777, 0o600);
        assert!(Vault::open(&path, PASSWORD).unwrap().items().unwrap() == vault.items().unwrap());
        assert_eq!(vault.backups(&dir.0).unwrap(), [Backup { path, taken: at(0), state: State::Intact { entries: 2 } }]);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    }

    #[test]
    fn never_overwrites_a_backup() {
        let dir = TempDir::new();
        let vault = vault(&dir);
        vault.back_up(&dir.0, at(0)).unwrap();
        assert!(matches!(vault.back_up(&dir.0, at(0)), Err(Error::File(_))));
        assert!(matches!(vault.back_up(&dir.0.join("missing"), at(0)), Err(Error::File(_))));
    }

    #[test]
    fn spots_truncated_altered_and_old_password_backups() {
        let dir = TempDir::new();
        let mut vault = vault(&dir);
        let old = vault.back_up(&dir.0, at(0)).unwrap();
        vault.change_password_with(PASSWORD, OTHER, LIGHT).unwrap();
        let altered = vault.back_up(&dir.0, at(1)).unwrap();
        rusqlite::Connection::open(&altered).unwrap()
            .execute_batch("UPDATE items SET data = zeroblob(300)").unwrap();
        let truncated = vault.back_up(&dir.0, at(2)).unwrap();
        let bytes = fs::read(&truncated).unwrap();
        for len in [0, 10, 100, 4096, bytes.len() / 2, bytes.len() - 1] {
            fs::write(&truncated, &bytes[..len]).unwrap();
            assert_eq!(states(&vault, &dir), [State::Corrupt, State::Corrupt, State::OtherPassword], "cut at {len}");
        }
        assert!(Vault::open(&old, PASSWORD).is_ok());
    }

    #[test]
    fn ignores_other_vaults_in_the_same_folder() {
        let (dir, elsewhere) = (TempDir::new(), TempDir::new());
        let (mine, other) = (vault(&dir), vault(&elsewhere));
        other.back_up(&dir.0, at(0)).unwrap();
        fs::write(dir.0.join("work-20261222T120000Z.lacre"), "junk").unwrap();
        assert!(states(&mine, &dir).is_empty());
    }

    #[test]
    fn pruning_spares_corrupt_files_and_other_vaults() {
        let (dir, elsewhere) = (TempDir::new(), TempDir::new());
        let (mine, other) = (vault(&dir), vault(&elsewhere));
        let hour = 3600;
        for h in [0, 1, 2] {
            mine.back_up(&dir.0, at(h * hour)).unwrap();
        }
        let foreign = other.back_up(&dir.0, at(1)).unwrap();
        let corrupt = mine.back_up(&dir.0, at(3 * hour)).unwrap();
        fs::write(&corrupt, "junk").unwrap();
        mine.prune_backups(&dir.0, at(100 * 24 * hour), &TimeZone::UTC, Keep::Year).unwrap();
        let left: Vec<_> = mine.backups(&dir.0).unwrap().into_iter().map(|b| b.taken).collect();
        assert_eq!(left, [at(3 * hour), at(2 * hour)]);
        assert!(foreign.exists() && corrupt.exists() && dir.vault().exists());
    }
}

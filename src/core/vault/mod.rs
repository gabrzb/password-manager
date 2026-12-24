pub mod backup;
pub(crate) mod partial;
pub mod restore;
pub mod retention;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fmt, io};

use rusqlite::{Connection, ErrorCode, OpenFlags, Transaction, TransactionBehavior, params};

use crate::core::crypto::{self, Cost, Key, SALT_LEN};
use crate::core::model::{Id, Item};

/// "Lacr" in ASCII.
const APPLICATION_ID: i32 = 0x4C61_6372;
const FORMAT: i32 = 1;
/// The same file, opened with a key file besides the password.
const FORMAT_WITH_KEY_FILE: i32 = 2;

#[derive(Debug)]
pub enum Error {
    Crypto(crypto::Error),
    Sqlite(rusqlite::Error),
    File(io::Error),
    WeakPassword,
    NotAVault,
    NewerFormat,
    ChangedOutside,
    OtherVault,
    BadCopy,
    NeedsKeyFile,
    KeyFileUnavailable(io::Error),
    NotAKeyFile,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Crypto(e) => e.fmt(f),
            Error::Sqlite(e) => write!(f, "Falha no arquivo do cofre: {e}"),
            Error::File(e) => write!(f, "Não foi possível usar o arquivo: {e}"),
            Error::WeakPassword => f.write_str("Senha fraca. Use mais palavras ou caracteres"),
            Error::NotAVault => f.write_str("Este arquivo não é um cofre do Lacre"),
            Error::NewerFormat => f.write_str("Este cofre foi criado por uma versão mais nova do Lacre"),
            Error::ChangedOutside => f.write_str("O arquivo mudou fora do Lacre. Abra o cofre de novo"),
            Error::OtherVault => f.write_str("Este backup é de outro cofre"),
            Error::BadCopy => f.write_str("A cópia saiu diferente do cofre e foi descartada"),
            Error::NeedsKeyFile => f.write_str("Este cofre também pede o arquivo-chave. Escolha o arquivo"),
            Error::KeyFileUnavailable(e) => write!(f, "Arquivo-chave indisponível. Conecte o pendrive ou escolha o arquivo: {e}"),
            Error::NotAKeyFile => f.write_str("Este arquivo não é um arquivo-chave do Lacre ou está danificado"),
        }
    }
}

impl std::error::Error for Error {}

impl From<crypto::Error> for Error {
    fn from(e: crypto::Error) -> Self {
        Error::Crypto(e)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        match e.sqlite_error_code() {
            Some(ErrorCode::NotADatabase) => Error::NotAVault,
            _ => Error::Sqlite(e),
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::File(e)
    }
}

#[derive(PartialEq)]
struct Fingerprint {
    /// Device and inode, or the creation time on Windows.
    identity: (u64, u64),
    size: u64,
    modified: SystemTime,
}

impl Fingerprint {
    fn of(path: &Path) -> io::Result<Self> {
        let m = fs::metadata(path)?;
        #[cfg(unix)]
        let identity = (std::os::unix::fs::MetadataExt::dev(&m), std::os::unix::fs::MetadataExt::ino(&m));
        #[cfg(windows)]
        let identity = (std::os::windows::fs::MetadataExt::creation_time(&m), 0);
        Ok(Fingerprint { identity, size: m.len(), modified: m.modified()? })
    }

    fn check(&self, path: &Path) -> Result<(), Error> {
        match Self::of(path) {
            Ok(current) if current == *self => Ok(()),
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Err(Error::ChangedOutside),
        }
    }
}

pub struct Vault {
    connection: Connection,
    key: Key,
    key_file: Option<Key>,
    path: PathBuf,
    fingerprint: Fingerprint,
}

impl Vault {
    /// Fails if the file already exists.
    pub fn create(path: &Path, password: &str) -> Result<Self, Error> {
        Self::create_with(path, password, Cost::DEFAULT)
    }

    pub(crate) fn create_with(path: &Path, password: &str, cost: Cost) -> Result<Self, Error> {
        if !crypto::is_strong_master(password) {
            return Err(Error::WeakPassword);
        }
        partial::create_private(path)?;
        Self::initialize(path, password, cost).inspect_err(|_| {
            let _ = fs::remove_file(path);
        })
    }

    fn initialize(path: &Path, password: &str, cost: Cost) -> Result<Self, Error> {
        let mut connection = connect(path)?;
        let key = Key::random()?;
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
        tx.execute_batch(
            "CREATE TABLE meta (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 vault_id BLOB NOT NULL,
                 salt BLOB NOT NULL,
                 memory_kib INTEGER NOT NULL,
                 passes INTEGER NOT NULL,
                 lanes INTEGER NOT NULL,
                 key BLOB NOT NULL
             ) STRICT;
             CREATE TABLE items (id BLOB PRIMARY KEY, data BLOB NOT NULL) STRICT, WITHOUT ROWID;",
        )?;
        store_key(&tx, &crypto::random_bytes()?, &key, password, None, cost)?;
        tx.commit()?;
        Ok(Vault { connection, key, key_file: None, fingerprint: Fingerprint::of(path)?, path: path.into() })
    }

    /// Reads only the header, so it needs no password.
    pub fn needs_key_file(path: &Path) -> Result<bool, Error> {
        Ok(Meta::read(&connect_read_only(path)?)?.needs_key_file)
    }

    pub fn open(path: &Path, password: &str) -> Result<Self, Error> {
        Self::open_with(path, password, None)
    }

    pub fn open_with(path: &Path, password: &str, key_file: Option<Key>) -> Result<Self, Error> {
        // Taken before reading, so a change during opening is caught by the first write.
        let fingerprint = Fingerprint::of(path)?;
        let connection = connect(path)?;
        let meta = Meta::read(&connection)?;
        let key = meta.unlock(password, key_file.as_ref())?;
        let key_file = key_file.filter(|_| meta.needs_key_file);
        Ok(Vault { connection, key, key_file, path: path.into(), fingerprint })
    }

    pub fn key_file(&self) -> Option<&Key> {
        self.key_file.as_ref()
    }

    /// Fails if any item was tampered with, rather than hiding it.
    pub fn items(&self) -> Result<Vec<(Id, Item)>, Error> {
        read_items(&self.connection, &self.key)
    }

    /// Saves and deletes in a single transaction.
    pub fn apply(&mut self, save: &[(Id, Item)], delete: &[Id]) -> Result<(), Error> {
        let tx = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        self.fingerprint.check(&self.path)?;
        for (id, item) in save {
            let data = crypto::encrypt(&self.key, &item_context(id), &item.to_bytes())?;
            tx.execute("INSERT OR REPLACE INTO items (id, data) VALUES (?1, ?2)", params![id, data])?;
        }
        for id in delete {
            tx.execute("DELETE FROM items WHERE id = ?1", [id])?;
        }
        tx.commit()?;
        self.fingerprint = Fingerprint::of(&self.path)?;
        Ok(())
    }

    /// Also replaces the data key, so the old password plus an old copy cannot open the new file.
    pub fn change_password(&mut self, current: &str, new: &str) -> Result<(), Error> {
        self.change_password_with(current, new, Cost::DEFAULT)
    }

    fn change_password_with(&mut self, current: &str, new: &str, cost: Cost) -> Result<(), Error> {
        if !crypto::is_strong_master(new) {
            return Err(Error::WeakPassword);
        }
        self.rekey(current, new, self.key_file.clone(), cost)
    }

    /// From now on the vault asks for `key_file` besides the password, or for the password alone.
    pub fn set_key_file(&mut self, password: &str, key_file: Option<Key>) -> Result<(), Error> {
        self.rekey(password, password, key_file, Meta::read(&self.connection)?.cost)
    }

    fn rekey(&mut self, current: &str, new: &str, key_file: Option<Key>, cost: Cost) -> Result<(), Error> {
        let meta = Meta::read(&self.connection)?;
        meta.unlock(current, self.key_file.as_ref())?;
        let key = Key::random()?;
        let items = self.items()?;
        let tx = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        self.fingerprint.check(&self.path)?;
        for (id, item) in &items {
            let data = crypto::encrypt(&key, &item_context(id), &item.to_bytes())?;
            tx.execute("UPDATE items SET data = ?2 WHERE id = ?1", params![id, data])?;
        }
        store_key(&tx, &meta.vault_id, &key, new, key_file.as_ref(), cost)?;
        tx.commit()?;
        self.key = key;
        self.key_file = key_file;
        self.fingerprint = Fingerprint::of(&self.path)?;
        Ok(())
    }
}

fn connect(path: &Path) -> Result<Connection, Error> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    // No WAL: synced folders need the vault in a single file.
    connection.execute_batch(
        "PRAGMA trusted_schema = OFF; PRAGMA secure_delete = ON; PRAGMA synchronous = EXTRA;",
    )?;
    Ok(connection)
}

fn connect_read_only(path: &Path) -> Result<Connection, Error> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags)?;
    connection.execute_batch("PRAGMA trusted_schema = OFF;")?;
    Ok(connection)
}

fn check_integrity(connection: &Connection) -> Result<(), Error> {
    let result: String = connection.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if result == "ok" { Ok(()) } else { Err(Error::BadCopy) }
}

/// The unencrypted header. Two files with equal headers share the same data key.
#[derive(PartialEq)]
struct Meta {
    needs_key_file: bool,
    vault_id: Id,
    salt: [u8; SALT_LEN],
    cost: Cost,
    key: Vec<u8>,
}

impl Meta {
    fn read(connection: &Connection) -> Result<Self, Error> {
        let application_id: i32 = connection.pragma_query_value(None, "application_id", |r| r.get(0))?;
        if application_id != APPLICATION_ID {
            return Err(Error::NotAVault);
        }
        let format: i32 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let needs_key_file = match format {
            FORMAT => false,
            FORMAT_WITH_KEY_FILE => true,
            _ => return Err(Error::NewerFormat),
        };
        let sql = "SELECT vault_id, salt, memory_kib, passes, lanes, key FROM meta";
        Ok(connection.query_row(sql, [], |r| {
            Ok(Meta {
                needs_key_file,
                vault_id: r.get(0)?,
                salt: r.get(1)?,
                cost: Cost { memory_kib: r.get(2)?, passes: r.get(3)?, lanes: r.get(4)? },
                key: r.get(5)?,
            })
        })?)
    }

    fn unlock(&self, password: &str, key_file: Option<&Key>) -> Result<Key, Error> {
        let key_file = key_file.filter(|_| self.needs_key_file);
        if self.needs_key_file && key_file.is_none() {
            return Err(Error::NeedsKeyFile);
        }
        let master = crypto::derive_key(password, &self.salt, self.cost, key_file)?;
        Ok(Key::from_slice(&crypto::decrypt(&master, &key_context(&self.vault_id), &self.key)?)?)
    }
}

fn store_key(
    tx: &Transaction,
    vault_id: &Id,
    key: &Key,
    password: &str,
    key_file: Option<&Key>,
    cost: Cost,
) -> Result<(), Error> {
    let salt: [u8; SALT_LEN] = crypto::random_bytes()?;
    let master = crypto::derive_key(password, &salt, cost, key_file)?;
    tx.pragma_update(None, "user_version", if key_file.is_some() { FORMAT_WITH_KEY_FILE } else { FORMAT })?;
    let sealed = crypto::encrypt(&master, &key_context(vault_id), key.as_bytes())?;
    tx.execute(
        "INSERT OR REPLACE INTO meta (id, vault_id, salt, memory_kib, passes, lanes, key)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)",
        params![vault_id, salt, cost.memory_kib, cost.passes, cost.lanes, sealed],
    )?;
    Ok(())
}

fn read_items(connection: &Connection, key: &Key) -> Result<Vec<(Id, Item)>, Error> {
    read_items_with(connection, key, |_| {})
}

/// `each` receives how many items were read so far.
fn read_items_with(
    connection: &Connection,
    key: &Key,
    mut each: impl FnMut(usize),
) -> Result<Vec<(Id, Item)>, Error> {
    let mut query = connection.prepare("SELECT id, data FROM items")?;
    let mut rows = query.query([])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        let id: Id = row.get(0)?;
        let data: Vec<u8> = row.get(1)?;
        let plain = crypto::decrypt(key, &item_context(&id), &data)?;
        items.push((id, Item::from_bytes(&plain).map_err(|_| crypto::Error::Unopened)?));
        each(items.len());
    }
    Ok(items)
}

fn key_context(vault_id: &Id) -> Vec<u8> {
    [b"lacre/1/key/", &vault_id[..]].concat()
}

/// Binds data to its id, so swapping two rows is detected.
fn item_context(id: &Id) -> Vec<u8> {
    [b"lacre/1/item/", &id[..]].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::Kind;
    use crate::core::testing::{LIGHT, OTHER, PASSWORD, TempDir, login, new_id};

    fn sorted(vault: &Vault) -> Vec<(Id, Item)> {
        let mut items = vault.items().unwrap();
        items.sort_by_key(|(id, _)| *id);
        items
    }

    fn tamper(path: &Path, sql: &str) {
        Connection::open(path).unwrap().execute_batch(sql).unwrap();
    }

    #[test]
    fn saves_reopens_updates_and_deletes() {
        let dir = TempDir::new();
        let (a, b) = (new_id(), new_id());
        let folder = (new_id(), Item::Folder { name: "Casa".into(), kind: Kind::Password });
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[(a, login("A", "one")), (b, login("B", "two")), folder.clone()], &[]).unwrap();
        vault.apply(&[(a, login("A", "three"))], &[b]).unwrap();
        drop(vault);

        let mut expected = vec![(a, login("A", "three")), folder];
        expected.sort_by_key(|(id, _)| *id);
        assert!(sorted(&Vault::open(&dir.vault(), PASSWORD).unwrap()) == expected);
    }

    #[test]
    fn wrong_password_does_not_open() {
        let dir = TempDir::new();
        Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        assert!(matches!(Vault::open(&dir.vault(), OTHER), Err(Error::Crypto(crypto::Error::Unopened))));
    }

    #[test]
    fn create_rejects_weak_passwords_and_existing_files() {
        let dir = TempDir::new();
        assert!(matches!(Vault::create_with(&dir.vault(), "123456", LIGHT), Err(Error::WeakPassword)));
        assert!(!dir.vault().exists());
        fs::write(dir.vault(), "precious").unwrap();
        assert!(matches!(Vault::create_with(&dir.vault(), PASSWORD, LIGHT), Err(Error::File(_))));
        assert_eq!(fs::read(dir.vault()).unwrap(), b"precious");
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_read_the_file() {
        let dir = TempDir::new();
        Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        assert_eq!(std::os::unix::fs::MetadataExt::mode(&fs::metadata(dir.vault()).unwrap()) & 0o777, 0o600);
    }

    #[test]
    fn open_never_creates_files_and_rejects_other_formats() {
        let dir = TempDir::new();
        let path = dir.vault();
        assert!(matches!(Vault::open(&path, PASSWORD), Err(Error::File(_))));
        assert!(!path.exists());

        fs::write(&path, "x".repeat(4096)).unwrap();
        assert!(matches!(Vault::open(&path, PASSWORD), Err(Error::NotAVault)));

        fs::remove_file(&path).unwrap();
        tamper(&path, "CREATE TABLE t (x)");
        assert!(matches!(Vault::open(&path, PASSWORD), Err(Error::NotAVault)));

        fs::remove_file(&path).unwrap();
        Vault::create_with(&path, PASSWORD, LIGHT).unwrap();
        tamper(&path, "PRAGMA user_version = 2");
        assert!(matches!(Vault::open(&path, PASSWORD), Err(Error::NeedsKeyFile)));
        tamper(&path, "PRAGMA user_version = 3");
        assert!(matches!(Vault::open(&path, PASSWORD), Err(Error::NewerFormat)));
    }

    #[test]
    fn nothing_readable_reaches_the_file() {
        let dir = TempDir::new();
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[(new_id(), login("plain-name", "plain-password"))], &[]).unwrap();
        let bytes = fs::read(dir.vault()).unwrap();
        for text in ["plain-", "tamandu", "username"] {
            assert!(!bytes.windows(text.len()).any(|w| w == text.as_bytes()), "{text}");
        }
    }

    #[test]
    fn detects_swapped_and_altered_items() {
        let dir = TempDir::new();
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[([1; 16], login("A", "one")), ([2; 16], login("B", "two"))], &[]).unwrap();
        drop(vault);
        let original = fs::read(dir.vault()).unwrap();
        for sql in [
            "CREATE TEMP TABLE c AS SELECT * FROM items;
             UPDATE items SET data = (SELECT data FROM c WHERE c.id <> items.id)",
            "UPDATE items SET data = zeroblob(300) WHERE id = x'01010101010101010101010101010101'",
        ] {
            fs::write(dir.vault(), &original).unwrap();
            tamper(&dir.vault(), sql);
            let vault = Vault::open(&dir.vault(), PASSWORD).unwrap();
            assert!(matches!(vault.items(), Err(Error::Crypto(crypto::Error::Unopened))));
        }
    }

    #[test]
    fn rejects_an_abusive_cost_in_the_file() {
        let dir = TempDir::new();
        Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        tamper(&dir.vault(), "UPDATE meta SET memory_kib = 4000000000");
        assert!(matches!(
            Vault::open(&dir.vault(), PASSWORD),
            Err(Error::Crypto(crypto::Error::InvalidCost))
        ));
    }

    #[test]
    fn never_writes_over_a_file_changed_outside() {
        let dir = TempDir::new();
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        // Sync clients download next to the file and rename over it.
        let download = dir.0.join("download");
        fs::copy(dir.vault(), &download).unwrap();
        fs::rename(&download, dir.vault()).unwrap();
        let before = fs::read(dir.vault()).unwrap();
        let save = [(new_id(), login("A", "one"))];
        assert!(matches!(vault.apply(&save, &[]), Err(Error::ChangedOutside)));
        assert!(fs::read(dir.vault()).unwrap() == before);

        let mut first = Vault::open(&dir.vault(), PASSWORD).unwrap();
        let mut second = Vault::open(&dir.vault(), PASSWORD).unwrap();
        first.apply(&save, &[]).unwrap();
        assert!(matches!(second.apply(&[], &[save[0].0]), Err(Error::ChangedOutside)));
    }

    #[test]
    fn changing_the_password_keeps_items_and_replaces_the_key() {
        let dir = TempDir::new();
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[(new_id(), login("A", "one")), (new_id(), login("B", "two"))], &[]).unwrap();
        let items = sorted(&vault);
        let old_key = Key::from_slice(vault.key.as_bytes()).unwrap();

        assert!(matches!(
            vault.change_password_with("wrong", OTHER, LIGHT),
            Err(Error::Crypto(crypto::Error::Unopened))
        ));
        assert!(matches!(vault.change_password_with(PASSWORD, "123456", LIGHT), Err(Error::WeakPassword)));
        vault.change_password_with(PASSWORD, OTHER, LIGHT).unwrap();
        assert!(sorted(&vault) == items);
        vault.apply(&[], &[items[0].0]).unwrap();
        drop(vault);

        assert!(Vault::open(&dir.vault(), PASSWORD).is_err());
        let mut vault = Vault::open(&dir.vault(), OTHER).unwrap();
        assert!(sorted(&vault) == items[1..]);
        vault.key = old_key;
        assert!(vault.items().is_err());
    }

    #[test]
    fn a_key_file_is_asked_for_kept_on_password_change_and_dropped() {
        let unopened = |result: Result<Vault, Error>| matches!(result, Err(Error::Crypto(crypto::Error::Unopened)));
        let dir = TempDir::new();
        let path = dir.vault();
        let mut vault = Vault::create_with(&path, PASSWORD, LIGHT).unwrap();
        vault.apply(&[(new_id(), login("A", "one"))], &[]).unwrap();
        let items = sorted(&vault);
        let (file, wrong) = (Key::random().unwrap(), Key::random().unwrap());

        assert!(vault.set_key_file(OTHER, Some(file.clone())).is_err());
        assert!(!Vault::needs_key_file(&path).unwrap());
        vault.set_key_file(PASSWORD, Some(file.clone())).unwrap();
        assert!(Vault::needs_key_file(&path).unwrap());
        assert!(matches!(Vault::open(&path, PASSWORD), Err(Error::NeedsKeyFile)));
        assert!(unopened(Vault::open_with(&path, PASSWORD, Some(wrong))));
        assert!(unopened(Vault::open_with(&path, OTHER, Some(file.clone()))));

        vault.change_password_with(PASSWORD, OTHER, LIGHT).unwrap();
        drop(vault);
        let mut vault = Vault::open_with(&path, OTHER, Some(file.clone())).unwrap();
        assert!(sorted(&vault) == items);
        vault.set_key_file(OTHER, None).unwrap();
        drop(vault);
        assert!(sorted(&Vault::open(&path, OTHER).unwrap()) == items);
        assert!(Vault::open_with(&path, OTHER, Some(file)).unwrap().key_file().is_none());
    }

    #[test]
    fn changing_the_password_respects_outside_changes() {
        let dir = TempDir::new();
        let mut first = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        let mut second = Vault::open(&dir.vault(), PASSWORD).unwrap();
        first.apply(&[(new_id(), login("A", "one"))], &[]).unwrap();
        assert!(matches!(second.change_password_with(PASSWORD, OTHER, LIGHT), Err(Error::ChangedOutside)));
        assert!(Vault::open(&dir.vault(), PASSWORD).is_ok());
    }
}

/// The second one is from before the program was renamed.
pub const EXTENSIONS: [&str; 2] = ["keepo", "lacre"];

pub mod backup;
pub(crate) mod partial;
pub mod restore;
pub mod retention;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fmt, io};

use rusqlite::config::DbConfig;
use rusqlite::{Connection, ErrorCode, OpenFlags, Transaction, TransactionBehavior, params};
use sha2::{Digest, Sha256};

use crate::core::crypto::{self, Cost, Key, SALT_LEN};
use crate::core::model::{Id, Item};

/// Kept from the old name, like the "lacre/1" contexts: existing vaults depend on them.
const APPLICATION_ID: i32 = 0x4C61_6372;
/// Formats 1 and 2 had no manifest. Such a vault is upgraded the first time it opens.
const OLD_FORMAT: i32 = 1;
const OLD_FORMAT_WITH_KEY_FILE: i32 = 2;
const FORMAT: i32 = 3;
const FORMAT_WITH_KEY_FILE: i32 = 4;

#[derive(Debug)]
pub enum Error {
    Crypto(crypto::Error),
    Sqlite(rusqlite::Error),
    File(io::Error),
    WeakPassword,
    NotAVault,
    NewerFormat,
    ChangedOutside,
    Tampered,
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
            Error::WeakPassword => f.write_str("Senha fraca. Veja na lista o que falta"),
            Error::NotAVault => f.write_str("Este arquivo não é um cofre do Keepo"),
            Error::NewerFormat => f.write_str("Este cofre foi criado por uma versão mais nova do Keepo"),
            Error::ChangedOutside => f.write_str("O arquivo mudou fora do Keepo. Abra o cofre de novo"),
            Error::Tampered => f.write_str("Registros deste cofre foram apagados ou trocados fora do Keepo. Abra um backup"),
            Error::OtherVault => f.write_str("Este backup é de outro cofre"),
            Error::BadCopy => f.write_str("A cópia saiu diferente do cofre e foi descartada"),
            Error::NeedsKeyFile => f.write_str("Este cofre também pede o arquivo-chave. Escolha o arquivo"),
            Error::KeyFileUnavailable(e) => write!(f, "Arquivo-chave indisponível. Conecte o pendrive ou escolha o arquivo: {e}"),
            Error::NotAKeyFile => f.write_str("Este arquivo não é um arquivo-chave do Keepo ou está danificado"),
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
        let vault_id = crypto::random_bytes()?;
        store_key(&tx, &vault_id, &key, password, None, cost)?;
        seal(&tx, &vault_id, &key)?;
        tx.commit()?;
        Ok(Vault { connection, key, key_file: None, fingerprint: Fingerprint::of(path)?, path: path.into() })
    }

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
        let mut vault = Vault { connection, key, key_file, path: path.into(), fingerprint };
        if !meta.has_manifest {
            // A new data key, so rows from copies in the old format cannot be mixed in. When it
            // fails, as on a read-only disk, the vault still opens and the next opening tries again.
            let _ = vault.rekey(password, password, vault.key_file.clone(), meta.cost);
        }
        Ok(vault)
    }

    pub fn key_file(&self) -> Option<&Key> {
        self.key_file.as_ref()
    }

    /// Windows cannot replace or delete an open file. After a success the vault stays closed.
    pub fn while_closed<T>(&mut self, work: impl FnOnce(&Path) -> Result<T, Error>) -> Result<T, Error> {
        self.connection = Connection::open_in_memory()?;
        let result = work(&self.path);
        if result.is_err()
            && let Ok(connection) = connect(&self.path)
        {
            self.connection = connection;
        }
        result
    }

    pub fn items(&self) -> Result<Vec<(Id, Item)>, Error> {
        read_items(&self.connection, &self.key)
    }

    pub fn apply(&mut self, save: &[(Id, Item)], delete: &[Id]) -> Result<(), Error> {
        let tx = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        self.fingerprint.check(&self.path)?;
        let meta = Meta::read(&tx)?;
        // Sealing what is there now must not approve someone else's change.
        meta.check_manifest(&tx, &self.key, digest(&tx)?)?;
        for (id, item) in save {
            let data = crypto::encrypt(&self.key, &item_context(id), &item.to_bytes())?;
            tx.execute("INSERT OR REPLACE INTO items (id, data) VALUES (?1, ?2)", params![id, data])?;
        }
        for id in delete {
            tx.execute("DELETE FROM items WHERE id = ?1", [id])?;
        }
        if meta.has_manifest {
            seal(&tx, &meta.vault_id, &self.key)?;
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
        seal(&tx, &meta.vault_id, &key)?;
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
    // A trigger planted in the file could undo or change what is being saved.
    connection.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false)?;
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

#[derive(PartialEq)]
struct Meta {
    has_manifest: bool,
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
        let (has_manifest, needs_key_file) = match format {
            OLD_FORMAT => (false, false),
            OLD_FORMAT_WITH_KEY_FILE => (false, true),
            FORMAT => (true, false),
            FORMAT_WITH_KEY_FILE => (true, true),
            _ => return Err(Error::NewerFormat),
        };
        let sql = "SELECT vault_id, salt, memory_kib, passes, lanes, key FROM meta";
        Ok(connection.query_row(sql, [], |r| {
            Ok(Meta {
                has_manifest,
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
        Ok(Key::from_slice(&crypto::decrypt(&master, &self.key_context(), &self.key)?)?)
    }

    /// Differs by format: a vault cannot be passed off as an old one to skip its manifest.
    fn key_context(&self) -> Vec<u8> {
        if self.has_manifest { key_context(&self.vault_id) } else { [b"lacre/1/key/", &self.vault_id[..]].concat() }
    }

    fn check_manifest(&self, connection: &Connection, key: &Key, found: [u8; 32]) -> Result<(), Error> {
        if !self.has_manifest {
            return Ok(());
        }
        let sealed: Vec<u8> = connection
            .query_row("SELECT data FROM manifest", [], |r| r.get(0))
            .map_err(|_| Error::Tampered)?;
        match crypto::decrypt(key, &manifest_context(&self.vault_id), &sealed) {
            Ok(expected) if **expected == found => Ok(()),
            _ => Err(Error::Tampered),
        }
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

/// Authenticates the whole set of items: each one alone cannot tell that another is gone or old.
fn seal(tx: &Transaction, vault_id: &Id, key: &Key) -> Result<(), Error> {
    let data = crypto::encrypt(key, &manifest_context(vault_id), &digest(tx)?)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS manifest (id INTEGER PRIMARY KEY CHECK (id = 1), data BLOB NOT NULL) STRICT",
    )?;
    tx.execute("INSERT OR REPLACE INTO manifest (id, data) VALUES (1, ?1)", [data])?;
    Ok(())
}

const ITEMS: &str = "SELECT id, data FROM items ORDER BY id";

fn digest(connection: &Connection) -> Result<[u8; 32], Error> {
    let mut hash = Sha256::new();
    let mut query = connection.prepare(ITEMS)?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        add_to_digest(&mut hash, &row.get(0)?, row.get_ref(1)?.as_blob().map_err(rusqlite::Error::from)?);
    }
    Ok(hash.finalize().into())
}

fn add_to_digest(hash: &mut Sha256, id: &Id, data: &[u8]) {
    hash.update(id);
    hash.update((data.len() as u64).to_le_bytes());
    hash.update(data);
}

fn read_items(connection: &Connection, key: &Key) -> Result<Vec<(Id, Item)>, Error> {
    read_items_with(connection, key, |_| {})
}

fn read_items_with(
    connection: &Connection,
    key: &Key,
    mut each: impl FnMut(usize),
) -> Result<Vec<(Id, Item)>, Error> {
    let tx = connection.unchecked_transaction()?;
    let mut hash = Sha256::new();
    let mut query = tx.prepare(ITEMS)?;
    let mut rows = query.query([])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        let id: Id = row.get(0)?;
        let data: Vec<u8> = row.get(1)?;
        add_to_digest(&mut hash, &id, &data);
        let plain = crypto::decrypt(key, &item_context(&id), &data)?;
        items.push((id, Item::from_bytes(&plain).map_err(|_| crypto::Error::Unopened)?));
        each(items.len());
    }
    Meta::read(&tx)?.check_manifest(&tx, key, hash.finalize().into())?;
    Ok(items)
}

fn key_context(vault_id: &Id) -> Vec<u8> {
    [b"keepo/2/key/", &vault_id[..]].concat()
}

fn manifest_context(vault_id: &Id) -> Vec<u8> {
    [b"keepo/2/manifest/", &vault_id[..]].concat()
}

fn item_context(id: &Id) -> Vec<u8> {
    [b"lacre/1/item/", &id[..]].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::keyfile;
    use crate::core::model::{Content, Entry, Kind, OldPassword};
    use crate::core::testing::{LIGHT, OTHER, PASSWORD, TempDir, login, new_id};
    use zeroize::Zeroizing;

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
        tamper(&path, "PRAGMA user_version = 4");
        assert!(matches!(Vault::open(&path, PASSWORD), Err(Error::NeedsKeyFile)));
        tamper(&path, "PRAGMA user_version = 5");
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
    fn detects_removed_rolled_back_and_added_items() {
        let dir = TempDir::new();
        let (a, b) = ([1; 16], [2; 16]);
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[(a, login("A", "old")), (b, login("B", "two"))], &[]).unwrap();
        let old = dir.0.join("old");
        fs::copy(dir.vault(), &old).unwrap();
        vault.apply(&[(a, login("A", "new"))], &[b]).unwrap();
        vault.apply(&[(b, login("B", "two"))], &[]).unwrap();
        drop(vault);
        let good = fs::read(dir.vault()).unwrap();
        let from_old = format!("ATTACH '{}' AS old;", old.display());
        for sql in [
            "DELETE FROM items WHERE id = x'01010101010101010101010101010101'",
            "DELETE FROM items",
            &format!("{from_old} REPLACE INTO items SELECT * FROM old.items WHERE id = x'01010101010101010101010101010101'"),
            &format!("{from_old} REPLACE INTO manifest SELECT * FROM old.manifest"),
            "DELETE FROM manifest",
            "DROP TABLE manifest",
        ] {
            fs::write(dir.vault(), &good).unwrap();
            tamper(&dir.vault(), sql);
            let mut vault = Vault::open(&dir.vault(), PASSWORD).unwrap();
            assert!(matches!(vault.items(), Err(Error::Tampered)), "{sql}");
            assert!(matches!(vault.apply(&[([3; 16], login("C", "three"))], &[]), Err(Error::Tampered)), "{sql}");
            assert!(vault.rekey(PASSWORD, OTHER, None, LIGHT).is_err(), "{sql}");
        }
        for version in [1, 2] {
            fs::write(dir.vault(), &good).unwrap();
            tamper(&dir.vault(), &format!("DROP TABLE manifest; PRAGMA user_version = {version}"));
            assert!(Vault::open_with(&dir.vault(), PASSWORD, Some(Key::random().unwrap())).is_err());
        }
        fs::write(dir.vault(), &good).unwrap();
        assert_eq!(Vault::open(&dir.vault(), PASSWORD).unwrap().items().unwrap().len(), 2);
    }

    #[test]
    fn no_damaged_byte_passes_as_another_vault() {
        let dir = TempDir::new();
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[([1; 16], login("A", "one")), ([2; 16], login("B", "two"))], &[]).unwrap();
        let items = vault.items().unwrap();
        let key = vault.key.clone();
        drop(vault);
        let good = fs::read(dir.vault()).unwrap();
        let mut refused = 0;
        for i in (0..good.len()).step_by(7) {
            let mut bad = good.clone();
            bad[i] ^= 1 << (i % 8);
            fs::write(dir.vault(), &bad).unwrap();
            match connect_read_only(&dir.vault()).and_then(|connection| read_items(&connection, &key)) {
                Ok(read) => assert!(read == items, "byte {i}"),
                Err(_) => refused += 1,
            }
        }
        assert!(refused > 70, "{refused}");
    }

    #[test]
    fn a_planted_trigger_never_runs() {
        let dir = TempDir::new();
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[([1; 16], login("A", "one"))], &[]).unwrap();
        drop(vault);
        tamper(&dir.vault(), "CREATE TRIGGER t AFTER INSERT ON items BEGIN DELETE FROM items WHERE id <> new.id; END");
        let mut vault = Vault::open(&dir.vault(), PASSWORD).unwrap();
        vault.apply(&[([2; 16], login("B", "two"))], &[]).unwrap();
        assert_eq!(vault.items().unwrap().len(), 2);
    }

    /// Rewrites a vault the way version 0.1.0 did, before the manifest.
    fn make_old(path: &Path, key_file: Option<Key>) {
        let vault = Vault::open_with(path, PASSWORD, key_file.clone()).unwrap();
        let old = Meta { has_manifest: false, ..Meta::read(&vault.connection).unwrap() };
        let master = crypto::derive_key(PASSWORD, &old.salt, old.cost, key_file.as_ref()).unwrap();
        let sealed = crypto::encrypt(&master, &old.key_context(), vault.key.as_bytes()).unwrap();
        vault.connection.execute("UPDATE meta SET key = ?1", [sealed]).unwrap();
        let format = if old.needs_key_file { 2 } else { 1 };
        vault.connection.execute_batch(&format!("DROP TABLE manifest; PRAGMA user_version = {format}")).unwrap();
    }

    #[test]
    fn an_old_vault_gains_a_manifest_when_it_opens() {
        let dir = TempDir::new();
        let path = dir.vault();
        let mut vault = Vault::create_with(&path, PASSWORD, LIGHT).unwrap();
        vault.apply(&[(new_id(), login("A", "one"))], &[]).unwrap();
        let items = sorted(&vault);
        for key_file in [None, Some(Key::random().unwrap())] {
            let mut vault = Vault::open(&path, PASSWORD).unwrap();
            vault.set_key_file(PASSWORD, key_file.clone()).unwrap();
            drop(vault);
            make_old(&path, key_file.clone());
            let version = || -> i32 {
                Connection::open(&path).unwrap().pragma_query_value(None, "user_version", |r| r.get(0)).unwrap()
            };
            assert!(version() < FORMAT);
            assert!(Vault::open_with(&path, OTHER, key_file.clone()).is_err());
            assert!(version() < FORMAT);
            assert!(sorted(&Vault::open_with(&path, PASSWORD, key_file.clone()).unwrap()) == items);
            assert!(version() >= FORMAT);
            assert!(sorted(&Vault::open_with(&path, PASSWORD, key_file).unwrap()) == items);
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_old_vault_on_a_read_only_disk_still_opens() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new();
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[(new_id(), login("A", "one"))], &[]).unwrap();
        drop(vault);
        make_old(&dir.vault(), None);
        fs::set_permissions(dir.vault(), fs::Permissions::from_mode(0o400)).unwrap();
        assert_eq!(Vault::open(&dir.vault(), PASSWORD).unwrap().items().unwrap().len(), 1);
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
        let save = [(new_id(), login("A", "one"))];
        // Sync clients download next to the file and rename over it. Windows refuses that.
        if cfg!(unix) {
            let download = dir.0.join("download");
            fs::copy(dir.vault(), &download).unwrap();
            fs::rename(&download, dir.vault()).unwrap();
            let before = fs::read(dir.vault()).unwrap();
            assert!(matches!(vault.apply(&save, &[]), Err(Error::ChangedOutside)));
            assert!(fs::read(dir.vault()).unwrap() == before);
        }
        drop(vault);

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

    /// What the fixtures hold, in id order.
    fn written_by_0_1_0() -> Vec<(Id, Item)> {
        let text = |s: &str| Zeroizing::new(s.to_owned());
        let entry = |name: &str, content| Entry {
            name: name.into(),
            folder: None,
            created: 1_790_000_000,
            updated: 1_790_000_100,
            content,
            ignored: false,
            history: Vec::new(),
            deleted: None,
            password_set: None,
        };
        let bank = Content::Password {
            username: "ana@correio.example".into(),
            site: "banco.example".into(),
            password: text("senha-nova-do-banco-42"),
            notes: text("Agência 0001, conta inventada"),
            totp: text("JBSWY3DPEHPK3PXP"),
        };
        let note = Content::Note { text: text("A chave reserva está no vaso") };
        let wifi = Content::Wifi { security: "WPA2".into(), password: text("rede-de-casa-7"), notes: text("Roteador da sala") };
        let gone = Content::Password {
            username: "ana".into(),
            site: "loja.example".into(),
            password: text("senha-da-loja-9"),
            notes: text(""),
            totp: text(""),
        };
        vec![
            ([1; 16], Item::Folder { name: "Casa".into(), kind: Kind::Password }),
            ([2; 16], Item::Entry(Entry {
                folder: Some([1; 16]),
                history: vec![OldPassword { password: text("senha-velha-do-banco-41"), until: 1_790_000_100 }],
                password_set: Some(1_790_000_100),
                ..entry("Banco", bank)
            })),
            ([3; 16], Item::Entry(entry("Chaves", note))),
            ([4; 16], Item::Entry(entry("Rede", wifi))),
            ([5; 16], Item::Entry(Entry { deleted: Some(1_790_000_200), ..entry("Loja", gone) })),
        ]
    }

    // Never regenerate the fixtures: they are what 0.1.0 wrote, and every later release must open them.
    #[test]
    fn a_vault_written_by_0_1_0_still_opens() {
        let plain: &[u8] = include_bytes!("fixtures/v0.1.0.keepo");
        let with_key_file: &[u8] = include_bytes!("fixtures/v0.1.0-key-file.keepo");
        let key_file: &[u8] = include_bytes!("fixtures/v0.1.0.key");
        for (fixture, key_file) in [(plain, None), (with_key_file, Some(key_file))] {
            let dir = TempDir::new();
            fs::write(dir.vault(), fixture).unwrap();
            assert_eq!(Vault::needs_key_file(&dir.vault()).unwrap(), key_file.is_some());
            let key = key_file.map(|bytes| {
                let path = dir.0.join("v0.1.0.key");
                fs::write(&path, bytes).unwrap();
                keyfile::read(&path).unwrap()
            });
            let mut vault = Vault::open_with(&dir.vault(), PASSWORD, key.clone()).unwrap();
            assert!(sorted(&vault) == written_by_0_1_0());

            vault.apply(&[([6; 16], login("A", "one"))], &[]).unwrap();
            drop(vault);
            let mut expected = written_by_0_1_0();
            expected.push(([6; 16], login("A", "one")));
            assert!(sorted(&Vault::open_with(&dir.vault(), PASSWORD, key).unwrap()) == expected);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn no_handle_is_left_while_closed() {
        let dir = TempDir::new();
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&[(new_id(), login("A", "one"))], &[]).unwrap();
        let handles = |path: &Path| {
            let open = fs::read_dir("/proc/self/fd").unwrap().flatten();
            open.filter(|fd| fs::read_link(fd.path()).is_ok_and(|target| target == path)).count()
        };
        assert_eq!(handles(&dir.vault()), 1);
        let failed: Result<(), _> = vault.while_closed(|path| {
            assert_eq!(handles(path), 0);
            Err(Error::BadCopy)
        });
        assert!(matches!(failed, Err(Error::BadCopy)));
        vault.apply(&[(new_id(), login("B", "two"))], &[]).unwrap();
        assert_eq!(vault.items().unwrap().len(), 2);

        vault.while_closed(|path| Ok(fs::remove_file(path)?)).unwrap();
        assert!(vault.apply(&[], &[]).is_err() && vault.items().is_err());
        assert!(!dir.vault().exists());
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

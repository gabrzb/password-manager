use std::fs;
use std::path::PathBuf;

#[cfg(test)]
use zeroize::Zeroizing;

use super::crypto::{self, Cost};
use super::model::Id;
#[cfg(test)]
use super::model::{Content, Entry, Item};

pub const LIGHT: Cost = Cost { memory_kib: 19 * 1024, passes: 1, lanes: 1 };
pub const PASSWORD: &str = "tamanduá-lilás-gosta-de-pão";
#[cfg(test)]
pub const OTHER: &str = "jabuti-varanda-82-chuva";

pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new() -> Self {
        let name: String = new_id().iter().map(|b| format!("{b:02x}")).collect();
        let path = std::env::temp_dir().join(format!("keepo-test-{name}"));
        fs::create_dir(&path).unwrap();
        TempDir(path)
    }

    #[cfg(test)]
    pub fn vault(&self) -> PathBuf {
        self.0.join("home.keepo")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn new_id() -> Id {
    crypto::random_bytes().unwrap()
}

#[cfg(test)]
pub fn login(name: &str, password: &str) -> Item {
    Item::Entry(Entry {
        name: name.into(),
        folder: None,
        created: 1,
        updated: 2,
        content: Content::Password {
            username: "plain-username".into(),
            site: "plain-site.example".into(),
            password: Zeroizing::new(password.into()),
            notes: Zeroizing::new("plain-notes".into()),
            totp: Zeroizing::default(),
        },
        ignored: false,
        history: Vec::new(),
        deleted: None,
        password_set: None,
    })
}

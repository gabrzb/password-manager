use std::io;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::totp::Totp;

const BLOCK: usize = 256;
const KEPT_OLD: usize = 10;
/// How long the trash keeps an entry.
pub const TRASH_DAYS: i64 = 30;
const DAY: i64 = 24 * 60 * 60;

pub type Id = [u8; 16];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Password,
    Note,
    Wifi,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum Item {
    Folder { name: String, kind: Kind },
    Entry(Entry),
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub folder: Option<Id>,
    /// Unix seconds, UTC.
    pub created: i64,
    pub updated: i64,
    pub content: Content,
    /// The user dismissed the warning about this password.
    #[serde(default)]
    pub ignored: bool,
    /// Passwords this entry had before, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<OldPassword>,
    /// When it went to the trash, in Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted: Option<i64>,
    /// When the current password was set; entries from before this field have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password_set: Option<i64>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct OldPassword {
    pub password: Zeroizing<String>,
    /// When it was replaced, in Unix seconds.
    pub until: i64,
}

impl Entry {
    /// Never earlier than the truth: the last edit is the latest the password can have changed.
    pub fn password_since(&self) -> i64 {
        self.password_set.unwrap_or(self.updated)
    }

    /// Days until the trash drops this entry; zero when it is due, none when it is not there.
    pub fn days_left(&self, now: i64) -> Option<i64> {
        let left = self.deleted? + TRASH_DAYS * DAY - now;
        // A clock set back must not promise more than the rule.
        Some((left.max(0) as u64).div_ceil(DAY as u64).min(TRASH_DAYS as u64) as i64)
    }

    /// The history after this entry's password gives way to `new`.
    pub fn history_after(&self, new: &Content, now: i64) -> Vec<OldPassword> {
        let mut history = self.history.clone();
        if let Some(old) = self.content.password()
            && !old.is_empty()
            && new.password() != Some(old)
        {
            history.insert(0, OldPassword { password: old.clone(), until: now });
            history.truncate(KEPT_OLD);
        }
        history
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum Content {
    Password {
        username: String,
        site: String,
        password: Zeroizing<String>,
        notes: Zeroizing<String>,
        /// The key of its one-time codes, as the user gave it. Empty when there is none.
        #[serde(default, skip_serializing_if = "is_blank")]
        totp: Zeroizing<String>,
    },
    Note { text: Zeroizing<String> },
    Wifi { security: String, password: Zeroizing<String>, notes: Zeroizing<String> },
}

fn is_blank(text: &Zeroizing<String>) -> bool {
    text.is_empty()
}

impl Content {
    pub fn totp(&self) -> Option<Totp> {
        match self {
            Content::Password { totp, .. } => Totp::parse(totp),
            _ => None,
        }
    }

    pub fn password(&self) -> Option<&Zeroizing<String>> {
        match self {
            Content::Password { password, .. } | Content::Wifi { password, .. } => Some(password),
            Content::Note { .. } => None,
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Content::Password { .. } => Kind::Password,
            Content::Note { .. } => Kind::Note,
            Content::Wifi { .. } => Kind::Wifi,
        }
    }
}

struct Counter(usize);

impl io::Write for Counter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Item {
    /// JSON padded with spaces, so ciphertext sizes do not reveal password lengths.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        // Measured first: a growing Vec would leave copies of the secret in freed memory.
        let mut counter = Counter(0);
        serde_json::to_writer(&mut counter, self).expect("items always serialize");
        let len = counter.0.next_multiple_of(BLOCK);
        let mut out = Zeroizing::new(Vec::with_capacity(len));
        serde_json::to_writer(&mut *out, self).expect("items always serialize");
        out.resize(len, b' ');
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> serde_json::Result<Self> {
        serde_json::from_slice(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(text: &str) -> Item {
        Item::Entry(Entry {
            name: "Nota".into(),
            folder: Some([9; 16]),
            created: 1,
            updated: 2,
            content: Content::Note { text: Zeroizing::new(text.into()) },
            ignored: false,
            history: Vec::new(),
            deleted: None,
            password_set: None,
        })
    }

    #[test]
    fn the_trash_counts_down_whole_days() {
        let Item::Entry(entry) = note("x") else { unreachable!() };
        assert_eq!(entry.days_left(0), None);
        let entry = Entry { deleted: Some(1000), ..entry };
        for (now, left) in [(0, 30), (1000, 30), (1001, 30), (1000 + DAY, 29), (1000 + 30 * DAY - 1, 1), (1000 + 30 * DAY, 0), (i64::MAX / 2, 0)] {
            assert_eq!(entry.days_left(now), Some(left), "{now}");
        }
    }

    #[test]
    fn padding_hides_the_length_and_round_trips() {
        assert_eq!(note("1").to_bytes().len(), note("123456789").to_bytes().len());
        for text in ["", "aspas \" e \\ e\nlinhas ção 🔑", &"x".repeat(1000)] {
            let bytes = note(text).to_bytes();
            assert_eq!(bytes.len() % BLOCK, 0);
            assert!(Item::from_bytes(&bytes).unwrap() == note(text));
        }
    }
}

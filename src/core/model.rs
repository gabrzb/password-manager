use std::io;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const BLOCK: usize = 256;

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
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum Content {
    Password { username: String, site: String, password: Zeroizing<String>, notes: Zeroizing<String> },
    Note { text: Zeroizing<String> },
    Wifi { security: String, password: Zeroizing<String>, notes: Zeroizing<String> },
}

impl Content {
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
        })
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

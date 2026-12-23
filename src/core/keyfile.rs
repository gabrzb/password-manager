use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use zeroize::Zeroizing;

use super::crypto::Key;
use super::vault::Error;

const HEADER: &str = "lacre-key-1\n";
const LENGTH: usize = HEADER.len() + 65;

/// Never writes over a file: it could be the key of another vault.
pub fn write(path: &Path, key: &Key) -> Result<(), Error> {
    let mut text = Zeroizing::new(String::with_capacity(LENGTH));
    text.push_str(HEADER);
    for byte in key.as_bytes() {
        for digit in [byte >> 4, byte & 0xf] {
            text.push(char::from_digit(digit.into(), 16).expect("a nibble is a hex digit"));
        }
    }
    text.push('\n');
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
    let mut fill = || {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        // The vault is about to depend on this file, so its name must reach the disk too.
        File::open(path.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new(".")))?.sync_all()?;
        if read(path)?.as_bytes() == key.as_bytes() { Ok(()) } else { Err(Error::NotAKeyFile) }
    };
    fill().inspect_err(|_| {
        let _ = std::fs::remove_file(path);
    })
}

pub fn read(path: &Path) -> Result<Key, Error> {
    let mut bytes = Zeroizing::new(Vec::with_capacity(LENGTH + 1));
    File::open(path)
        .and_then(|file| file.take(LENGTH as u64 + 1).read_to_end(&mut bytes))
        .map_err(Error::KeyFileUnavailable)?;
    parse(&bytes).ok_or(Error::NotAKeyFile)
}

fn parse(bytes: &[u8]) -> Option<Key> {
    let digits = std::str::from_utf8(bytes).ok()?.strip_prefix(HEADER)?.trim_end().as_bytes();
    let mut key = Zeroizing::new([0; 32]);
    if digits.len() != key.len() * 2 {
        return None;
    }
    let digit = |byte: u8| char::from(byte).to_digit(16);
    for (out, pair) in key.iter_mut().zip(digits.chunks_exact(2)) {
        *out = (digit(pair[0])? << 4 | digit(pair[1])?) as u8;
    }
    Key::from_slice(&*key).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::testing::TempDir;
    use std::fs;

    #[test]
    fn round_trips_and_never_overwrites() {
        let dir = TempDir::new();
        let path = dir.0.join("casa.key");
        let key = Key::random().unwrap();
        write(&path, &key).unwrap();
        assert!(read(&path).unwrap().as_bytes() == key.as_bytes());
        assert_eq!(fs::metadata(&path).unwrap().len(), LENGTH as u64);
        assert!(matches!(write(&path, &Key::random().unwrap()), Err(Error::File(_))));
        assert!(read(&path).unwrap().as_bytes() == key.as_bytes());
    }

    #[test]
    fn refuses_missing_cut_and_foreign_files() {
        let dir = TempDir::new();
        let path = dir.0.join("casa.key");
        assert!(matches!(read(&path), Err(Error::KeyFileUnavailable(_))));
        write(&path, &Key::random().unwrap()).unwrap();
        let good = fs::read(&path).unwrap();
        for bad in [&good[..good.len() - 2], b"", b"lacre-key-1\n", &[0xff; 100], &[&good[..], b"0"].concat()] {
            fs::write(&path, bad).unwrap();
            assert!(matches!(read(&path), Err(Error::NotAKeyFile)));
        }
    }
}

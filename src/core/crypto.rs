use std::collections::HashSet;
use std::fmt;
use std::sync::LazyLock;

use argon2::{Algorithm, Argon2, Block, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use zeroize::{Zeroize, Zeroizing};
use zxcvbn::Score;

pub const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;

#[derive(Debug, PartialEq)]
pub enum Error {
    Unopened,
    InvalidCost,
    OutOfMemory,
    NoRandomness,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Error::Unopened => "Senha incorreta ou dados alterados",
            Error::InvalidCost => "O cofre pede uma proteção de senha fora dos limites aceitos",
            Error::OutOfMemory => "Falta memória para abrir o cofre",
            Error::NoRandomness => "O sistema não forneceu números aleatórios",
        })
    }
}

impl std::error::Error for Error {}

#[derive(Clone)]
pub struct Key(Zeroizing<[u8; 32]>);

impl Key {
    pub fn random() -> Result<Self, Error> {
        let mut bytes = Zeroizing::new([0; 32]);
        getrandom::fill(&mut *bytes).map_err(|_| Error::NoRandomness)?;
        Ok(Key(bytes))
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self, Error> {
        let mut key = Zeroizing::new([0; 32]);
        if bytes.len() != key.len() {
            return Err(Error::Unopened);
        }
        key.copy_from_slice(bytes);
        Ok(Key(key))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &*self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cost {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

impl Cost {
    pub const DEFAULT: Cost = Cost { memory_kib: 256 * 1024, passes: 3, lanes: 1 };

    // The cost comes from the vault file, which may be hostile.
    fn params(self) -> Result<Params, Error> {
        let accepted = (19 * 1024..=1024 * 1024).contains(&self.memory_kib)
            && (1..=16).contains(&self.passes)
            && (1..=16).contains(&self.lanes);
        if !accepted {
            return Err(Error::InvalidCost);
        }
        Params::new(self.memory_kib, self.passes, self.lanes, Some(32)).map_err(|_| Error::InvalidCost)
    }
}

pub fn random_bytes<const N: usize>() -> Result<[u8; N], Error> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Error::NoRandomness)?;
    Ok(bytes)
}

/// Slow by design: call it off the UI thread. `file` is the key file, when the vault asks for one.
pub fn derive_key(password: &str, salt: &[u8; SALT_LEN], cost: Cost, file: Option<&Key>) -> Result<Key, Error> {
    let params = cost.params()?;
    // Keyboards may send "ã" as one or two code points; both must open the vault.
    let mut normalized = Zeroizing::new(String::with_capacity(password.len() * 3));
    normalized.extend(password.nfc());

    let mut memory = Vec::new();
    memory.try_reserve_exact(params.block_count()).map_err(|_| Error::OutOfMemory)?;
    memory.resize(params.block_count(), Block::new());

    let mut key = Zeroizing::new([0; 32]);
    let result = Argon2::new_with_secret(file.map_or(&[], Key::as_bytes), Algorithm::Argon2id, Version::V0x13, params)
        .and_then(|argon| argon.hash_password_into_with_memory(normalized.as_bytes(), salt, &mut *key, &mut memory));
    memory.iter_mut().for_each(Zeroize::zeroize);
    result.map_err(|_| Error::InvalidCost)?;
    Ok(Key(key))
}

pub fn encrypt(key: &Key, context: &[u8], plain: &[u8]) -> Result<Vec<u8>, Error> {
    let nonce: [u8; NONCE_LEN] = random_bytes()?;
    let sealed = cipher(key)
        .encrypt(&XNonce::from(nonce), Payload { msg: plain, aad: context })
        .map_err(|_| Error::OutOfMemory)?;
    Ok([&nonce[..], &sealed].concat())
}

pub fn decrypt(key: &Key, context: &[u8], data: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    let (nonce, sealed) = data.split_first_chunk::<NONCE_LEN>().ok_or(Error::Unopened)?;
    cipher(key)
        .decrypt(&XNonce::from(*nonce), Payload { msg: sealed, aad: context })
        .map(Zeroizing::new)
        .map_err(|_| Error::Unopened)
}

fn cipher(key: &Key) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new((&*key.0).into())
}

/// Portuguese words and passwords without accents, most used first. zxcvbn only knows English ones.
const COMMON: &str = include_str!("../../assets/words/common-pt.txt");

/// The rest of the dictionary comes last: its order is alphabetical and says nothing about use.
static PORTUGUESE: LazyLock<Vec<&str>> = LazyLock::new(|| {
    let common: HashSet<&str> = COMMON.lines().collect();
    COMMON.lines().chain(super::generator::WORDS.lines().filter(|word| !common.contains(word))).collect()
});

fn without_accents(password: &str) -> Zeroizing<String> {
    let mut plain = Zeroizing::new(String::with_capacity(password.len() * 3));
    plain.extend(password.nfd().filter(|c| !is_combining_mark(*c)));
    plain
}

fn score(password: &str) -> Score {
    zxcvbn::zxcvbn(&without_accents(password), &PORTUGUESE).score()
}

pub fn is_strong(password: &str) -> bool {
    score(password) >= Score::Three
}

const MASTER_LENGTH: usize = 12;

pub struct MasterRules {
    pub long: bool,
    pub both_cases: bool,
    pub digit: bool,
    pub symbol: bool,
    pub hard_to_guess: bool,
}

pub fn master_rules(password: &str) -> MasterRules {
    let has = |kind: fn(char) -> bool| password.chars().any(kind);
    MasterRules {
        long: password.chars().count() >= MASTER_LENGTH,
        both_cases: has(char::is_lowercase) && has(char::is_uppercase),
        digit: has(char::is_numeric),
        symbol: has(|c| !c.is_alphanumeric()),
        hard_to_guess: is_strong(password),
    }
}

/// Whoever copies the vault can try passwords without limit, so its own password needs more.
pub fn is_strong_master(password: &str) -> bool {
    let MasterRules { long, both_cases, digit, symbol, hard_to_guess } = master_rules(password);
    long && both_cases && digit && symbol && hard_to_guess || is_strong_phrase(password)
}

/// Strong enough to need no mix of characters, like a phrase of unrelated words.
pub fn is_strong_phrase(password: &str) -> bool {
    // zxcvbn takes each space or hyphen for a random character, even in a famous phrase.
    let mut joined = Zeroizing::new(String::with_capacity(password.len()));
    joined.extend(password.chars().filter(|c| c.is_alphanumeric()));
    score(password) >= Score::Four && score(&joined) >= Score::Four
}

pub fn is_common(password: &str) -> bool {
    use zxcvbn::feedback::Warning::*;
    let plain = Zeroizing::new(without_accents(password).to_lowercase());
    if COMMON.lines().any(|common| common == *plain) {
        return true;
    }
    let rated = zxcvbn::zxcvbn(password, &[]);
    let warning = rated.feedback().and_then(|feedback| feedback.warning());
    matches!(warning, Some(ThisIsATop10Password | ThisIsATop100Password | ThisIsACommonPassword))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHT: Cost = Cost { memory_kib: 19 * 1024, passes: 1, lanes: 1 };

    #[test]
    fn argon2id_matches_the_reference_implementation() {
        let params = Params::new(65536, 2, 1, Some(32)).unwrap();
        let mut out = [0; 32];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(b"password", b"somesalt", &mut out)
            .unwrap();
        let hex: String = out.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "09316115d5cf24ed5a15a31a3ba326e5cf32edc24702987c02b6566f61913cf7");
    }

    #[test]
    fn round_trips_with_a_fresh_nonce_each_time() {
        let key = Key::random().unwrap();
        let a = encrypt(&key, b"ctx", b"secret").unwrap();
        let b = encrypt(&key, b"ctx", b"secret").unwrap();
        assert_ne!(a, b);
        assert_eq!(&**decrypt(&key, b"ctx", &a).unwrap(), b"secret");
    }

    #[test]
    fn rejects_tampering_truncation_wrong_key_and_wrong_context() {
        let key = Key::random().unwrap();
        let good = encrypt(&key, b"ctx", b"secret").unwrap();
        for i in 0..good.len() {
            let mut bad = good.clone();
            bad[i] ^= 1;
            assert!(decrypt(&key, b"ctx", &bad).is_err(), "byte {i}");
            assert!(decrypt(&key, b"ctx", &good[..i]).is_err(), "cut at {i}");
        }
        assert!(decrypt(&key, b"other", &good).is_err());
        assert!(decrypt(&Key::random().unwrap(), b"ctx", &good).is_err());
    }

    #[test]
    fn composed_and_decomposed_accents_derive_the_same_key() {
        let salt = [7; SALT_LEN];
        let composed = derive_key("cora\u{e7}\u{e3}o", &salt, LIGHT, None).unwrap();
        let decomposed = derive_key("corac\u{327}a\u{303}o", &salt, LIGHT, None).unwrap();
        assert!(composed.as_bytes() == decomposed.as_bytes());
        assert!(composed.as_bytes() != derive_key("coracao", &salt, LIGHT, None).unwrap().as_bytes());
        let other_salt = derive_key("cora\u{e7}\u{e3}o", &[8; SALT_LEN], LIGHT, None).unwrap();
        assert!(composed.as_bytes() != other_salt.as_bytes());
    }

    #[test]
    fn without_a_key_file_the_key_is_plain_argon2id() {
        let mut plain = [0; 32];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, LIGHT.params().unwrap())
            .hash_password_into(b"senha", &[7; SALT_LEN], &mut plain)
            .unwrap();
        let derive = |file: Option<&Key>| derive_key("senha", &[7; SALT_LEN], LIGHT, file).unwrap();
        assert!(derive(None).as_bytes() == plain);
        assert!(derive(Some(&Key::random().unwrap())).as_bytes() != plain);
    }

    #[test]
    fn rejects_abusive_costs() {
        for cost in [
            Cost { memory_kib: u32::MAX, ..LIGHT },
            Cost { memory_kib: 8, ..LIGHT },
            Cost { passes: u32::MAX, ..LIGHT },
            Cost { passes: 0, ..LIGHT },
            Cost { lanes: 1000, ..LIGHT },
        ] {
            assert_eq!(derive_key("x", &[0; SALT_LEN], cost, None).err(), Some(Error::InvalidCost));
        }
    }

    #[test]
    fn grades_master_passwords() {
        for weak in ["", "123456", "senha123", "password1"] {
            assert!(!is_strong(weak), "{weak}");
        }
        assert!(is_strong("tamanduá-lilás-gosta-de-pão"));
        for common in ["123456", "password123", "iloveyou", "flamengo", "deusefiel", "Coração"] {
            assert!(is_common(common), "{common}");
        }
        for uncommon in ["", "xk4Zq", "marina2024", "tamanduá-lilás-gosta-de-pão"] {
            assert!(!is_common(uncommon), "{uncommon}");
        }
    }

    #[test]
    fn portuguese_phrases_are_weak_for_a_vault() {
        for weak in [
            "deusefiel", "batatinha123", "euteamo123", "felizaniversario", "senhadobanco",
            "FelizAniversario", "feliz aniversário", "f3l1z4n1v3rs4r10", "oirasrevinazilef", "eu te amo",
            "coração", "flamengo2024", "minhasenhaforte", "jesuscristo1", "maria e joão", "cachorro-quente",
            "ventilador123", "paralelepípedo", "Ordem e Progresso", "eu-te-amo-muito", "nossa senhora aparecida", "otorrinolaringologista",
        ] {
            assert!(!is_strong_master(weak), "{weak}");
        }
        for strong in ["tamanduá-lilás-gosta-de-pão", "jabuti-varanda-82-chuva", "tR7#kQ2v-Lx9dK4p"] {
            assert!(is_strong_master(strong), "{strong}");
        }
    }

    #[test]
    fn a_vault_password_meets_every_rule_or_is_a_strong_phrase() {
        let met = |password| {
            let rules = master_rules(password);
            [rules.long, rules.both_cases, rules.digit, rules.symbol, rules.hard_to_guess]
        };
        assert_eq!(met(""), [false; 5]);
        assert_eq!(met("MeuGato2024!"), [true; 5]);
        assert_eq!(met("Senha123456!"), [true, true, true, true, false]);
        assert_eq!(met("MeuGato2024"), [false, true, true, false, true]);
        for accepted in ["MeuGato2024!", "Maria.Clara1990", "jabuti-varanda-82-chuva"] {
            assert!(is_strong_master(accepted), "{accepted}");
        }
        for refused in ["Senha123456!", "P@ssw0rd1234", "Aa1!Aa1!Aa1!", "MeuGato2024", "meugato2024!"] {
            assert!(!is_strong_master(refused), "{refused}");
        }
    }

    #[test]
    fn every_generated_phrase_can_guard_a_vault() {
        use crate::core::generator::{MIN_WORDS, Options, generate};
        let options = Options {
            length: 0, lower: true, upper: false, digits: false, symbols: false,
            skip_lookalikes: false, by_words: true, words: MIN_WORDS,
        };
        for _ in 0..100 {
            let phrase = generate(&options).unwrap();
            assert!(is_strong_master(&phrase), "{}", *phrase);
        }
    }
}

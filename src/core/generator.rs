use zeroize::Zeroizing;

use super::crypto;

pub const MIN_LENGTH: usize = 8;
pub const MAX_LENGTH: usize = 64;

const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!#$%&*+-=?@_";

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Options {
    pub length: usize,
    pub lower: bool,
    pub upper: bool,
    pub digits: bool,
    pub symbols: bool,
}

impl Options {
    fn sets(&self) -> Vec<&'static [u8]> {
        let mut sets: Vec<_> =
            [(self.lower, LOWER), (self.upper, UPPER), (self.digits, DIGITS), (self.symbols, SYMBOLS)]
                .into_iter()
                .filter_map(|(on, set)| on.then_some(set))
                .collect();
        if sets.is_empty() {
            sets.push(LOWER);
        }
        sets
    }

    /// Entropy in bits, slightly overstated because every chosen set must appear.
    pub fn bits(&self) -> u32 {
        let size: usize = self.sets().iter().map(|set| set.len()).sum();
        (self.length() as f64 * (size as f64).log2()) as u32
    }

    fn length(&self) -> usize {
        self.length.clamp(MIN_LENGTH, MAX_LENGTH)
    }
}

pub fn generate(options: &Options) -> Result<Zeroizing<String>, crypto::Error> {
    let sets = options.sets();
    let alphabet: Vec<u8> = sets.concat();
    // Bytes past the last full multiple would favour the first characters.
    let limit = 256 - 256 % alphabet.len();
    let length = options.length();
    loop {
        let mut password = Zeroizing::new(String::with_capacity(length));
        while password.len() < length {
            let bytes = Zeroizing::new(crypto::random_bytes::<64>()?);
            for &byte in bytes.iter().filter(|byte| usize::from(**byte) < limit) {
                if password.len() < length {
                    password.push(alphabet[usize::from(byte) % alphabet.len()] as char);
                }
            }
        }
        if sets.iter().all(|set| password.bytes().any(|byte| set.contains(&byte))) {
            return Ok(password);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const ALL: Options = Options { length: 18, lower: true, upper: true, digits: true, symbols: true };

    #[test]
    fn uses_every_chosen_set_and_only_those() {
        for length in [MIN_LENGTH, 18, MAX_LENGTH] {
            let password = generate(&Options { length, ..ALL }).unwrap();
            assert_eq!(password.len(), length);
            for set in [LOWER, UPPER, DIGITS, SYMBOLS] {
                assert!(password.bytes().any(|byte| set.contains(&byte)));
            }
        }
        let digits = Options { lower: false, upper: false, symbols: false, ..ALL };
        assert!(generate(&digits).unwrap().bytes().all(|byte| byte.is_ascii_digit()));
    }

    #[test]
    fn no_set_and_absurd_lengths_still_give_a_password() {
        let none = Options { length: 0, lower: false, upper: false, digits: false, symbols: false };
        assert_eq!(generate(&none).unwrap().len(), MIN_LENGTH);
    }

    #[test]
    fn characters_are_evenly_spread() {
        let options = Options { length: 64, lower: true, upper: false, digits: false, symbols: false };
        let mut counts = HashMap::new();
        for _ in 0..1000 {
            for byte in generate(&options).unwrap().bytes() {
                *counts.entry(byte).or_insert(0) += 1;
            }
        }
        let expected = 64_000 / 26;
        assert_eq!(counts.len(), 26);
        assert!(counts.values().all(|n| (expected * 8 / 10..expected * 12 / 10).contains(n)), "{counts:?}");
    }
}

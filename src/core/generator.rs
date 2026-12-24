use zeroize::Zeroizing;

use super::crypto;

pub const MIN_LENGTH: usize = 8;
pub const MAX_LENGTH: usize = 64;
pub const MIN_WORDS: usize = 4;
pub const MAX_WORDS: usize = 9;

/// 2048 Portuguese words without accents (BIP 39), so each one is worth 11 bits.
pub(super) const WORDS: &str = include_str!("../../assets/words/pt.txt");
const WORD_BITS: usize = 11;

const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!#$%&*+-=?@_";
const LOOKALIKES: &[u8] = b"l1IO0";

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Options {
    pub length: usize,
    pub lower: bool,
    pub upper: bool,
    pub digits: bool,
    pub symbols: bool,
    /// Leaves out characters that are easy to misread.
    pub skip_lookalikes: bool,
    /// Words joined by hyphens instead of characters.
    pub by_words: bool,
    pub words: usize,
}

impl Options {
    fn sets(&self) -> Vec<Vec<u8>> {
        let mut sets: Vec<_> =
            [(self.lower, LOWER), (self.upper, UPPER), (self.digits, DIGITS), (self.symbols, SYMBOLS)]
                .into_iter()
                .filter_map(|(on, set)| on.then_some(set))
                .collect();
        if sets.is_empty() {
            sets.push(LOWER);
        }
        let kept = |byte: &u8| !(self.skip_lookalikes && LOOKALIKES.contains(byte));
        sets.into_iter().map(|set| set.iter().copied().filter(kept).collect()).collect()
    }

    /// Entropy in bits, slightly overstated because every chosen set must appear.
    pub fn bits(&self) -> u32 {
        if self.by_words {
            return (self.words() * WORD_BITS) as u32;
        }
        let size: usize = self.sets().iter().map(|set| set.len()).sum();
        (self.length() as f64 * (size as f64).log2()) as u32
    }

    /// One step longer or shorter, in words or characters.
    pub fn step(&mut self, by: i32) {
        let (size, least, most) = match self.by_words {
            true => (&mut self.words, MIN_WORDS, MAX_WORDS),
            false => (&mut self.length, MIN_LENGTH, MAX_LENGTH),
        };
        *size = size.saturating_add_signed(by as isize).clamp(least, most);
    }

    fn length(&self) -> usize {
        self.length.clamp(MIN_LENGTH, MAX_LENGTH)
    }

    fn words(&self) -> usize {
        self.words.clamp(MIN_WORDS, MAX_WORDS)
    }
}

pub fn generate(options: &Options) -> Result<Zeroizing<String>, crypto::Error> {
    if options.by_words {
        return phrase(options.words());
    }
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

fn phrase(count: usize) -> Result<Zeroizing<String>, crypto::Error> {
    const LONGEST: usize = 8;
    let words: Vec<&str> = WORDS.lines().collect();
    let bytes = Zeroizing::new(crypto::random_bytes::<{ MAX_WORDS * 2 }>()?);
    let mut phrase = Zeroizing::new(String::with_capacity(count * (LONGEST + 1)));
    for pair in bytes.chunks_exact(2).take(count) {
        if !phrase.is_empty() {
            phrase.push('-');
        }
        // The list length is a power of two, so the remainder favours no word.
        phrase.push_str(words[usize::from(u16::from_le_bytes([pair[0], pair[1]])) % words.len()]);
    }
    Ok(phrase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const ALL: Options = Options { length: 18, lower: true, upper: true, digits: true, symbols: true, skip_lookalikes: false, by_words: false, words: 0 };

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
    fn lookalikes_can_be_left_out() {
        let options = Options { length: MAX_LENGTH, skip_lookalikes: true, ..ALL };
        for _ in 0..200 {
            assert!(!generate(&options).unwrap().bytes().any(|byte| b"l1IO0".contains(&byte)));
        }
        let digits = Options { length: 10, lower: false, upper: false, symbols: false, ..options };
        assert_eq!(digits.bits(), 30);
    }

    #[test]
    fn phrases_use_distinct_plain_words_from_the_whole_list() {
        let words: Vec<&str> = WORDS.lines().collect();
        assert_eq!(words.len(), 1 << WORD_BITS);
        assert_eq!(words.iter().collect::<std::collections::HashSet<_>>().len(), words.len());
        assert!(words.iter().all(|word| word.len() <= 8 && word.bytes().all(|byte| byte.is_ascii_lowercase())));

        let options = Options { by_words: true, words: 6, ..ALL };
        assert_eq!(options.bits(), 66);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..8000 {
            let phrase = generate(&options).unwrap();
            assert_eq!(phrase.split('-').count(), 6);
            seen.extend(phrase.split('-').map(str::to_string));
        }
        assert_eq!(seen.len(), words.len());
        assert_eq!(generate(&Options { words: 99, ..options }).unwrap().split('-').count(), MAX_WORDS);
    }

    #[test]
    fn no_set_and_absurd_lengths_still_give_a_password() {
        let none = Options { length: 0, lower: false, upper: false, digits: false, symbols: false, ..ALL };
        assert_eq!(generate(&none).unwrap().len(), MIN_LENGTH);
    }

    #[test]
    fn characters_are_evenly_spread() {
        let options = Options { length: 64, lower: true, upper: false, digits: false, symbols: false, ..ALL };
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

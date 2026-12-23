use std::collections::HashMap;

use super::crypto;
use super::model::{Content, Entry, Id, Item};

const SHORT: usize = 8;
const OLD: i64 = 365 * 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    Short(usize),
    Repeated,
    Weak,
    Old,
}

/// Slow part of the check, cached per entry: strength does not depend on the other entries.
pub type Strength = HashMap<Id, bool>;

pub fn strength(items: &[(Id, Item)]) -> Strength {
    items.iter().filter_map(|(id, item)| Some((*id, crypto::is_strong(password(item)?.1)))).collect()
}

/// `now` in Unix seconds dates the passwords; without it their age is ignored.
pub fn problems(items: &[(Id, Item)], strength: &Strength, now: Option<i64>) -> HashMap<Id, Problem> {
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for (_, item) in items {
        if let Some((_, password)) = password(item) {
            *uses.entry(password).or_default() += 1;
        }
    }
    items
        .iter()
        .filter_map(|(id, item)| {
            let (entry, password) = password(item)?;
            let length = password.chars().count();
            let problem = if length < SHORT {
                Problem::Short(length)
            } else if uses[password] > 1 {
                Problem::Repeated
            } else if strength.get(id) == Some(&false) {
                Problem::Weak
            } else if now.is_some_and(|now| now - entry.password_since() > OLD) {
                Problem::Old
            } else {
                return None;
            };
            (!entry.ignored).then_some((*id, problem))
        })
        .collect()
}

fn password(item: &Item) -> Option<(&Entry, &str)> {
    match item {
        Item::Entry(entry) if entry.deleted.is_none() => match &entry.content {
            Content::Password { password, .. } if !password.is_empty() => Some((entry, password)),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::testing::login;

    #[test]
    fn finds_short_repeated_and_weak_passwords() {
        let passwords = ["abc123", "tR7#mQ2v-Lx9dK4p", "tR7#mQ2v-Lx9dK4p", "password123", "fJ4+tiE9r-Lz7hKs", ""];
        let mut items: Vec<_> =
            passwords.iter().zip(0..).map(|(password, i)| ([i; 16], login("x", password))).collect();
        let found = problems(&items, &strength(&items), None);
        assert_eq!(found.get(&[0; 16]), Some(&Problem::Short(6)));
        assert_eq!(found.get(&[1; 16]), Some(&Problem::Repeated));
        assert_eq!(found.get(&[2; 16]), Some(&Problem::Repeated));
        assert_eq!(found.get(&[3; 16]), Some(&Problem::Weak));
        assert_eq!(found.len(), 4);

        let Item::Entry(entry) = &mut items[0].1 else { unreachable!() };
        entry.ignored = true;
        assert!(!problems(&items, &strength(&items), None).contains_key(&[0; 16]));
    }

    #[test]
    fn a_password_is_old_after_a_year_whatever_else_was_edited() {
        let found = |updated, password_set, now| {
            let Item::Entry(entry) = login("x", "fJ4+tiE9r-Lz7hKs") else { unreachable!() };
            let items = [([1; 16], Item::Entry(Entry { updated, password_set, ..entry }))];
            problems(&items, &strength(&items), now).get(&[1; 16]).copied()
        };
        assert_eq!(found(0, None, Some(OLD)), None);
        assert_eq!(found(0, None, Some(OLD + 1)), Some(Problem::Old));
        assert_eq!(found(OLD, Some(0), Some(OLD + 1)), Some(Problem::Old));
        assert_eq!(found(0, Some(OLD), Some(OLD + 1)), None);
        assert_eq!(found(0, None, None), None);
    }
}

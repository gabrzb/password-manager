use std::path::Path;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::core::generator::Options;
use crate::core::health::Problem;
use crate::core::model::{Content, Entry, Id, Kind};

const MONTHS: [&str; 12] = [
    "janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro",
    "outubro", "novembro", "dezembro",
];

pub fn fold(text: &str) -> String {
    text.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}

pub fn count(n: usize, one: &str, many: &str) -> String {
    let digits = n.to_string();
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    format!("{grouped} {}", if n == 1 { one } else { many })
}

pub fn size(options: &Options) -> String {
    if options.by_words {
        count(options.words, "palavra", "palavras")
    } else {
        count(options.length, "caractere", "caracteres")
    }
}

pub fn hex(id: &Id) -> String {
    id.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn day_and_time(at: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let local = at.to_zoned_datetime(zone.clone());
    let day = day(local.date(), now.to_zoned_datetime(zone.clone()).date());
    format!("{day}, {:02}:{:02}", local.hour(), local.minute())
}

fn day(day: Date, today: Date) -> String {
    if day == today {
        return "Hoje".into();
    }
    if day.tomorrow().is_ok_and(|next| next == today) {
        return "Ontem".into();
    }
    let name = format!("{} de {}", day.day(), MONTHS[day.month() as usize - 1]);
    if day.year() == today.year() { name } else { format!("{name} de {}", day.year()) }
}

/// A warning that fits on a pin.
pub fn brief(problem: Problem) -> &'static str {
    match problem {
        Problem::Common => "Muito comum",
        Problem::Short(_) => "Curta",
        Problem::Repeated => "Repetida",
        Problem::Weak => "Fraca",
        Problem::Old => "Antiga",
    }
}

pub fn problem(problem: Problem) -> String {
    match problem {
        Problem::Common => "Muito comum".into(),
        Problem::Short(length) => format!("Curta, {}", count(length, "caractere", "caracteres")),
        Problem::Repeated => "Repetida".into(),
        Problem::Weak => "Fraca".into(),
        Problem::Old => "Mais de 1 ano sem troca".into(),
    }
}

pub fn detail(entry: &Entry) -> String {
    match &entry.content {
        Content::Password { username, .. } => username.clone(),
        Content::Wifi { security, .. } => security.clone(),
        Content::Note { text } => count(text.split_whitespace().count(), "palavra", "palavras"),
    }
}

pub fn kind_count(kind: Option<Kind>, n: usize) -> String {
    match kind {
        None => count(n, "registro", "registros"),
        Some(Kind::Password) => count(n, "senha", "senhas"),
        Some(Kind::Note) => count(n, "nota", "notas"),
        Some(Kind::Wifi) => count(n, "rede", "redes"),
    }
}

pub fn search_hint(within: &str, kind: Option<Kind>, total: usize) -> String {
    if total < 2 { "Buscar".into() } else { format!("Buscar {within} {}", kind_count(kind, total)) }
}

pub fn vault_name(path: &Path) -> String {
    path.file_stem().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

pub fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

pub fn short_path(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(inside) => inside.display().to_string(),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_accents_and_case() {
        assert_eq!(fold("Associação ÀÉ"), "associacao ae");
    }

    #[test]
    fn counts_and_days_read_naturally() {
        assert_eq!(count(1, "nota", "notas"), "1 nota");
        assert_eq!(count(1240, "palavra", "palavras"), "1.240 palavras");
        let at = |text: &str| text.parse::<Timestamp>().unwrap();
        let now = at("2026-03-01T12:00:00Z");
        let show = |text| day_and_time(at(text), now, &TimeZone::UTC);
        assert_eq!(show("2026-03-01T09:05:00Z"), "Hoje, 09:05");
        assert_eq!(show("2026-02-28T23:59:00Z"), "Ontem, 23:59");
        assert_eq!(show("2025-12-31T08:00:00Z"), "31 de dezembro de 2025, 08:00");
    }
}

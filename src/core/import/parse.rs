use csv::{ReaderBuilder, StringRecord};
use jiff::Timestamp;
use zeroize::Zeroizing;

use super::{Draft, Error, Parsed};
use crate::core::model::{Content, Entry};
use crate::core::totp::Totp;

/// Column names of one exporter, lowercase. Empty means the exporter has no such column.
struct Format {
    name: &'static str,
    site: &'static str,
    username: &'static str,
    password: &'static str,
    notes: &'static str,
    folder: &'static str,
    kind: &'static str,
    created: &'static str,
    updated: &'static str,
    totp: &'static str,
    extras: &'static [(&'static str, &'static str)],
}

const CHROME: Format = Format {
    name: "name",
    site: "url",
    username: "username",
    password: "password",
    notes: "note",
    folder: "",
    kind: "",
    created: "",
    updated: "",
    totp: "",
    extras: &[],
};
const FIREFOX: Format =
    Format { name: "", notes: "", created: "timecreated", updated: "timepasswordchanged", ..CHROME };
const SAFARI: Format = Format { name: "title", notes: "notes", totp: "otpauth", ..CHROME };
const KEEPASSXC: Format = Format {
    folder: "group",
    created: "created",
    updated: "last modified",
    totp: "totp",
    ..SAFARI
};
const BITWARDEN: Format = Format {
    site: "login_uri",
    username: "login_username",
    password: "login_password",
    notes: "notes",
    folder: "folder",
    kind: "type",
    totp: "login_totp",
    extras: &[("fields", "Campos")],
    ..CHROME
};

struct Row<'a> {
    headers: &'a [String],
    record: &'a StringRecord,
}

impl Row<'_> {
    fn get(&self, column: &str) -> &str {
        self.headers.iter().position(|h| h == column).and_then(|i| self.record.get(i)).unwrap_or("")
    }

    fn date(&self, column: &str) -> Option<i64> {
        let text = self.get(column);
        text.parse::<i64>().map(|ms| ms / 1000).ok()
            .or_else(|| text.parse::<Timestamp>().ok().map(Timestamp::as_second))
    }
}

fn detect(headers: &[String]) -> Option<&'static Format> {
    let has = |columns: &[&str]| columns.iter().all(|c| headers.iter().any(|h| h == c));
    if has(&["login_uri", "login_username", "login_password", "type", "name"]) {
        Some(&BITWARDEN)
    } else if has(&["group", "title", "username", "password", "url"]) {
        Some(&KEEPASSXC)
    } else if has(&["title", "url", "username", "password"]) {
        Some(&SAFARI)
    } else if has(&["url", "username", "password", "timepasswordchanged"]) {
        Some(&FIREFOX)
    } else if has(&["name", "url", "username", "password"]) {
        Some(&CHROME)
    } else {
        None
    }
}

pub fn parse(bytes: &[u8], now: i64) -> Result<Parsed, Error> {
    let text = std::str::from_utf8(bytes).map_err(|_| Error::NotUtf8)?;
    let mut reader = ReaderBuilder::new().from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let headers: Vec<String> = reader
        .headers()
        .map_err(|_| Error::UnknownFormat)?
        .iter()
        .map(|h| h.trim().to_lowercase())
        .collect();
    let format = detect(&headers).ok_or(Error::UnknownFormat)?;

    let mut parsed = Parsed { drafts: Vec::new(), invalid: 0 };
    for record in reader.records() {
        match record.ok().and_then(|r| draft(format, &Row { headers: &headers, record: &r }, now)) {
            Some(draft) => parsed.drafts.push(draft),
            None => parsed.invalid += 1,
        }
    }
    Ok(parsed)
}

fn draft(format: &Format, row: &Row, now: i64) -> Option<Draft> {
    let (site, username, password) = (row.get(format.site), row.get(format.username), row.get(format.password));
    let mut notes = Zeroizing::new(row.get(format.notes).to_owned());
    let mut has_extras = false;
    let mut totp = Zeroizing::new(row.get(format.totp).to_owned());
    // A code this app cannot make still reaches the user, in the notes.
    let unread = Totp::parse(&totp).is_none();
    if unread {
        totp.clear();
    }
    for (column, label) in unread.then_some(&(format.totp, "TOTP")).into_iter().chain(format.extras) {
        let value = row.get(column);
        if !value.is_empty() {
            has_extras = true;
            let line = Zeroizing::new(format!("{}{label}: {value}", if notes.is_empty() { "" } else { "\n" }));
            notes.push_str(&line);
        }
    }

    let content = match row.get(format.kind) {
        "note" => Content::Note { text: notes },
        "" | "login" if [username, password, &notes].iter().any(|v| !v.is_empty()) => Content::Password {
            username: username.into(),
            site: site.into(),
            password: Zeroizing::new(password.into()),
            notes,
            totp,
        },
        _ => return None,
    };
    let name = [row.get(format.name), host(site), username, "Sem título"].into_iter().find(|n| !n.is_empty())?;
    let updated = row.date(format.updated).unwrap_or(now);
    let folder = row.get(format.folder);
    let folder = folder.strip_prefix("Root").map_or(folder, |rest| rest.trim_start_matches('/'));
    Some(Draft {
        folder: folder.into(),
        entry: Entry {
            name: name.into(),
            folder: None,
            created: row.date(format.created).unwrap_or(updated),
            updated,
            content,
            ignored: false,
            history: Vec::new(),
            deleted: None,
            password_set: None,
        },
        has_extras,
    })
}

fn host(site: &str) -> &str {
    let rest = site.split_once("://").map_or(site, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

use jiff::Timestamp;
use rune::{TextEdit, Tx};
use zeroize::Zeroizing;

use super::state::{State, fresh_id, line};
use crate::core::generator;
use crate::core::model::{Content, Entry, Id, Item, Kind};
use crate::core::totp::Totp;

pub struct Editor {
    pub active: bool,
    pub id: Option<Id>,
    pub kind: Kind,
    pub folder: Option<Id>,
    pub name: TextEdit,
    pub detail: TextEdit,
    pub site: TextEdit,
    pub secret: TextEdit,
    pub totp: TextEdit,
    pub notes: TextEdit,
    original: Option<Entry>,
}

impl Default for Editor {
    fn default() -> Self {
        Editor {
            active: false,
            id: None,
            kind: Kind::Password,
            folder: None,
            name: line(),
            detail: line(),
            site: line(),
            secret: TextEdit::new("").secure(),
            totp: TextEdit::new("").secure(),
            notes: TextEdit::new(""),
            original: None,
        }
    }
}

fn filled(text: &str) -> TextEdit {
    let mut edit = TextEdit::new(text);
    edit.set_single_line(true);
    edit
}

impl Editor {
    pub fn blank(kind: Kind, folder: Option<Id>) -> Self {
        let mut editor = Editor { active: true, kind, folder, ..Editor::default() };
        editor.notes.set_single_line(false);
        if kind == Kind::Wifi {
            editor.detail = filled("WPA2");
        }
        editor
    }

    pub fn of(id: Id, entry: &Entry) -> Self {
        let mut editor = Editor::blank(entry.content.kind(), entry.folder);
        let (detail, site, secret, notes) = match &entry.content {
            Content::Password { username, site, password, notes, totp } => {
                editor.totp = TextEdit::new(totp.as_str()).secure();
                (username.as_str(), site.as_str(), password.as_str(), notes.as_str())
            }
            Content::Wifi { security, password, notes } => {
                (security.as_str(), "", password.as_str(), notes.as_str())
            }
            Content::Note { text } => ("", "", "", text.as_str()),
        };
        editor.id = Some(id);
        editor.name = filled(&entry.name);
        editor.detail = filled(detail);
        editor.site = filled(site);
        editor.secret = TextEdit::new(secret).secure();
        editor.notes = TextEdit::new(notes);
        editor.notes.set_single_line(false);
        editor.original = Some(entry.clone());
        editor
    }

    fn content(&self) -> Content {
        let secret = |edit: &TextEdit| Zeroizing::new(edit.text.clone());
        match self.kind {
            Kind::Password => Content::Password {
                username: self.detail.text.trim().into(),
                site: self.site.text.trim().into(),
                password: secret(&self.secret),
                notes: secret(&self.notes),
                totp: Zeroizing::new(self.totp.text.trim().into()),
            },
            Kind::Wifi => Content::Wifi {
                security: self.detail.text.trim().into(),
                password: secret(&self.secret),
                notes: secret(&self.notes),
            },
            Kind::Note => Content::Note { text: secret(&self.notes) },
        }
    }

    pub fn title(&self) -> &'static str {
        match (self.id, self.kind) {
            (None, Kind::Password) => "Nova senha",
            (None, Kind::Note) => "Nova nota",
            (None, Kind::Wifi) => "Nova rede",
            (Some(_), _) => "Editar registro",
        }
    }

    pub fn is_dirty(&self) -> bool {
        if !self.active {
            return false;
        }
        match &self.original {
            Some(entry) => {
                entry.name != self.name.text.trim()
                    || entry.folder != self.folder
                    || entry.content != self.content()
            }
            None => [&self.name, &self.site, &self.secret, &self.totp, &self.notes].iter().any(|edit| !edit.text.is_empty()),
        }
    }

    pub fn draft(&self, now: i64) -> Entry {
        let entry = self.entry(now);
        let name = if entry.name.is_empty() { "Sem título" } else { &entry.name };
        Entry { name: format!("{name} (rascunho)"), created: now, ..entry }
    }

    fn entry(&self, now: i64) -> Entry {
        let content = self.content();
        let original = self.original.as_ref();
        let kept = original.filter(|entry| entry.content.password() == content.password());
        Entry {
            name: self.name.text.trim().into(),
            folder: self.folder,
            created: original.map_or(now, |entry| entry.created),
            updated: now,
            ignored: kept.is_some_and(|entry| entry.ignored),
            password_set: Some(kept.map_or(now, Entry::password_since)),
            history: original.map_or(Vec::new(), |entry| entry.history_after(&content, now)),
            deleted: None,
            content,
        }
    }
}

impl State {
    pub fn new_entry(&mut self, kind: Kind, folder: Option<Id>, tx: &mut Tx) {
        self.editor = Editor::blank(kind, folder);
        self.notice = None;
        if let Some(session) = &mut self.session {
            session.close_entry();
            session.selected = None;
        }
        tx.focus_when_shown("name", false);
    }

    pub fn edit_entry(&mut self, id: Id, tx: &mut Tx) {
        let Some(entry) = self.session.as_ref().and_then(|session| session.entry(&id)) else {
            return;
        };
        self.editor = Editor::of(id, entry);
        self.notice = None;
        tx.focus_when_shown(if entry.content.kind() == Kind::Note { "notes" } else { "secret" }, false);
    }

    pub fn fill_generated(&mut self) {
        let options = self.session.as_ref().map_or(self.default_options(), |session| session.options);
        match generator::generate(&options) {
            Ok(password) => self.editor.secret = TextEdit::new(password.as_str()).secure().revealed(true),
            Err(e) => self.fail(e.to_string()),
        }
    }

    pub fn save_editor(&mut self, tx: &mut Tx) {
        if self.editor.name.text.trim().is_empty() {
            self.fail("Dê um nome ao registro");
            tx.focus("name", true);
            return;
        }
        let totp = self.editor.totp.text.trim();
        if self.editor.kind == Kind::Password && !totp.is_empty() && Totp::parse(totp).is_none() {
            self.fail("Chave 2FA inválida. Copie do site a chave em texto ou o link que começa com otpauth://");
            tx.focus("totp", true);
            return;
        }
        let id = match self.editor.id.map_or_else(fresh_id, Ok) {
            Ok(id) => id,
            Err(e) => return self.fail(e.to_string()),
        };
        let entry = self.editor.entry(Timestamp::now().as_second());
        if self.apply(vec![(id, Item::Entry(entry))], &[]) {
            self.editor = Editor::default();
            if let Some(session) = &mut self.session {
                session.open_entry(id, false);
            }
            self.tell("Registro salvo");
        }
    }
}

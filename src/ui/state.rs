use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use rune::{TextEdit, Tx};
use zeroize::Zeroizing;

use super::dialog::Dialog;
use super::editor::Editor;
use super::jobs::Jobs;
use crate::core::crypto;
use crate::core::generator::{self, Options};
use crate::core::health::{self, Problem, Strength};
use crate::core::model::{Content, Entry, Id, Item, Kind};
pub use crate::core::settings::Page;
use crate::core::settings::{Settings, Start};
use crate::core::vault::backup::Backup;
use crate::core::vault::{Error, Vault};

/// Longest clipboard life when the user chose "never": Rune always needs a limit.
const NEVER: Duration = Duration::from_secs(60 * 60 * 24 * 365);
const KEPT_PASSWORDS: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen {
    Vaults,
    Create,
    Login,
    Page(Page),
}


pub struct Notice {
    pub text: String,
    pub error: bool,
}

pub struct State {
    pub settings: Settings,
    pub settings_path: Option<PathBuf>,
    pub screen: Screen,
    /// The vault being opened, or the open one.
    pub path: PathBuf,
    pub session: Option<Session>,
    pub form: Form,
    pub editor: Editor,
    pub dialog: Option<Dialog>,
    pub search: TextEdit,
    pub notice: Option<Notice>,
    pub busy: bool,
    /// Grows with each screen shown, so a late answer knows it is no longer wanted.
    pub visit: u64,
    pub login_failed: bool,
    /// Whether the vault on the login screen asks for a key file.
    pub needs_key_file: bool,
    pub failures: u32,
    pub retry_at: Timestamp,
    pub last_activity: Timestamp,
    pub quitting: bool,
    pub start_on_login: bool,
    pub jobs: Jobs,
    /// Zoom of the last frame: Rune reports the window size already divided by it.
    pub zoom: Cell<f32>,
    /// Whether the last frame asked for reduced motion.
    pub still: Cell<bool>,
    /// An unlocked vault waiting for the lock to finish turning.
    pub opening: Option<(Session, Instant)>,
}

/// Inputs shared by the screens and dialogs outside the entry editor.
pub struct Form {
    pub name: TextEdit,
    pub password: TextEdit,
    pub new: TextEdit,
    pub repeat: TextEdit,
    pub key_file: Option<PathBuf>,
}

pub const BACKUP_CELLS: usize = 16;

pub struct Session {
    pub vault: Arc<Mutex<Vault>>,
    pub items: Vec<(Id, Item)>,
    strength: Strength,
    /// Filled by `rate`.
    pub problems: HashMap<Id, Problem>,
    warn_old: bool,
    pub open: Option<Id>,
    pub shown: bool,
    pub shown_at: Timestamp,
    pub hovered_line: Option<usize>,
    pub collapsed: HashSet<Option<Id>>,
    /// A folder just opened: its rows are drawn flat once, then grow.
    pub stretched: Option<Option<Id>>,
    pub drawn_flat: Cell<bool>,
    pub selected: Option<HashSet<Id>>,
    pub used: Vec<(Id, Timestamp)>,
    pub options: Options,
    pub generated: Zeroizing<String>,
    pub previous: Vec<(Zeroizing<String>, Timestamp)>,
    pub backups: Option<Vec<Backup>>,
    pub backing_up: bool,
    /// Counts backups, so each one draws a fresh pin.
    pub backup_run: usize,
    pub backup_shown: usize,
    pub backup_cells: Arc<AtomicUsize>,
    /// The key tip is being dragged and already changed the password once.
    pub trimming: bool,
    pub changed: bool,
    pub has_key_file: bool,
    pub next_backup_check: Timestamp,
}

pub fn line() -> TextEdit {
    let mut edit = TextEdit::new("");
    edit.set_single_line(true);
    edit
}

impl Default for Form {
    fn default() -> Self {
        let secret = || TextEdit::new("").secure();
        Form { name: line(), password: secret(), new: secret(), repeat: secret(), key_file: None }
    }
}

impl Form {
    pub fn reveal(&mut self, on: bool) {
        for edit in [&mut self.password, &mut self.new, &mut self.repeat] {
            edit.set_revealed(on);
        }
    }
}

impl Default for State {
    fn default() -> Self {
        State {
            settings: Settings::default(),
            settings_path: None,
            screen: Screen::Vaults,
            path: PathBuf::new(),
            session: None,
            form: Form::default(),
            editor: Editor::default(),
            dialog: None,
            search: line(),
            notice: None,
            busy: false,
            visit: 0,
            login_failed: false,
            needs_key_file: false,
            failures: 0,
            retry_at: Timestamp::UNIX_EPOCH,
            last_activity: Timestamp::now(),
            quitting: false,
            start_on_login: false,
            jobs: Jobs::default(),
            zoom: Cell::new(1.0),
            still: Cell::new(false),
            opening: None,
        }
    }
}

impl State {
    pub fn load() -> Self {
        if cfg!(feature = "inspect") {
            return State::default();
        }
        let settings_path = Settings::default_path();
        let settings = settings_path.as_deref().map(Settings::load).unwrap_or_default();
        State { settings, settings_path, ..State::default() }
    }

    pub fn save_settings(&mut self) {
        let Some(path) = &self.settings_path else { return };
        if let Err(e) = self.settings.save(path) {
            self.fail(format!("Não foi possível guardar as preferências: {e}"));
        }
    }

    pub fn tell(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice { text: text.into(), error: false });
    }

    pub fn fail(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice { text: text.into(), error: true });
    }

    pub fn show(&mut self, screen: Screen) {
        self.busy = false;
        self.visit += 1;
        self.opening = None;
        self.screen = screen;
        self.form = Form::default();
        self.dialog = None;
        self.notice = None;
        self.login_failed = false;
        self.refresh_login();
        self.search = line();
        if let Some(session) = &mut self.session {
            session.close_entry();
            session.selected = None;
            session.stretched = None;
        }
    }

    pub fn refresh_login(&mut self) {
        self.needs_key_file =
            self.screen == Screen::Login && Vault::needs_key_file(&self.path).unwrap_or(false);
    }

    pub fn choose_vault(&mut self, path: &Path, tx: &mut Tx) {
        self.path = path.into();
        self.show(Screen::Login);
        tx.focus("password", false);
    }

    pub fn enter(&mut self, mut session: Session) {
        session.rate(self.settings.warn_old_passwords);
        self.settings.remember(&self.path);
        self.save_settings();
        self.session = Some(session);
        self.failures = 0;
        self.last_activity = Timestamp::now();
        let page = match self.settings.start {
            Start::Home => Page::Home,
            Start::Passwords => Page::Kind(Kind::Password),
            Start::LastPage => self.settings.last_page,
        };
        self.show(Screen::Page(page));
        if page == Page::Generator {
            self.generate();
        }
        self.refresh_backups();
        self.drop_expired();
    }

    pub fn remember_page(&mut self) {
        if let (Start::LastPage, Screen::Page(page)) = (self.settings.start, self.screen)
            && page != self.settings.last_page
        {
            self.settings.last_page = page;
            self.save_settings();
        }
    }

    /// Writes to disk first; memory only changes when the vault accepted it.
    pub fn apply(&mut self, save: Vec<(Id, Item)>, delete: &[Id]) -> bool {
        let Some(session) = &mut self.session else { return false };
        match session.apply(save, delete) {
            Ok(()) => true,
            Err(e) => {
                self.fail(e.to_string());
                false
            }
        }
    }

    pub fn copy(&mut self, id: Id, tx: &mut Tx) {
        let Some(session) = &mut self.session else { return };
        let Some(entry) = session.entry(&id) else { return };
        let (secret, name) = match &entry.content {
            Content::Password { password, .. } | Content::Wifi { password, .. } => (password, "Senha copiada"),
            Content::Note { text } => (text, "Nota copiada"),
        };
        let secret = secret.to_string();
        session.mark_used(id);
        self.copy_secret(secret, name, tx);
    }

    pub fn copy_code(&mut self, id: Id, tx: &mut Tx) {
        let Some(session) = &mut self.session else { return };
        let Some(totp) = session.entry(&id).and_then(|entry| entry.content.totp()) else { return };
        session.mark_used(id);
        self.copy_secret(totp.code(Timestamp::now().as_second()).to_string(), "Código copiado", tx);
    }

    pub fn copy_secret(&mut self, secret: String, name: &str, tx: &mut Tx) {
        let after = self.settings.clear_copy_after_seconds;
        tx.copy_secret(secret, after.map_or(NEVER, Duration::from_secs));
        self.tell(match after {
            Some(60) => format!("{name}. Some em 1 minuto."),
            Some(seconds) => format!("{name}. Some em {seconds} segundos."),
            None => format!("{name}. Ela fica copiada até você bloquear o cofre."),
        });
    }

    pub fn default_options(&self) -> Options {
        Options {
            length: self.settings.password_length,
            lower: true,
            upper: true,
            digits: true,
            symbols: self.settings.password_symbols,
            skip_lookalikes: self.settings.password_skip_lookalikes,
            by_words: self.settings.password_by_words,
            words: self.settings.password_words,
        }
    }

    /// Cuts the key at `length`; the whole drag leaves a single password in the history.
    pub fn trim(&mut self, length: usize) {
        let Some(session) = &mut self.session else { return };
        let length = length.clamp(generator::MIN_LENGTH, generator::MAX_LENGTH);
        if length == session.options.length {
            return;
        }
        session.options.length = length;
        if std::mem::replace(&mut session.trimming, true) {
            session.generated.clear();
        }
        self.generate();
    }

    pub fn generate(&mut self) {
        let Some(session) = &mut self.session else { return };
        match generator::generate(&session.options) {
            Ok(password) => {
                session.keep_generated(password);
            }
            Err(e) => self.fail(e.to_string()),
        }
    }
}

impl Session {
    /// Slow: reads and rates every item. Call off the UI thread.
    pub fn load(vault: Vault, options: Options) -> Result<Self, Error> {
        let items = vault.items()?;
        let strength = health::strength(&items);
        Ok(Session {
            problems: HashMap::new(),
            warn_old: false,
            strength,
            has_key_file: vault.key_file().is_some(),
            items,
            vault: Arc::new(Mutex::new(vault)),
            open: None,
            shown: false,
            shown_at: Timestamp::UNIX_EPOCH,
            hovered_line: None,
            collapsed: HashSet::new(),
            stretched: None,
            drawn_flat: Cell::new(false),
            selected: None,
            used: Vec::new(),
            options,
            generated: Zeroizing::default(),
            previous: Vec::new(),
            backups: None,
            backing_up: false,
            backup_run: 0,
            backup_shown: BACKUP_CELLS,
            backup_cells: Arc::default(),
            trimming: false,
            changed: false,
            next_backup_check: Timestamp::UNIX_EPOCH,
        })
    }

    pub fn vault(&self) -> MutexGuard<'_, Vault> {
        self.vault.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn apply(&mut self, save: Vec<(Id, Item)>, delete: &[Id]) -> Result<(), Error> {
        self.vault().apply(&save, delete)?;
        self.changed = true;
        for id in delete {
            self.strength.remove(id);
        }
        self.items.retain(|(id, _)| !delete.contains(id));
        self.strength.extend(health::strength(&save));
        for (id, item) in save {
            match self.items.iter_mut().find(|(known, _)| *known == id) {
                Some((_, old)) => *old = item,
                None => self.items.push((id, item)),
            }
        }
        let live: HashSet<Id> = self.entries().map(|(id, _)| *id).collect();
        self.used.retain(|(id, _)| live.contains(id));
        if self.open.is_some_and(|id| !live.contains(&id)) {
            self.close_entry();
        }
        self.rate(self.warn_old);
        Ok(())
    }

    pub fn rate(&mut self, warn_old: bool) {
        self.warn_old = warn_old;
        let now = warn_old.then(|| Timestamp::now().as_second());
        self.problems = health::problems(&self.items, &self.strength, now);
    }

    /// The generated password being replaced joins the previous ones.
    fn keep_generated(&mut self, new: Zeroizing<String>) {
        let old = std::mem::replace(&mut self.generated, new);
        if !old.is_empty() {
            self.previous.insert(0, (old, Timestamp::now()));
            self.previous.truncate(KEPT_PASSWORDS);
        }
    }

    pub fn close_entry(&mut self) {
        self.open = None;
        self.shown = false;
    }

    /// True when the folder just opened may start growing.
    pub fn stretch(&mut self, tx: &mut Tx) -> bool {
        if self.stretched.is_none() {
            return false;
        }
        if !self.drawn_flat.take() {
            tx.wake_after(Duration::from_millis(1));
            return false;
        }
        self.stretched = None;
        tx.animated();
        true
    }

    /// The folder an entry shows under; an unknown one counts as none.
    pub fn shelf(&self, entry: &Entry) -> Option<Id> {
        entry.folder.filter(|folder| self.items.iter().any(|(id, item)| id == folder && matches!(item, Item::Folder { .. })))
    }

    pub fn open_entry(&mut self, id: Id, shown: bool) {
        self.open = Some(id);
        self.shown = shown;
        if shown {
            self.shown_at = Timestamp::now();
            self.mark_used(id);
        }
    }

    pub fn mark_used(&mut self, id: Id) {
        self.used.retain(|(known, _)| *known != id);
        self.used.insert(0, (id, Timestamp::now()));
    }

    pub fn entry(&self, id: &Id) -> Option<&Entry> {
        self.items.iter().find_map(|(known, item)| match item {
            Item::Entry(entry) if known == id => Some(entry),
            _ => None,
        })
    }

    /// Entries in use: the ones in the trash are left out.
    pub fn entries(&self) -> impl Iterator<Item = (&Id, &Entry)> {
        self.items.iter().filter_map(|(id, item)| match item {
            Item::Entry(entry) if entry.deleted.is_none() => Some((id, entry)),
            _ => None,
        })
    }

    /// Most recently deleted first.
    pub fn trash(&self) -> Vec<(Id, &Entry)> {
        let mut all: Vec<_> = self
            .items
            .iter()
            .filter_map(|(id, item)| match item {
                Item::Entry(entry) if entry.deleted.is_some() => Some((*id, entry)),
                _ => None,
            })
            .collect();
        all.sort_by_key(|(id, entry)| (std::cmp::Reverse(entry.deleted), *id));
        all
    }

    pub fn folders(&self, wanted: Kind) -> impl Iterator<Item = (&Id, &str)> {
        self.items.iter().filter_map(move |(id, item)| match item {
            Item::Folder { name, kind } if *kind == wanted => Some((id, name.as_str())),
            _ => None,
        })
    }

    pub fn total(&self, kind: Option<Kind>) -> usize {
        self.entries().filter(|(_, entry)| kind.is_none_or(|kind| entry.content.kind() == kind)).count()
    }

    /// Changes that move `ids` into `folder`, or out of any folder.
    pub fn moved(&self, ids: &HashSet<Id>, folder: Option<Id>) -> Vec<(Id, Item)> {
        self.entries()
            .filter(|(id, entry)| ids.contains(*id) && entry.folder != folder)
            .map(|(id, entry)| (*id, Item::Entry(Entry { folder, ..entry.clone() })))
            .collect()
    }
}

pub fn fresh_id() -> Result<Id, crypto::Error> {
    crypto::random_bytes()
}

impl State {
    /// Return in a single-line field.
    pub fn submit(&mut self, tx: &mut Tx) {
        if self.dialog.is_some() {
            return self.confirm(tx);
        }
        match self.screen {
            Screen::Login => self.unlock(tx),
            Screen::Create => self.create(tx),
            Screen::Page(_) if self.editor.active => self.save_editor(tx),
            _ => {}
        }
    }

    pub fn change_length(&mut self, by: i32) {
        if let Some(session) = &mut self.session {
            session.options.step(by);
        }
    }

    /// Changes how new passwords are made, here and in the generator.
    pub fn set_defaults(&mut self, change: impl FnOnce(&mut Options)) {
        let mut options = self.default_options();
        change(&mut options);
        self.settings.password_length = options.length;
        self.settings.password_symbols = options.symbols;
        self.settings.password_skip_lookalikes = options.skip_lookalikes;
        self.settings.password_by_words = options.by_words;
        self.settings.password_words = options.words;
        if let Some(session) = &mut self.session {
            session.options = options;
            // The generator page then opens with a password of the new kind.
            session.keep_generated(Zeroizing::default());
        }
        self.save_settings();
    }

    pub fn read_start(&mut self) {
        self.run(rune::login_item_status, |state, status, _| state.start_on_login = status.is_enabled());
    }

    pub fn toggle_start(&mut self) {
        let on = !self.start_on_login;
        self.run(
            move || rune::set_login_item(on),
            |state, result, _| match result {
                Ok(status) => state.start_on_login = status.is_enabled(),
                Err(e) => state.fail(format!("O sistema recusou a mudança: {e}")),
            },
        );
    }
}

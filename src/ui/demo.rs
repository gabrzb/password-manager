//! Made-up vault for snapshots and interface tests. Never part of a release build.

use zeroize::Zeroizing;

use super::state::{Session, State};
#[cfg(feature = "inspect")]
use super::state::{Page, Screen};
use crate::core::generator::Options;
use crate::core::model::{Content, Entry, Id, Item, Kind};
use crate::core::testing::{LIGHT, PASSWORD, TempDir};
use crate::core::vault::Vault;

const OPTIONS: Options = Options { length: 18, lower: true, upper: true, digits: true, symbols: true, skip_lookalikes: false, by_words: false, words: 6 };

fn id(n: u8) -> Id {
    [n; 16]
}

fn entry(name: &str, folder: Option<Id>, content: Content) -> Item {
    let password_set = Some(jiff::Timestamp::now().as_second());
    Item::Entry(Entry { name: name.into(), folder, created: 1, updated: 1_790_000_000, content, ignored: false, history: Vec::new(), deleted: None, password_set })
}

fn password(name: &str, folder: Option<Id>, username: &str, password: &str) -> Item {
    entry(name, folder, Content::Password {
        username: username.into(),
        site: format!("{}.example", name.to_lowercase().replace(' ', "")),
        password: Zeroizing::new(password.into()),
        notes: Zeroizing::default(),
        totp: Zeroizing::default(),
    })
}

pub fn items() -> Vec<(Id, Item)> {
    let (gov, home) = (Some(id(200)), Some(id(201)));
    let note = "O quadro de luz fica atrás da porta da lavanderia.\nO disjuntor 4 é o da bomba do poço.\n\nPortão da rua: 4471.";
    let wifi = |security: &str, password: &str| Content::Wifi {
        security: security.into(),
        password: Zeroizing::new(password.into()),
        notes: Zeroizing::default(),
    };
    let all = [
        (200, Item::Folder { name: "Governo".into(), kind: Kind::Password }),
        (201, Item::Folder { name: "Casa e contas".into(), kind: Kind::Password }),
        (1, password("Detran", gov, "042.118.930", "Wq7!nT2x-Kb9vR4s")),
        (2, password("Prefeitura", gov, "marina.aroeira", "abc123")),
        (3, password("Banco Inter", home, "marina@aroeira.example", "tR7#kQ2v-Lx9dK4p")),
        (4, password("Academia Vértice", home, "marina.aroeira", "jabuti-varanda-82-chuva")),
        (5, password("Correios", None, "marina.aroeira", "jabuti-varanda-82-chuva")),
        (6, password("Dropbox", None, "marina@aroeira.example", "fJ4+tiE9r-Lz7hKs")),
        (7, password("Fórum Arduino", None, "mari_solda", "password123")),
        (8, entry("Chaves da praia", None, Content::Note { text: Zeroizing::new(note.into()) })),
        (9, entry("Aroeira 5G", None, wifi("WPA2", "jabuti-Varanda-82-chuva"))),
    ];
    all.into_iter().map(|(n, item)| (id(n), item)).collect()
}

pub fn fill(state: &mut State, dir: &TempDir, items: Vec<(Id, Item)>) {
    let path = dir.0.join("Casa Aroeira.keepo");
    let mut vault = Vault::create_with(&path, PASSWORD, LIGHT).unwrap();
    vault.apply(&items, &[]).unwrap();
    state.path = path;
    state.enter(Session::load(vault, OPTIONS).unwrap());
}

#[cfg(feature = "inspect")]
pub static SCENES: &[(&str, fn(&mut State))] = &[
    ("create", |s| s.show(Screen::Create)),
    ("create-ready", |s| {
        s.show(Screen::Create);
        s.form.name = rune::TextEdit::new("Casa Aroeira");
        s.form.new = rune::TextEdit::new("jabuti-Varanda-82").secure();
        s.form.repeat = s.form.new.clone();
    }),
    ("creating", |s| {
        let session = kept_open(s, Vec::new());
        s.show(Screen::Create);
        s.form.name = rune::TextEdit::new("Casa Aroeira");
        s.unlocking.create(17);
        (s.opening, s.busy) = (Some(session), true);
    }),
    ("unlocking", |s| {
        let session = kept_open(s, items());
        s.show(Screen::Login);
        s.form.password = rune::TextEdit::new("tamanduá-li").secure();
        s.unlocking.open(11);
        (s.opening, s.busy) = (Some(session), true);
    }),
    ("login", |s| {
        s.path = "/home/marina/Documentos/Casa Aroeira.keepo".into();
        s.show(Screen::Login);
        s.form.password = rune::TextEdit::new("tamanduá-li").secure();
    }),
    ("locked", |s| {
        open_on_disk(s);
        s.session = None;
        s.show(Screen::Login);
    }),
    ("key-file", |s| {
        open_on_disk(s);
        let vault = s.session.take().unwrap().vault;
        let key = crate::core::crypto::Key::random().unwrap();
        vault.lock().unwrap().set_key_file(PASSWORD, Some(key)).unwrap();
        s.settings.remember(&s.path.clone()).key_file = Some("/run/media/marina/Pendrive/Casa Aroeira.key".into());
        s.show(Screen::Login);
    }),
    ("add-key-file", |s| {
        open(s, Page::Security);
        s.ask(super::dialog::Dialog::AddKeyFile);
    }),
    ("backingup", |s| {
        open_on_disk(s);
        s.show(Screen::Page(Page::Backup));
        s.settings.remember(&s.path.clone()).backup_folder = s.path.parent().map(Into::into);
    }),
    ("refused", |s| {
        s.path = "/home/marina/Documentos/Casa Aroeira.keepo".into();
        s.show(Screen::Login);
        s.login_failed = true;
    }),
    ("home", |s| open(s, Page::Home)),
    ("all", |s| {
        open(s, Page::All);
        s.session.as_mut().unwrap().open_entry(id(3), true);
    }),
    ("passwords", |s| {
        open_on_disk(s);
        s.show(Screen::Page(Page::Kind(Kind::Password)));
        s.session.as_mut().unwrap().collapsed.insert(None);
    }),
    ("note", |s| {
        open(s, Page::Kind(Kind::Note));
        s.session.as_mut().unwrap().open_entry(id(8), true);
    }),
    ("covered", |s| {
        open(s, Page::Kind(Kind::Note));
        s.session.as_mut().unwrap().open_entry(id(8), false);
    }),
    ("wifi", |s| {
        open(s, Page::Kind(Kind::Wifi));
        s.session.as_mut().unwrap().open_entry(id(9), true);
    }),
    ("editor", |s| {
        open(s, Page::Kind(Kind::Password));
        let entry = s.session.as_ref().unwrap().entry(&id(3)).unwrap().clone();
        s.editor = super::editor::Editor::of(id(3), &entry);
    }),
    ("generator", |s| {
        open(s, Page::Generator);
        s.generate();
        s.generate();
    }),
    ("backup", |s| {
        open(s, Page::Backup);
        s.settings.remember(&s.path.clone()).backup_folder = Some("/run/media/marina/HD externo".into());
        s.session.as_mut().unwrap().backups = Some(Vec::new());
    }),
    ("autobackup", |s| {
        open(s, Page::Backup);
        let known = s.settings.remember(&s.path.clone());
        known.backup_folder = Some("/run/media/marina/HD externo".into());
        known.automatic_backup = true;
        let session = s.session.as_mut().unwrap();
        session.backups = Some(copies(&[0, 1, 2, 3, 4, 5, 6, 11, 18]));
        session.next_backup_check = jiff::Timestamp::now() + jiff::SignedDuration::from_hours(1);
    }),
    ("manycopies", |s| {
        open(s, Page::Backup);
        s.settings.remember(&s.path.clone()).backup_folder = Some("/run/media/marina/HD externo".into());
        let session = s.session.as_mut().unwrap();
        session.backups = Some(copies(&[0, 1, 2, 3, 4, 5, 6, 9, 16, 23, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300]));
        session.backup_open = session.backups.as_ref().unwrap().get(3).map(|copy| copy.taken);
    }),
    ("nobackup", |s| open(s, Page::Backup)),
    ("security", |s| open(s, Page::Security)),
    ("one-time-code", |s| {
        open_on_disk(s);
        let mut entry = s.session.as_ref().unwrap().entry(&id(3)).unwrap().clone();
        if let Content::Password { totp, .. } = &mut entry.content {
            *totp = Zeroizing::new("GEZDGNBVGY3TQOJQ".into());
        }
        s.apply(vec![(id(3), Item::Entry(entry))], &[]);
        s.show(Screen::Page(Page::Kind(Kind::Password)));
        s.session.as_mut().unwrap().open_entry(id(3), false);
    }),
    ("old-password", |s| {
        open_on_disk(s);
        let mut entry = s.session.as_ref().unwrap().entry(&id(3)).unwrap().clone();
        entry.password_set = Some(1_700_000_000);
        s.apply(vec![(id(3), Item::Entry(entry))], &[]);
        s.show(Screen::Page(Page::Security));
        s.session.as_mut().unwrap().open_entry(id(3), false);
    }),
    ("preferences", |s| open(s, Page::Preferences)),
    ("security-settings", |s| {
        open(s, Page::Preferences);
        s.security_settings = true;
    }),
    ("dialog", |s| {
        open(s, Page::All);
        s.ask(super::dialog::Dialog::DeleteEntry(id(3)));
    }),
    ("large", |s| {
        s.settings.text_size = 20;
        open(s, Page::All);
        s.session.as_mut().unwrap().open_entry(id(3), true);
    }),
    ("move", |s| {
        open(s, Page::Kind(Kind::Password));
        s.session.as_mut().unwrap().selected = Some([id(1), id(5)].into());
        s.ask(super::dialog::Dialog::MoveTo(Kind::Password));
    }),
    ("words", |s| {
        open(s, Page::Generator);
        s.session.as_mut().unwrap().options.by_words = true;
        s.generate();
    }),
    ("manywords", |s| {
        open(s, Page::Generator);
        let options = &mut s.session.as_mut().unwrap().options;
        (options.by_words, options.words) = (true, 9);
        s.generate();
    }),
    ("longkey", |s| {
        open(s, Page::Generator);
        s.session.as_mut().unwrap().options.length = 64;
        s.generate();
    }),
    ("vaults", |s| {
        for path in ["/home/marina/Trabalho.keepo", "/home/marina/Documentos/Casa Aroeira.keepo"] {
            s.settings.remember(std::path::Path::new(path));
        }
        s.show(Screen::Vaults);
    }),
    ("first", |s| {
        s.settings.vaults.clear();
        s.show(Screen::Vaults);
    }),
    ("empty", |s| open_empty(s, Page::All)),
    ("empty-home", |s| open_empty(s, Page::Home)),
    ("empty-passwords", |s| open_empty(s, Page::Kind(Kind::Password))),
    ("empty-notes", |s| open_empty(s, Page::Kind(Kind::Note))),
    ("empty-wifi", |s| open_empty(s, Page::Kind(Kind::Wifi))),
    ("empty-security", |s| open_empty(s, Page::Security)),
    ("trash", |s| {
        open_on_disk(s);
        for n in [2, 7, 8] {
            s.trash_entry(id(n));
        }
        s.show(Screen::Page(Page::Trash));
    }),
    ("empty-trash", |s| open_empty(s, Page::Trash)),
    ("info-security", |s| {
        open(s, Page::Security);
        s.ask(super::dialog::Dialog::Info);
    }),
    ("info-generator", |s| {
        open(s, Page::Generator);
        s.ask(super::dialog::Dialog::Info);
    }),
    ("history", |s| {
        open_with_history(s);
        s.session.as_mut().unwrap().open_entry(id(3), false);
    }),
    ("history-open", |s| {
        open_with_history(s);
        s.ask(super::dialog::Dialog::History(id(3)));
    }),
    ("empty-search", |s| {
        open(s, Page::All);
        s.search = super::state::line();
        s.search.text = "zzz".into();
    }),
];

#[cfg(feature = "inspect")]
fn copies(days: &[i64]) -> Vec<crate::core::vault::backup::Backup> {
    use crate::core::vault::backup::{Backup, State};
    let now = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::system());
    let today = now.date().at(9, 0, 0, 0).to_zoned_datetime(now.time_zone().clone()).unwrap().timestamp();
    let copy = |(k, days): (usize, &i64)| Backup {
        path: format!("{k}.keepo").into(),
        taken: today - jiff::SignedDuration::from_hours(24 * days),
        state: if *days == 9 { State::Corrupt } else { State::Intact { entries: 9 - k / 4 } },
    };
    days.iter().enumerate().map(copy).collect()
}

#[cfg(feature = "inspect")]
fn open_on_disk(state: &mut State) {
    fill(state, Box::leak(Box::new(TempDir::new())), items());
}

#[cfg(feature = "inspect")]
fn kept_open(state: &mut State, items: Vec<(Id, Item)>) -> Session {
    fill(state, Box::leak(Box::new(TempDir::new())), items);
    state.session.take().unwrap()
}

#[cfg(feature = "inspect")]
fn open(state: &mut State, page: Page) {
    fill(state, &TempDir::new(), items());
    state.show(Screen::Page(page));
}

#[cfg(feature = "inspect")]
fn open_empty(state: &mut State, page: Page) {
    fill(state, &TempDir::new(), Vec::new());
    state.show(Screen::Page(page));
}

#[cfg(feature = "inspect")]
fn open_with_history(state: &mut State) {
    use crate::core::model::OldPassword;
    open_on_disk(state);
    let mut entry = state.session.as_ref().unwrap().entry(&id(3)).unwrap().clone();
    for until in [1_781_000_000, 1_750_000_000] {
        entry.history.push(OldPassword { password: Zeroizing::new("antiga".into()), until });
    }
    state.apply(vec![(id(3), Item::Entry(entry))], &[]);
    state.show(Screen::Page(Page::Kind(Kind::Password)));
}

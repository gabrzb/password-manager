use std::fs;
use std::time::{Duration, Instant};

use jiff::{SignedDuration, Timestamp};
use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};
use zeroize::Zeroizing;

use super::dialog::Dialog;
use super::state::{Page, Screen, State};
use super::{demo, screens, spec, view};
use crate::core::model::{Content, Item, Kind};
use crate::core::settings::{Order, Settings, Start, Theme};
use crate::core::testing::{LIGHT, OTHER, PASSWORD, TempDir};
use crate::core::vault::Vault;
use crate::core::vault::retention::Keep;

struct App {
    rt: Runtime<State>,
    dir: TempDir,
    clock: f64,
}

impl App {
    fn new() -> Self {
        let dir = TempDir::new();
        let state = State { settings_path: Some(dir.0.join("settings.json")), ..State::default() };
        let mut app = App { rt: Runtime::new(state, view, (1280.0, 760.0), Env::new(true, 1.0)), dir, clock: 0.0 };
        app.frame();
        app
    }

    fn open(items: Vec<(crate::core::model::Id, Item)>) -> Self {
        let mut app = App::new();
        let App { rt, dir, .. } = &mut app;
        rt.update(|s, _| demo::fill(s, dir, items));
        app.settle();
        app
    }

    fn state(&self) -> &State {
        &self.rt.state
    }

    fn frame(&mut self) {
        for _ in 0..3 {
            self.rt.frame(1.0);
        }
    }

    fn settle(&mut self) {
        let start = Instant::now();
        loop {
            self.poll();
            self.frame();
            let state = self.state();
            if state.jobs.running == 0 && state.opening.is_none() && !state.unlocking.covers_page() {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(30), "a job never finished");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn poll(&mut self) {
        let poll = spec().poll.unwrap();
        self.clock += 0.02;
        let clock = self.clock;
        self.rt.update(move |s, tx| {
            poll(s, clock, tx);
        });
    }

    fn unlock_until_it_turns(&mut self) {
        self.type_into("password", PASSWORD);
        self.press(Key::Enter);
        let start = Instant::now();
        while self.state().opening.is_none() {
            assert!(start.elapsed() < Duration::from_secs(30), "the vault never opened");
            self.poll();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn film(&mut self, key: &str, frames: usize) -> Vec<[f32; 4]> {
        (0..frames)
            .filter_map(|_| {
                self.rt.frame(0.02);
                self.rt.presented(key).map(|shown| shown.0)
            })
            .collect()
    }

    fn click(&mut self, key: &str) {
        let (x, y) = self.rt.find(key).unwrap_or_else(|| panic!("no {key}"));
        self.rt.pointer_down(x, y);
        self.rt.pointer_up(x, y);
        self.frame();
    }

    fn press(&mut self, key: Key) {
        self.rt.key(KeyEvent { key, mods: Mods::default() });
        self.frame();
    }

    fn type_into(&mut self, key: &str, text: &str) {
        self.click(key);
        self.press(Key::Text(text.into()));
    }

    fn notice(&self) -> &str {
        self.state().notice.as_ref().map_or("", |notice| &notice.text)
    }
}

#[test]
fn every_page_draws_with_an_empty_and_a_full_vault() {
    for items in [Vec::new(), demo::items()] {
        let mut app = App::open(items);
        for page in [
            Page::Home,
            Page::All,
            Page::Kind(Kind::Password),
            Page::Kind(Kind::Note),
            Page::Kind(Kind::Wifi),
            Page::Generator,
            Page::Backup,
            Page::Security,
            Page::Preferences,
        ] {
            app.rt.update(move |s, tx| s.go(Screen::Page(page), tx));
            app.frame();
            assert_eq!(app.state().screen, Screen::Page(page));
            assert!(app.rt.find("sidebar").is_some());
        }
    }
}

#[test]
fn unlocks_by_typing_and_forgets_everything_on_lock() {
    let mut app = App::open(demo::items());
    app.click("lock");
    assert_eq!(app.state().screen, Screen::Login);
    assert!(app.state().session.is_none());

    app.type_into("password", OTHER);
    app.press(Key::Enter);
    app.settle();
    assert!(app.state().session.is_none() && app.state().login_failed);
    assert!(app.state().form.password.text.is_empty());

    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    app.settle();
    assert_eq!(app.state().screen, Screen::Page(Page::Home));
    assert_eq!(app.state().session.as_ref().unwrap().total(None), 9);
}

#[test]
fn repeated_mistakes_make_the_user_wait() {
    let mut app = App::open(Vec::new());
    app.click("lock");
    for _ in 0..3 {
        app.type_into("password", OTHER);
        app.press(Key::Enter);
        app.settle();
    }
    assert!(app.state().seconds_to_retry() > 0);
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    assert_eq!(app.state().jobs.running, 0, "no attempt may start during the wait");
}

#[test]
fn creates_edits_and_deletes_an_entry_with_the_interface() {
    let mut app = App::open(Vec::new());
    app.rt.update(|s, tx| s.go(Screen::Page(Page::Kind(Kind::Password)), tx));
    app.frame();
    app.click("new");
    app.click("save");
    assert_eq!(app.notice(), "Dê um nome ao registro");
    app.type_into("name", "Gmail");
    app.type_into("secret", "tR7#kQ2v-Lx9dK4p");
    app.type_into("notes", "um");
    app.press(Key::Enter);
    app.press(Key::Text("dois".into()));
    app.click("save");
    let path = app.state().path.clone();
    let session = app.state().session.as_ref().unwrap();
    let (id, entry) = session.entries().next().unwrap();
    let id = *id;
    assert_eq!(entry.name, "Gmail");
    assert!(matches!(&entry.content, Content::Password { password, notes, .. }
        if password.as_str() == "tR7#kQ2v-Lx9dK4p" && notes.as_str() == "um\ndois"));

    app.click("opened-edit");
    app.click("editor-generate");
    app.click("save");
    let on_disk = Vault::open(&path, PASSWORD).unwrap().items().unwrap();
    assert_eq!(on_disk.len(), 1);
    let Item::Entry(entry) = &on_disk[0].1 else { panic!() };
    assert!(matches!(&entry.content, Content::Password { password, .. } if password.len() == 18));

    app.rt.update(move |s, _| s.session.as_mut().unwrap().open_entry(id, false));
    app.frame();
    app.click("opened-delete");
    app.click("dialog-confirm");
    let left = Vault::open(&path, PASSWORD).unwrap().items().unwrap();
    assert!(matches!(left.as_slice(), [(_, Item::Entry(entry))] if entry.deleted.is_some()));
}

#[test]
fn unsaved_work_is_not_dropped_without_asking() {
    let mut app = App::open(demo::items());
    app.click("new");
    app.type_into("name", "Rascunho");
    app.click("page-Backup");
    assert!(app.state().editor.active && app.state().dialog.is_some());
    app.press(Key::Escape);
    assert!(app.state().editor.active && app.state().dialog.is_none());
    app.click("page-Backup");
    app.click("dialog-confirm");
    assert_eq!(app.state().screen, Screen::Page(Page::Backup));
}

#[test]
fn backup_only_runs_on_its_own_after_the_user_turns_it_on() {
    let mut app = App::open(demo::items());
    let folder = app.dir.0.join("backups");
    fs::create_dir(&folder).unwrap();
    let count = |folder: &std::path::Path| fs::read_dir(folder).unwrap().count();

    let chosen = folder.clone();
    app.rt.update(move |s, _| {
        s.settings.remember(&s.path.clone()).backup_folder = Some(chosen);
        s.session.as_mut().unwrap().changed = true;
        s.refresh_backups();
    });
    app.settle();
    app.settle();
    app.rt.update(|s, tx| assert!(s.request_quit(tx)));
    app.settle();
    assert_eq!(count(&folder), 0);

    app.rt.update(|s, _| s.quitting = false);
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    app.settle();
    app.rt.update(|s, tx| s.go(Screen::Page(Page::Backup), tx));
    app.settle();
    app.click("backup");
    app.settle();
    assert_eq!(count(&folder), 1);

    app.click("automatic");
    assert!(app.state().automatic_backup());
    let saved = Settings::load(&app.dir.0.join("settings.json"));
    assert!(saved.vaults[0].automatic_backup);
    app.settle();
    app.click("backup-hour-less");
    app.click("backup-keep-1 mês");
    let saved = Settings::load(&app.dir.0.join("settings.json"));
    assert_eq!((saved.vaults[0].backup_hour, saved.vaults[0].backup_keep), (8, Keep::Month));
    app.settle();
    let before = count(&folder);
    std::thread::sleep(Duration::from_millis(1100));
    app.rt.update(|s, tx| {
        s.session.as_mut().unwrap().changed = true;
        assert!(!s.request_quit(tx), "quitting waits for the backup");
    });
    app.settle();
    assert_eq!(count(&folder), before + 1);
}

#[test]
fn a_change_made_during_a_backup_is_backed_up_on_close() {
    let mut app = App::open(demo::items());
    let folder = app.dir.0.join("backups");
    fs::create_dir(&folder).unwrap();
    let chosen = folder.clone();
    app.rt.update(move |s, _| {
        let known = s.settings.remember(&s.path.clone());
        (known.backup_folder, known.automatic_backup) = (Some(chosen), true);
        s.back_up(false);
        let running = s.jobs.running;
        assert!(s.back_up_on_close());
        assert_eq!(s.jobs.running, running, "nothing changed since the backup began");
        std::thread::sleep(Duration::from_millis(1100));
        assert!(s.trash_entry([3; 16]));
        assert!(s.back_up_on_close());
        assert_eq!(s.jobs.running, running + 1);
    });
    app.settle();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
}

#[test]
fn a_failed_backup_is_reported_and_does_not_trap_the_user() {
    let mut app = App::open(demo::items());
    let missing = app.dir.0.join("unplugged");
    app.rt.update(move |s, tx| {
        let known = s.settings.remember(&s.path.clone());
        known.backup_folder = Some(missing);
        known.automatic_backup = true;
        s.session.as_mut().unwrap().changed = true;
        assert!(!s.request_quit(tx));
    });
    app.settle();
    assert!(app.notice().contains("não foi gravado"), "{}", app.notice());
    app.rt.update(|s, tx| assert!(s.request_quit(tx)));
}

#[test]
fn locks_after_the_idle_time() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, _| {
        s.settings.lock_after_minutes = None;
        s.last_activity = Timestamp::now() - SignedDuration::from_hours(24);
    });
    app.settle();
    assert!(app.state().session.is_some(), "never means never");
    app.rt.update(|s, _| {
        s.settings.lock_after_minutes = Some(5);
        s.last_activity = Timestamp::now() - SignedDuration::from_mins(4);
    });
    app.settle();
    assert!(app.state().session.is_some());
    app.rt.update(|s, _| s.last_activity = Timestamp::now() - SignedDuration::from_mins(5));
    app.settle();
    assert!(app.state().session.is_none());
}

#[test]
fn imports_a_csv_after_showing_the_numbers() {
    let mut app = App::open(demo::items());
    let csv = app.dir.0.join("chrome.csv");
    fs::write(&csv, "name,url,username,password,note\nNovo,https://novo.example,ana,Zk4!uT8p-Wm3xQ,\n").unwrap();
    app.rt.update(move |s, _| s.read_csv(rune::FileHandle::from_path(csv)));
    app.settle();
    assert_eq!(app.state().session.as_ref().unwrap().total(None), 9);
    app.click("dialog-confirm");
    assert_eq!(app.state().session.as_ref().unwrap().total(None), 10);
    assert!(app.notice().contains("apague o arquivo"));
}

#[test]
fn deleting_a_folder_keeps_its_entries() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, _| s.ask(super::dialog::Dialog::DeleteFolder([200; 16], Kind::Password)));
    app.frame();
    app.click("dialog-confirm");
    let session = app.state().session.as_ref().unwrap();
    assert_eq!(session.total(None), 9);
    assert!(session.entry(&[1; 16]).unwrap().folder.is_none());
}

#[test]
fn changes_the_master_password_and_restores_an_old_backup() {
    let mut app = App::open(demo::items());
    let backup = {
        let session = app.state().session.as_ref().unwrap();
        session.vault().back_up(&app.dir.0, Timestamp::now()).unwrap()
    };
    app.rt.update(|s, _| {
        s.ask(super::dialog::Dialog::ChangePassword);
        s.form.password = TextEdit::new(PASSWORD).secure();
        s.form.new = TextEdit::new(OTHER).secure();
        s.form.repeat = TextEdit::new(OTHER).secure();
    });
    app.frame();
    app.click("dialog-confirm");
    app.settle();
    let path = app.state().path.clone();
    assert!(Vault::open(&path, OTHER).is_ok() && Vault::open(&path, PASSWORD).is_err());

    app.rt.update(move |s, _| {
        s.ask_restore(backup);
        s.form.password = TextEdit::new(PASSWORD).secure();
    });
    app.frame();
    app.click("dialog-confirm");
    app.settle();
    assert_eq!(app.state().screen, Screen::Login);
    assert!(app.notice().contains("O cofre anterior ficou em"), "{}", app.notice());
    assert!(Vault::open(&path, PASSWORD).is_ok());
}

#[test]
fn deleting_a_vault_asks_for_its_name_and_forgets_it() {
    let mut app = App::open(demo::items());
    let path = app.state().path.clone();
    let delete = |app: &mut App, name: &'static str| {
        app.rt.update(move |s, _| {
            s.ask(Dialog::DeleteVault);
            s.form.name = TextEdit::new(name);
        });
        app.frame();
        app.click("dialog-confirm");
        app.settle();
    };
    delete(&mut app, "Outro");
    assert!(path.exists() && app.state().session.is_some());
    delete(&mut app, "Casa Aroeira");
    assert!(!path.exists() && app.state().session.is_none() && !app.state().busy);
    assert_eq!(app.state().screen, Screen::Vaults);
    assert!(app.state().settings.vaults.is_empty());
}

#[test]
fn the_accessibility_tree_never_holds_a_secret() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| {
        s.go(Screen::Page(Page::All), tx);
        s.session.as_mut().unwrap().open_entry([3; 16], true);
    });
    app.frame();
    let tree = format!("{:?}", app.rt.accessibility_tree());
    assert!(tree.contains("Banco Inter"));
    assert!(!tree.contains("tR7#kQ2v"));
}

#[test]
fn a_large_vault_only_builds_the_visible_rows() {
    let items = (0..2000_u32).map(|n| {
        let mut id = [0; 16];
        id[..4].copy_from_slice(&n.to_le_bytes());
        let mut item = crate::core::testing::login(&format!("Site {n}"), "x");
        if let Item::Entry(entry) = &mut item {
            entry.content = Content::Note { text: Zeroizing::new("texto".into()) };
        }
        (id, item)
    });
    let mut app = App::open(items.collect());
    app.rt.update(|s, tx| s.go(Screen::Page(Page::All), tx));
    let start = Instant::now();
    app.frame();
    assert!(app.rt.elements().len() < 2000, "{}", app.rt.elements().len());
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_new_vault_needs_a_strong_password_typed_twice() {
    let mut app = App::new();
    app.click("create");
    app.type_into("name", "Casa");
    app.type_into("new", "123456");
    let ticked = |app: &App| {
        let labels = app.rt.elements().into_iter().filter_map(|shown| shown.label);
        labels.filter(|label| label.ends_with(": cumprido")).collect::<Vec<_>>()
    };
    assert_eq!(ticked(&app), ["Número: cumprido"]);
    app.click("save");
    assert!(app.notice().starts_with("Senha fraca"));
    let target = app.dir.0.join("nova");
    let _ = Vault::create_with(&app.dir.0.join("outro.keepo"), PASSWORD, LIGHT).unwrap();
    app.rt.update(move |s, _| {
        s.form.new = TextEdit::new(PASSWORD).secure();
        s.create_at(target);
    });
    app.settle();
    assert_eq!(app.state().path, app.dir.0.join("nova.keepo"));
    assert_eq!(app.state().screen, Screen::Page(Page::Home));
}

#[test]
fn larger_text_grows_only_as_far_as_the_window_allows() {
    for (size, text, zoom) in [((1100.0, 660.0), 20, 1.0), ((1920.0, 1080.0), 20, 20.0 / 14.0), ((1920.0, 1080.0), 12, 12.0 / 14.0)] {
        let dir = TempDir::new();
        let mut state = State::default();
        state.settings.text_size = text;
        demo::fill(&mut state, &dir, demo::items());
        let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
        for frame in 0..4 {
            rt.frame(f64::from(frame));
            assert!((rt.zoom() - zoom).abs() < 0.001, "{size:?} {text}: {} on frame {frame}", rt.zoom());
        }
    }
}

#[test]
fn the_whole_page_is_reachable_with_the_keyboard() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| s.go(Screen::Page(Page::All), tx));
    app.frame();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..80 {
        app.press(Key::Tab);
        seen.extend(app.rt.elements().into_iter().filter(|e| e.focused).filter_map(|e| e.key));
    }
    for key in ["page-Geral", "page-Backup", "lock", "search", "new", "name-pin", "copy"] {
        assert!(seen.contains(key), "{key} is not reachable: {seen:?}");
    }
}

#[test]
fn locking_with_unsaved_work_keeps_a_draft_and_the_original() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| {
        s.edit_entry([3; 16], tx);
        s.editor.secret = TextEdit::new("metade").secure();
        s.last_activity = Timestamp::now() - SignedDuration::from_mins(5);
    });
    let path = app.state().path.clone();
    app.settle();
    assert!(app.state().session.is_none());
    let items = Vault::open(&path, PASSWORD).unwrap().items().unwrap();
    let find = |wanted: &str| {
        items.iter().find_map(|(_, item)| match item {
            Item::Entry(entry) if entry.name == wanted => match &entry.content {
                Content::Password { password, .. } => Some(password.to_string()),
                _ => None,
            },
            _ => None,
        })
    };
    assert_eq!(find("Banco Inter").as_deref(), Some("tR7#kQ2v-Lx9dK4p"));
    assert_eq!(find("Banco Inter (rascunho)").as_deref(), Some("metade"));
}

#[test]
fn leaving_while_a_vault_opens_drops_the_result() {
    let mut app = App::open(demo::items());
    app.click("lock");
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    app.poll();
    app.frame();
    app.click("other");
    app.settle();
    assert!(app.state().session.is_none() && !app.state().busy);
    assert_eq!(app.state().screen, Screen::Vaults);
}

#[test]
fn a_shutdown_waits_for_the_last_backup() {
    let mut app = App::open(demo::items());
    let folder = app.dir.0.join("backups");
    fs::create_dir(&folder).unwrap();
    let chosen = folder.clone();
    app.rt.update(move |s, tx| {
        let known = s.settings.remember(&s.path.clone());
        known.backup_folder = Some(chosen);
        known.automatic_backup = true;
        s.session.as_mut().unwrap().changed = true;
        assert!(!s.request_quit(tx));
        s.wait_for_jobs(Duration::from_secs(10), tx);
    });
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
}

#[test]
fn moving_the_pointer_counts_as_use() {
    let mut app = App::open(demo::items());
    let old = Timestamp::now() - SignedDuration::from_mins(3);
    app.rt.update(move |s, _| s.last_activity = old);
    app.frame();
    let (x, y) = app.rt.find("page-Backup").unwrap();
    app.rt.pointer_move(x, y);
    app.frame();
    assert!(app.state().last_activity > old);
}

fn steps(film: &[[f32; 4]], side: usize) -> usize {
    let mut values: Vec<i32> = film.iter().map(|rect| (rect[side] * 4.0) as i32).collect();
    values.dedup();
    values.len()
}

fn still(app: &mut App) {
    app.rt.update(|s, _| s.settings.reduce_motion = true);
    app.frame();
}

#[test]
fn typing_slides_the_key_in_and_reduced_motion_puts_it_in_place() {
    for reduced in [false, true] {
        let mut app = App::open(Vec::new());
        app.click("lock");
        if reduced {
            still(&mut app);
        }
        app.type_into("password", "a");
        app.poll();
        let key = app.state().unlocking.pose().key;
        assert!(key > 0.0 && (key == 1.0) == reduced, "{key}");
    }
}

#[test]
fn the_right_password_turns_the_lock_before_the_vault_shows() {
    let mut app = App::open(Vec::new());
    app.click("lock");
    app.unlock_until_it_turns();
    for _ in 0..25 {
        app.poll();
    }
    assert!(app.state().unlocking.pose().turn > 0.3);
    assert_eq!(app.state().screen, Screen::Login);
    app.settle();
    assert_eq!(app.state().screen, Screen::Page(Page::Home));
    assert!(app.state().unlocking.arriving() > 0.0, "the big key is still on its way");

    app.click("lock");
    still(&mut app);
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    while app.state().jobs.running > 0 {
        app.poll();
    }
    assert!(app.state().session.is_some(), "reduced motion opens at once");
}

#[test]
fn a_click_or_a_key_skips_the_unlocking() {
    let mut app = App::open(Vec::new());
    app.click("lock");
    app.unlock_until_it_turns();
    app.frame();
    app.click("lock-scene");
    assert_eq!(app.state().screen, Screen::Page(Page::Home));
    assert!(!app.state().unlocking.covers_page());

    app.click("lock");
    app.unlock_until_it_turns();
    while app.state().session.is_none() {
        app.poll();
    }
    app.frame();
    assert!(app.state().unlocking.covers_page());
    app.rt.update(|s, tx| {
        assert!(s.skip_unlocking(tx) && !s.skip_unlocking(tx), "later keys reach the page");
    });
    app.frame();
    assert!(app.rt.find("film").is_none());
}

#[test]
fn a_vault_never_opens_after_the_computer_locks() {
    let mut app = App::open(demo::items());
    app.click("lock");
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    assert!(app.state().busy && app.state().session.is_none());
    app.rt.update(|s, tx| s.computer_locked(tx));
    app.settle();
    assert!(app.state().session.is_none() && !app.state().busy);
    assert_eq!(app.state().screen, Screen::Login);
    assert!(app.state().form.password.text.is_empty());

    app.unlock_until_it_turns();
    app.rt.update(|s, tx| s.computer_locked(tx));
    app.settle();
    assert!(app.state().session.is_none());

    let target = app.dir.0.join("nova.keepo");
    let created = target.clone();
    app.rt.update(move |s, tx| {
        s.show(Screen::Create);
        s.form.new = TextEdit::new(PASSWORD).secure();
        s.create_at(created);
        s.computer_locked(tx);
    });
    app.settle();
    assert!(app.state().session.is_none() && target.exists());
    assert_eq!(app.state().screen, Screen::Vaults);
    assert_eq!(app.state().settings.vaults[0].path, target);
}

#[test]
fn leaving_while_the_lock_turns_forgets_the_vault() {
    let mut app = App::open(Vec::new());
    app.click("lock");
    app.unlock_until_it_turns();
    app.frame();
    app.click("other");
    app.settle();
    assert!(app.state().session.is_none() && !app.state().busy);
    assert_eq!(app.state().screen, Screen::Vaults);
}

#[test]
fn rows_slide_in_from_the_edge_and_folders_stretch() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| s.go(Screen::Page(Page::Kind(Kind::Password)), tx));
    let film = app.film("pin-holder", 20);
    assert!(film[0][0] < film[19][0] - 100.0 && steps(&film, 0) > 3, "{film:?}");
    app.frame();

    let key = |n: u8| format!("entry-{}", super::format::hex(&[n; 16]));
    let place = app.rt.presented(&key(1)).unwrap().0;
    app.click("folder-toggle");
    app.rt.update(|_, _| {});
    app.frame();
    let closed = app.rt.presented(&key(1)).unwrap().0;
    assert!(closed[1] < place[1]);
    let (x, y) = app.rt.find("folder-toggle").unwrap();
    app.rt.pointer_down(x, y);
    app.rt.pointer_up(x, y);
    let poll = spec().poll.unwrap();
    let mut heights = Vec::new();
    for _ in 0..25 {
        heights.extend(app.film(&key(4), 1));
        app.rt.update(move |s, tx| {
            poll(s, 0.0, tx);
        });
    }
    assert!(steps(&heights, 3) > 3, "{heights:?}");

    app.frame();
    app.rt.update(|s, tx| {
        tx.animated();
        s.move_entries(&[[1; 16]].into(), None);
    });
    let film = app.film(&key(1), 25);
    assert!(steps(&film, 1) > 3, "{film:?}");
}

#[test]
fn a_running_backup_fills_its_line() {
    let mut app = App::open(demo::items());
    let folder = app.dir.0.join("backups");
    fs::create_dir(&folder).unwrap();
    app.rt.update(move |s, tx| {
        s.settings.remember(&s.path.clone()).backup_folder = Some(folder);
        s.go(Screen::Page(Page::Backup), tx);
    });
    app.settle();
    let (x, y) = app.rt.find("backup").unwrap();
    app.rt.pointer_down(x, y);
    app.rt.pointer_up(x, y);
    app.rt.frame(0.02);
    let poll = spec().poll.unwrap();
    while app.state().jobs.running > 0 {
        app.rt.update(move |s, tx| {
            poll(s, 0.0, tx);
        });
    }
    let film = app.film("filled", 30);
    assert!(steps(&film, 2) > 3, "{film:?}");
    assert_eq!(app.state().session.as_ref().unwrap().backup_shown, 16);
}

#[test]
fn choosing_a_copy_moves_its_restore_button() {
    use crate::core::vault::backup::{Backup, State as Copy};
    let mut app = App::open(demo::items());
    let folder = app.dir.0.clone();
    let taken = |hours: i64| Timestamp::from_second(1_790_000_000).unwrap() - SignedDuration::from_hours(hours);
    app.rt.update(move |s, tx| {
        s.settings.remember(&s.path.clone()).backup_folder = Some(folder);
        s.go(Screen::Page(Page::Backup), tx);
        let copy = |hours: i64| Backup { path: "x".into(), taken: taken(hours), state: Copy::Intact { entries: 1 } };
        s.session.as_mut().unwrap().backups = Some(vec![copy(48), copy(0), copy(24)]);
    });
    app.frame();
    let row = |hours: i64, part: &str| format!("backup-{}{part}", taken(hours).as_second());
    assert!(app.rt.find(&row(0, "/restore")).is_some(), "the newest copy is in front");
    app.click(&row(24, ""));
    assert!(app.rt.find(&row(24, "/restore")).is_some() && app.rt.find(&row(0, "/restore")).is_none());
    assert!(app.rt.find(&row(0, "")).unwrap().1 < app.rt.find(&row(24, "")).unwrap().1);
}

#[test]
fn turning_the_dial_changes_the_length_and_keeps_one_password() {
    use crate::core::generator::{MAX_LENGTH, MAX_WORDS, MIN_LENGTH};
    for (text_size, by_words) in [(14, false), (20, false), (14, true)] {
        let mut app = App::open(Vec::new());
        app.rt.update(move |s, tx| {
            s.settings.text_size = text_size;
            s.session.as_mut().unwrap().options.by_words = by_words;
            s.go(Screen::Page(Page::Generator), tx);
            s.generate();
        });
        app.frame();
        let size = |app: &App| {
            let options = app.state().session.as_ref().unwrap().options;
            if by_words { options.words } else { options.length }
        };
        let dial = super::components::Dial::on_page();
        let left = app.rt.presented("machine").unwrap().0[0];
        // Drags the scale by its rim, in degrees, and tells how many passwords that kept.
        let mut turn = |from: i32, to: i32| {
            let at = |degree: i32| {
                let [x, y] = dial.on_scale((degree as f32).to_radians());
                (left + x, y)
            };
            let kept = |app: &App| app.state().session.as_ref().unwrap().previous.len();
            let before = kept(&app);
            app.rt.pointer_down(at(from).0, at(from).1);
            for k in 1..=20 {
                let (x, y) = at(from + (to - from) * k / 20);
                app.rt.pointer_move(x, y);
                app.frame();
            }
            app.rt.pointer_up(at(to).0, at(to).1);
            app.frame();
            let session = app.state().session.as_ref().unwrap();
            assert!(!session.trimming && session.dial == 0.0);
            (size(&app), kept(&app) - before)
        };
        if by_words {
            assert_eq!(turn(20, -20).0, MAX_WORDS);
            continue;
        }
        assert_eq!(turn(10, -10), (28, 1), "the scale follows the hand to the left");
        assert_eq!(turn(-10, 10), (18, 1));
        assert_eq!(turn(-20, 20).0, MIN_LENGTH);
        assert_eq!(turn(0, -6).0, MIN_LENGTH + 3, "no slack after the stop");
        for _ in 0..3 {
            turn(20, -20);
        }
        assert_eq!(turn(20, -20).0, MAX_LENGTH);
    }
}

#[test]
fn skipping_lookalikes_is_kept_and_reaches_the_generator() {
    let mut app = App::open(Vec::new());
    app.click("page-Preferências");
    app.click("new-lookalikes");
    assert!(Settings::load(&app.dir.0.join("settings.json")).password_skip_lookalikes);
    assert!(app.state().session.as_ref().unwrap().options.skip_lookalikes);
}

#[test]
fn a_vault_opens_on_the_chosen_page() {
    let mut app = App::open(demo::items());
    let mut reopen_from = |start, page| {
        app.rt.update(move |s, tx| {
            s.settings.start = start;
            s.go(Screen::Page(page), tx);
            s.lock(tx);
        });
        app.frame();
        app.type_into("password", PASSWORD);
        app.press(Key::Enter);
        app.settle();
        let made = app.state().session.as_ref().unwrap().generated.chars().count();
        (app.state().screen, Settings::load(&app.dir.0.join("settings.json")).last_page, made)
    };
    assert_eq!(reopen_from(Start::Home, Page::Security), (Screen::Page(Page::Home), Page::Home, 0));
    let passwords = Page::Kind(Kind::Password);
    assert_eq!(reopen_from(Start::Passwords, Page::Security), (Screen::Page(passwords), Page::Home, 0));
    assert_eq!(reopen_from(Start::LastPage, Page::Generator), (Screen::Page(Page::Generator), Page::Generator, 18));
}

#[test]
fn an_old_password_warns_until_it_changes_or_the_warning_is_off() {
    let mut items = demo::items();
    for (id, item) in &mut items {
        if let (Item::Entry(entry), [3, ..]) = (item, id) {
            entry.password_set = Some(1_700_000_000);
        }
    }
    let mut app = App::open(items);
    let warned = |app: &App| app.state().session.as_ref().unwrap().problems.contains_key(&[3; 16]);
    assert!(warned(&app));
    app.click("page-Preferências");
    assert!(app.rt.find("warn-old").is_none());
    app.click("preferences-tab-Segurança");
    app.click("warn-old");
    assert!(!warned(&app));
    assert!(!Settings::load(&app.dir.0.join("settings.json")).warn_old_passwords);
    app.click("warn-old");
    assert!(warned(&app));

    let mut edit = |change: fn(&mut State)| {
        app.rt.update(move |s, tx| {
            s.edit_entry([3; 16], tx);
            change(s);
            s.save_editor(tx);
        });
        warned(&app)
    };
    assert!(edit(|s| s.editor.name = TextEdit::new("Banco")), "a new name does not renew the password");
    assert!(!edit(|s| s.editor.secret = TextEdit::new("fJ4+tiE9r-Lz7hKz").secure()));
}

#[test]
fn a_repeated_password_hangs_from_one_key_and_each_warning_is_ignored_alone() {
    let mut app = App::open(demo::items());
    app.click("page-Segurança");
    let place = |app: &App, n: u8| app.rt.find(&format!("warning-{}/ignore", super::format::hex(&[n; 16]))).unwrap().1;
    let pitch = place(&app, 5) - place(&app, 4);
    assert_eq!(pitch, 68.0, "Correios right under Academia, on the same key");
    assert!(place(&app, 7) - place(&app, 5) > pitch, "another password, another key");
    app.click(&format!("warning-{}/ignore", super::format::hex(&[5; 16])));
    let session = app.state().session.as_ref().unwrap();
    assert!(session.entry(&[5; 16]).unwrap().ignored);
    assert!(!session.entry(&[4; 16]).unwrap().ignored);
}

#[test]
fn minimizing_locks_only_when_asked() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| s.minimized(tx));
    assert!(app.state().session.is_some());
    app.click("page-Segurança");
    app.rt.update(|s, _| s.settings.lock_on_minimize = true);
    app.rt.update(|s, tx| s.minimized(tx));
    assert!(app.state().session.is_none());
    assert_eq!(app.state().screen, Screen::Login);
}

#[test]
fn a_two_factor_key_is_checked_saved_and_shows_its_code() {
    let mut app = App::open(demo::items());
    app.click("page-Senhas");
    let mut save = |key: &'static str| {
        app.rt.update(move |s, tx| {
            if !s.editor.active {
                s.edit_entry([3; 16], tx);
            }
            s.editor.totp = TextEdit::new(key).secure();
            s.save_editor(tx);
        });
        app.settle();
        (app.state().editor.active, app.rt.find("one-time-code").is_some())
    };
    assert_eq!(save("não é chave"), (true, false));
    assert_eq!(save(" gezd gnbv gy3t qojq "), (false, true));
    app.click("copy-code");
    assert!(app.notice().starts_with("Código copiado"));
    let on_disk = Vault::open(&app.state().path, PASSWORD).unwrap().items().unwrap();
    assert!(on_disk.iter().any(|(_, item)| matches!(item, Item::Entry(entry) if entry.content.totp().is_some())));
}

#[test]
fn a_key_file_guards_the_vault_until_it_is_dropped() {
    let mut app = App::open(demo::items());
    let key = app.dir.0.join("casa.key");
    let dialog = |app: &mut App, on: bool, password: &'static str| {
        let key = key.clone();
        app.rt.update(move |s, _| {
            s.ask(if on { Dialog::AddKeyFile } else { Dialog::RemoveKeyFile });
            s.form.password = TextEdit::new(password).secure();
            if on { s.add_key_file(key) } else { s.remove_key_file() }
        });
        app.settle();
        (app.state().dialog.is_some(), app.state().session.as_ref().unwrap().has_key_file, key_exists(app))
    };
    fn key_exists(app: &App) -> bool {
        app.dir.0.join("casa.key").exists()
    }
    assert_eq!(dialog(&mut app, true, OTHER), (true, false, false));
    assert_eq!(dialog(&mut app, true, PASSWORD), (false, true, true));

    let enter = |app: &mut App| {
        app.type_into("password", PASSWORD);
        app.press(Key::Enter);
        app.settle();
        app.state().session.is_some()
    };
    app.click("lock");
    assert!(app.rt.find("key-file").is_some());
    let moved = app.dir.0.join("moved.key");
    fs::rename(&key, &moved).unwrap();
    assert!(!enter(&mut app));
    assert!(app.notice().starts_with("Arquivo-chave indisponível"), "{}", app.notice());
    let chosen = moved.clone();
    app.rt.update(move |s, tx| {
        s.form.password.clear();
        s.form.key_file = Some(chosen);
        tx.animated();
    });
    app.frame();
    assert!(enter(&mut app));
    assert_eq!(Settings::load(&app.dir.0.join("settings.json")).vaults[0].key_file, Some(moved));

    fs::remove_file(app.dir.0.join("moved.key")).unwrap();
    assert_eq!(dialog(&mut app, false, OTHER), (true, true, false));
    assert_eq!(dialog(&mut app, false, PASSWORD), (false, false, false));
    app.click("lock");
    assert!(app.rt.find("key-file").is_none());
    assert!(enter(&mut app));
}

#[test]
fn the_theme_follows_the_choice_and_the_system() {
    let mut app = App::open(Vec::new());
    let mut identity = |choice| {
        app.rt.update(move |s, _| s.settings.theme = choice);
        app.frame();
        super::theme::surface_identity()
    };
    let (contrast, light, dark) = (identity(Theme::Contrast), identity(Theme::Light), identity(Theme::Dark));
    assert!(contrast != light && light != dark && contrast != dark);
    assert!(identity(Theme::System) == dark);
}

#[test]
fn an_entry_dropped_on_a_row_joins_its_folder() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| s.go(Screen::Page(Page::Kind(Kind::Password)), tx));
    app.frame();
    let center = |app: &App, n: u8| {
        let [x, y, _, h] = app.rt.presented(&format!("entry-{}", super::format::hex(&[n; 16]))).unwrap().0;
        (x + 200.0, y + h / 2.0)
    };
    let folder = |app: &App, n: u8| app.state().session.as_ref().unwrap().entry(&[n; 16]).unwrap().folder;
    let (from, to) = (center(&app, 1), center(&app, 3));
    assert_ne!(folder(&app, 1), folder(&app, 3));
    app.rt.pointer_down(from.0, from.1);
    for step in 1..=5 {
        let along = step as f32 / 5.0;
        app.rt.pointer_move(from.0, from.1 + (to.1 - from.1) * along);
        app.rt.frame(0.02);
    }
    app.rt.pointer_up(to.0, to.1);
    app.frame();
    assert_eq!(folder(&app, 1), folder(&app, 3));
}

#[test]
fn the_old_page_fades_away_over_the_new_one() {
    let mut app = App::open(demo::items());
    let (x, y) = app.rt.find("page-Backup").unwrap();
    app.rt.pointer_down(x, y);
    app.rt.pointer_up(x, y);
    app.rt.frame(0.02);
    assert!(app.rt.presented("Backup-false").is_some());
    let leaving = |app: &App| !app.rt.scene.exiting().is_empty();
    assert!(leaving(&app));
    app.film("Backup-false", 30);
    assert!(!leaving(&app));
}

#[test]
fn a_shown_password_hides_itself_but_a_note_stays() {
    let mut app = App::open(demo::items());
    for (n, seconds, still_shown) in [(3, 29, true), (3, 31, false), (8, 31, true)] {
        app.rt.update(move |s, _| {
            let session = s.session.as_mut().unwrap();
            session.open_entry([n; 16], true);
            session.shown_at = Timestamp::now() - SignedDuration::from_secs(seconds);
        });
        app.settle();
        assert_eq!(app.state().session.as_ref().unwrap().shown, still_shown, "{n} after {seconds} s");
    }
}

#[test]
fn lists_follow_the_chosen_order() {
    let mut items = demo::items();
    for (id, item) in &mut items {
        if let (Item::Entry(entry), [5, ..]) = (item, id) {
            entry.updated += 60;
        }
    }
    let app = App::open(items);
    let session = app.state().session.as_ref().unwrap();
    let first = |order| screens::entries::found(session, Some(Kind::Password), "", order)[0].1.name.clone();
    assert_eq!(first(Order::Name), "Academia Vértice");
    assert_eq!(first(Order::Recent), "Correios");
}

#[test]
fn changing_a_password_keeps_the_old_one_until_it_is_cleared() {
    let mut app = App::open(demo::items());
    let id = [3; 16];
    let history = |app: &App| -> Vec<String> {
        let entry = app.state().session.as_ref().unwrap().entry(&id).unwrap();
        entry.history.iter().map(|old| old.password.to_string()).collect()
    };
    for secret in ["primeira-nova", "segunda-nova"] {
        app.rt.update(move |s, tx| {
            s.edit_entry(id, tx);
            s.editor.secret = TextEdit::new(secret).secure();
            s.save_editor(tx);
        });
    }
    app.rt.update(move |s, tx| {
        s.edit_entry(id, tx);
        s.editor.name = TextEdit::new("Banco");
        s.save_editor(tx);
    });
    assert_eq!(history(&app), ["primeira-nova", "tR7#kQ2v-Lx9dK4p"]);
    let on_disk = Vault::open(&app.state().path, PASSWORD).unwrap().items().unwrap();
    assert!(on_disk.iter().any(|(n, item)| *n == id && matches!(item, Item::Entry(entry) if entry.history.len() == 2)));

    app.rt.update(|s, tx| s.go(Screen::Page(Page::Kind(Kind::Password)), tx));
    app.rt.update(move |s, _| s.session.as_mut().unwrap().open_entry(id, false));
    app.frame();
    app.click("opened-history");
    app.click("dialog-confirm");
    assert!(history(&app).is_empty());
}

#[test]
fn the_trash_hides_restores_and_finally_drops_entries() {
    let mut app = App::open(demo::items());
    let ids = |app: &App| -> Vec<u8> {
        let on_disk = Vault::open(&app.state().path, PASSWORD).unwrap().items().unwrap();
        on_disk.iter().map(|(id, _)| id[0]).collect()
    };
    let used = |app: &App| app.state().session.as_ref().unwrap().total(None);
    app.rt.update(|s, _| {
        s.session.as_mut().unwrap().open_entry([5; 16], true);
        for n in [2, 5, 7] {
            assert!(s.trash_entry([n; 16]));
        }
        let session = s.session.as_ref().unwrap();
        assert!(session.open.is_none() && session.used.is_empty());
        assert!(session.problems.is_empty());
    });
    assert_eq!(used(&app), 6);
    app.frame();
    app.click("page-Lixeira");
    let key = |n: u8, button: &str| format!("deleted-{}/{button}", super::format::hex(&[n; 16]));

    app.click(&key(5, "restore"));
    assert_eq!(used(&app), 7);
    app.click(&key(2, "purge"));
    assert!(ids(&app).contains(&2), "purging asks first");
    app.click("dialog-confirm");
    assert!(!ids(&app).contains(&2) && ids(&app).contains(&7));

    app.rt.update(|s, _| {
        let mut entry = s.session.as_ref().unwrap().entry(&[7; 16]).unwrap().clone();
        entry.deleted = entry.deleted.map(|at| at - 30 * 24 * 60 * 60);
        s.apply(vec![([7; 16], Item::Entry(entry))], &[]);
    });
    assert!(ids(&app).contains(&7));
    app.click("page-Senhas");
    app.click("page-Lixeira");
    assert!(!ids(&app).contains(&7), "thirty days are over");

    app.rt.update(|s, _| assert!(s.trash_entry([8; 16])));
    app.frame();
    app.click("empty-trash");
    app.click("dialog-confirm");
    assert!(!ids(&app).contains(&8));
    assert_eq!(used(&app), 6);
}

#[test]
fn the_bolt_slides_to_the_row_of_the_current_page() {
    let mut app = App::open(demo::items());
    for name in ["Geral", "Todos os registros", "Senhas", "Notas segredo", "Wifi", "Gerador", "Backup", "Segurança", "Lixeira", "Preferências"] {
        let row = format!("page-{name}");
        app.click(&row);
        assert_eq!(app.rt.presented("bolt").unwrap().0, app.rt.presented(&row).unwrap().0, "{name}");
    }
    let (x, y) = app.rt.find("page-Geral").unwrap();
    app.rt.pointer_down(x, y);
    app.rt.pointer_up(x, y);
    let film = app.film("bolt", 20);
    assert!(steps(&film, 1) > 3, "{film:?}");
}

#[test]
fn without_file_paths_a_vault_is_created_copied_out_and_brought_back() {
    let mut app = App::new();
    let (phone, outside) = (app.dir.0.join("app"), app.dir.0.join("Casa copiada.keepo"));
    fs::create_dir(&phone).unwrap();
    let folder = phone.clone();
    app.rt.update(move |s, tx| {
        s.app_folder = Some(folder);
        s.show(Screen::Create);
        s.form.name = TextEdit::new("Casa");
        s.form.new = TextEdit::new(PASSWORD).secure();
        s.form.repeat = TextEdit::new(PASSWORD).secure();
        s.create(tx);
    });
    app.settle();
    assert_eq!(app.state().path, phone.join("Casa.keepo"));

    fs::write(&outside, "").unwrap();
    let copy = rune::FileHandle::from_path(&outside);
    app.rt.update(move |s, _| s.save_copy(copy));
    app.settle();
    assert_eq!(app.notice(), "Cópia gravada");

    let (copy, folder) = (rune::FileHandle::from_path(&outside), phone.clone());
    app.rt.update(move |s, tx| {
        s.go(Screen::Login, tx);
        s.bring_vault(copy, folder);
    });
    app.settle();
    assert_eq!(app.state().path, phone.join("Casa copiada.keepo"));
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    app.settle();
    assert!(app.state().session.is_some());

    let folder = phone.clone();
    let taken = rune::FileHandle::from_bytes("Casa.keepo", b"other".to_vec());
    let before = fs::read(phone.join("Casa.keepo")).unwrap();
    app.rt.update(move |s, _| s.bring_vault(taken, folder));
    assert!(app.notice().contains("Já existe"));
    assert_eq!(fs::read(phone.join("Casa.keepo")).unwrap(), before);

    let junk = rune::FileHandle::from_bytes("foto.jpg", b"not a vault".to_vec());
    let folder = phone.clone();
    app.rt.update(move |s, _| s.bring_vault(junk, folder));
    app.settle();
    assert!(app.state().notice.as_ref().unwrap().error);
    assert_eq!(fs::read_dir(&phone).unwrap().count(), 2);
}

#[test]
fn on_a_phone_every_control_fits_and_back_leads_home() {
    for width in [360.0, 411.0] {
        let dir = TempDir::new();
        let mut state = State::default();
        demo::fill(&mut state, &dir, demo::items());
        let mut app = App { rt: Runtime::new(state, view, (width, 800.0), Env::new(true, 1.0)), dir, clock: 0.0 };
        app.settle();
        for page in [
            Page::Home,
            Page::All,
            Page::Kind(Kind::Password),
            Page::Kind(Kind::Note),
            Page::Generator,
            Page::Backup,
            Page::Security,
            Page::Trash,
            Page::Preferences,
        ] {
            app.rt.update(move |s, tx| s.go(Screen::Page(page), tx));
            app.frame();
            assert!(app.rt.find("sidebar").is_none());
            let shown = app.rt.elements();
            assert!(shown.iter().any(|shown| shown.role == "button"));
            for shown in shown {
                if matches!(shown.role, "button" | "textbox" | "switch") {
                    let [x, _, w, _] = shown.rect;
                    assert!(x >= 0.0 && x + w <= width, "{page:?} {width}: {}", shown.path);
                }
            }
        }

        app.rt.update(|s, tx| s.go(Screen::Page(Page::Security), tx));
        app.frame();
        app.click(&format!("warning-{}", super::format::hex(&[7; 16])));
        app.click("ignore");
        assert!(app.state().session.as_ref().unwrap().entry(&[7; 16]).unwrap().ignored);
        app.rt.update(|s, tx| s.go(Screen::Page(Page::Preferences), tx));
        app.rt.update(|s, _| s.security_settings = true);
        app.frame();
        for shown in app.rt.elements() {
            if matches!(shown.role, "button" | "radio" | "switch") {
                let [x, _, w, _] = shown.rect;
                assert!(x >= 0.0 && x + w <= width, "security settings {width}: {}", shown.path);
            }
        }
        app.click("menu");
        app.click("page-Senhas");
        assert!(!app.state().menu);
        let id = app.state().session.as_ref().unwrap().items[0].0;
        app.rt.update(move |s, _| s.session.as_mut().unwrap().open_entry(id, false));
        app.frame();
        assert!(app.rt.find("menu").is_none() && app.rt.find("new").is_none());
        app.rt.update(|s, tx| assert!(s.back(tx)));
        assert!(app.state().session.as_ref().unwrap().open.is_none());
        assert_eq!(app.state().screen, Screen::Page(Page::Kind(Kind::Password)));
        app.rt.update(|s, tx| assert!(s.back(tx)));
        assert_eq!(app.state().screen, Screen::Page(Page::Home));
    }
}

#[test]
fn the_file_picker_of_a_phone_does_not_lock_the_vault() {
    let mut app = App::open(demo::items());
    let folder = app.dir.0.clone();
    app.rt.update(move |s, tx| {
        s.app_folder = Some(folder);
        s.settings.lock_on_minimize = true;
        s.picking = true;
        s.minimized(tx);
    });
    assert!(app.state().session.is_some());
    app.rt.update(|s, tx| {
        s.picked(Ok::<_, String>(None));
        s.minimized(tx);
    });
    assert!(app.state().session.is_none());
}

#[test]
fn on_a_phone_nothing_covers_a_name_or_a_button() {
    let mut state = State::default();
    let dir = TempDir::new();
    demo::fill(&mut state, &dir, demo::items());
    let mut app = App { rt: Runtime::new(state, view, (390.0, 844.0), Env::new(true, 1.0)), dir, clock: 0.0 };
    app.settle();
    let rect = |app: &App, key: &str| app.rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;

    app.rt.update(|s, tx| {
        s.go(Screen::Page(Page::All), tx);
        let session = s.session.as_mut().unwrap();
        session.open_entry(session.items[0].0, false);
        s.copy_secret("x".into(), "Senha copiada", tx);
    });
    app.frame();
    let [_, y, _, h] = rect(&app, "notice");
    assert!(y + h <= rect(&app, "opened-delete")[1]);

    // What the keyboard leaves of the page.
    app.rt.update(|s, tx| s.computer_locked(tx));
    app.rt.set_viewport((411.0, 520.0), 1.0);
    app.frame();
    let [_, y, _, h] = rect(&app, "login-vault");
    assert!(y + h <= super::components::LoginLock::new(411.0, 520.0, 200.0).ceiling, "{y} {h}");
}

#[test]
fn pages_worth_explaining_open_what_there_is_to_know() {
    for size in [(1280.0, 760.0), (390.0, 844.0)] {
        for items in [Vec::new(), demo::items()] {
            let dir = TempDir::new();
            let mut state = State::default();
            demo::fill(&mut state, &dir, items);
            let mut app = App { rt: Runtime::new(state, view, size, Env::new(true, 1.0)), dir, clock: 0.0 };
            app.settle();
            for page in [Page::Home, Page::Generator, Page::Backup, Page::Security, Page::Trash] {
                app.rt.update(move |s, tx| s.go(Screen::Page(page), tx));
                app.frame();
                app.click("info");
                assert!(matches!(app.state().dialog, Some(Dialog::Info)), "{page:?} {size:?}");
                app.click("dialog-cancel");
                assert!(app.state().dialog.is_none());
            }
            for page in [Page::All, Page::Kind(Kind::Password), Page::Preferences] {
                app.rt.update(move |s, tx| s.go(Screen::Page(page), tx));
                app.frame();
                assert!(app.rt.find("info").is_none(), "{page:?} {size:?}");
            }
        }
    }
}

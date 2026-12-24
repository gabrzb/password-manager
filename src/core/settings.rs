use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::model::Kind;
use super::vault::partial::PartialFile;
use super::vault::retention::Keep;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Order {
    #[default]
    Name,
    Recent,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Page {
    #[default]
    Home,
    All,
    Kind(Kind),
    Generator,
    Backup,
    Security,
    Trash,
    Preferences,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Start {
    #[default]
    Home,
    Passwords,
    LastPage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Contrast,
    Light,
    Dark,
    System,
}

/// Plain text on disk: never put a secret here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub vaults: Vec<KnownVault>,
    pub lock_after_minutes: Option<u32>,
    pub lock_on_minimize: bool,
    pub clear_copy_after_seconds: Option<u64>,
    pub hide_shown_after_seconds: Option<u64>,
    pub warn_old_passwords: bool,
    pub order: Order,
    pub start: Start,
    pub last_page: Page,
    pub theme: Theme,
    pub text_size: u32,
    pub reduce_motion: bool,
    pub password_length: usize,
    pub password_symbols: bool,
    pub password_skip_lookalikes: bool,
    pub password_by_words: bool,
    pub password_words: usize,
    pub show_real_length: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KnownVault {
    pub path: PathBuf,
    pub backup_folder: Option<PathBuf>,
    /// Off until the user turns it on.
    pub automatic_backup: bool,
    pub backup_hour: i8,
    pub backup_keep: Keep,
    pub key_file: Option<PathBuf>,
}

impl Default for KnownVault {
    fn default() -> Self {
        KnownVault {
            path: PathBuf::new(),
            backup_folder: None,
            automatic_backup: false,
            backup_hour: 9,
            backup_keep: Keep::Year,
            key_file: None,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            vaults: Vec::new(),
            lock_after_minutes: Some(5),
            lock_on_minimize: false,
            clear_copy_after_seconds: Some(30),
            hide_shown_after_seconds: Some(30),
            warn_old_passwords: true,
            order: Order::Name,
            start: Start::Home,
            last_page: Page::Home,
            theme: Theme::Contrast,
            text_size: 14,
            reduce_motion: false,
            password_length: 18,
            password_symbols: true,
            password_skip_lookalikes: false,
            password_by_words: false,
            password_words: 6,
            show_real_length: true,
        }
    }
}

/// Lacre is what this program was called before.
fn settings_in(base: &Path) -> PathBuf {
    let (old, new) = (base.join("lacre"), base.join("keepo"));
    if old.is_dir() && !new.exists() && fs::rename(&old, &new).is_err() {
        return old.join("settings.json");
    }
    new.join("settings.json")
}

impl Settings {
    pub fn default_path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| Some(std::env::home_dir()?.join(".config")))?;
        Some(settings_in(&base))
    }

    /// An unreadable file is set aside instead of being overwritten by the defaults.
    pub fn load(path: &Path) -> Self {
        let Ok(bytes) = fs::read(path) else { return Settings::default() };
        serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            let _ = fs::rename(path, path.with_extension("json.bad"));
            Settings::default()
        })
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let partial = PartialFile::create(path)?;
        serde_json::to_writer_pretty(File::create(partial.path())?, self)?;
        partial.finish()
    }

    pub fn remember(&mut self, path: &Path) -> &mut KnownVault {
        let known = match self.vaults.iter().position(|vault| vault.path == path) {
            Some(index) => self.vaults.remove(index),
            None => KnownVault { path: path.into(), ..KnownVault::default() },
        };
        self.vaults.insert(0, known);
        &mut self.vaults[0]
    }

    pub fn known(&self, path: &Path) -> Option<&KnownVault> {
        self.vaults.iter().find(|vault| vault.path == path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::testing::TempDir;

    #[test]
    fn automatic_backup_starts_off_and_choices_survive_a_reload() {
        let dir = TempDir::new();
        let path = dir.0.join("config/settings.json");
        let mut settings = Settings::load(&path);
        assert!(!settings.remember(&dir.vault()).automatic_backup);
        settings.save(&path).unwrap();
        assert!(!Settings::load(&path).vaults[0].automatic_backup);

        settings.remember(&dir.vault()).automatic_backup = true;
        settings.remember(Path::new("/other.keepo"));
        settings.save(&path).unwrap();
        let settings = Settings::load(&path);
        assert_eq!(settings.vaults[0].path, Path::new("/other.keepo"));
        assert!(settings.known(&dir.vault()).unwrap().automatic_backup);
    }

    #[test]
    fn missing_fields_take_defaults_and_a_broken_file_is_kept_aside() {
        let dir = TempDir::new();
        let path = dir.0.join("settings.json");
        fs::write(&path, r#"{"vaults":[{"path":"/a.keepo"}],"future":1}"#).unwrap();
        let settings = Settings::load(&path);
        assert_eq!(settings.lock_after_minutes, Some(5));
        assert!(!settings.vaults[0].automatic_backup);
        assert_eq!(settings.vaults[0].backup_hour, 9);

        fs::write(&path, "{").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert_eq!(fs::read(dir.0.join("settings.json.bad")).unwrap(), b"{");
    }

    #[test]
    fn preferences_follow_the_new_name_once() {
        let dir = TempDir::new();
        fs::create_dir(dir.0.join("lacre")).unwrap();
        fs::write(dir.0.join("lacre/settings.json"), "old").unwrap();
        let path = settings_in(&dir.0);
        assert_eq!(path, dir.0.join("keepo").join("settings.json"));
        assert_eq!(fs::read(&path).unwrap(), b"old");
        fs::create_dir(dir.0.join("lacre")).unwrap();
        assert_eq!(settings_in(&dir.0), path);
        assert_eq!(fs::read(&path).unwrap(), b"old");
    }
}

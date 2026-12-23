use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// Creates a file only its owner can read. Fails if it already exists.
/// shortcut: on Windows the folder decides who can read it, set an ACL if vaults go in shared folders.
pub fn create_private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

/// Makes a new file name survive a power cut. Windows cannot open a folder to sync it.
pub fn sync_folder_of(path: &Path) -> io::Result<()> {
    if cfg!(windows) {
        return Ok(());
    }
    let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    File::open(folder)?.sync_all()
}

/// A file being written next to its target, deleted on drop unless `finish` runs.
pub struct PartialFile {
    path: PathBuf,
    target: PathBuf,
}

impl PartialFile {
    pub fn create(target: &Path) -> io::Result<Self> {
        let name = target.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        let path = target.with_file_name(format!(".{}.partial", name.to_string_lossy()));
        match fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        create_private(&path)?;
        Ok(PartialFile { path, target: target.into() })
    }

    pub fn copy_of(source: &Path, target: &Path) -> io::Result<Self> {
        let mut source = File::open(source)?;
        let partial = Self::create(target)?;
        io::copy(&mut source, &mut OpenOptions::new().write(true).open(&partial.path)?)?;
        Ok(partial)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Replaces the target atomically.
    pub fn finish(self) -> io::Result<()> {
        // Windows only syncs a file opened for writing.
        OpenOptions::new().write(true).open(&self.path)?.sync_all()?;
        fs::rename(&self.path, &self.target)?;
        // Some removable and network drives cannot sync folders.
        let _ = sync_folder_of(&self.target);
        Ok(())
    }
}

impl Drop for PartialFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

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
        OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path)?;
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
        File::open(&self.path)?.sync_all()?;
        fs::rename(&self.path, &self.target)?;
        // Some removable and network drives cannot sync folders.
        if let Some(folder) = self.target.parent() {
            let _ = File::open(folder).and_then(|f| f.sync_all());
        }
        Ok(())
    }
}

impl Drop for PartialFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

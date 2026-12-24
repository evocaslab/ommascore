//! A fixed file: shown as a diff, or written in one step. What to change is up to the tool.

use std::io::{self, Write as _};
use std::path::Path;

use similar::TextDiff;

/// Unchanged lines around a change in a diff.
const CONTEXT: usize = 3;

/// The content of a file before and after its fixes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// What the tool read.
    pub old: String,
    /// What it would write.
    pub new: String,
}

impl Change {
    /// A unified diff; empty when nothing changes.
    #[must_use]
    pub fn diff(&self, name: &str) -> String {
        TextDiff::from_lines(&self.old, &self.new)
            .unified_diff()
            .context_radius(CONTEXT)
            .header(name, name)
            .to_string()
    }

    /// Replace the file in one step: a new file beside it, synced, then renamed over it. The mode stays, and a
    /// symlink keeps pointing at the file that is replaced.
    ///
    /// It is a new file under the old name. Another hard link to the old file keeps the old content, and the owner is
    /// the user who runs the tool: under `sudo` a user's file becomes one of root.
    ///
    /// # Errors
    ///
    /// When the file is read-only, no longer holds `old`, or cannot be read or replaced. It is then unchanged.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        let real = std::fs::canonicalize(path)?;
        let permissions = std::fs::metadata(&real)?.permissions();
        if permissions.readonly() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the file is read-only",
            ));
        }
        if std::fs::read(&real)? != self.old.as_bytes() {
            return Err(io::Error::other("the file changed since it was read"));
        }
        let folder = real.parent().unwrap_or_else(|| Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        file.write_all(self.new.as_bytes())?;
        file.as_file().set_permissions(permissions)?;
        file.as_file().sync_all()?;
        file.persist(&real).map_err(|e| e.error)?;
        Ok(())
    }
}

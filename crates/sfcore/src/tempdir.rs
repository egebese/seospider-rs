//! A temporary directory that removes itself.
//!
//! The crawler does not use this; it exists so the test suites of all three crates share one
//! implementation. Every test used to build `tmp/sf-<name>-<pid>` by hand and remove it on its
//! last line, so a panicking test leaked its directory: 49 were left over from a single day of
//! runs, and one file never cleaned up at all. Removal in `Drop` also runs during a panic unwind.

use std::path::{Path, PathBuf};

pub struct TempDir {
    path: PathBuf,
    keep: bool,
}

impl TempDir {
    /// Create a fresh directory, replacing anything left by an earlier run of this process.
    pub fn new(name: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!("sf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create the temporary directory");
        TempDir { path, keep: false }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A plain owned path, for code that needs one rather than a borrow.
    pub fn to_path_buf(&self) -> PathBuf {
        self.path.clone()
    }

    /// Keep the directory after the test, for inspecting a failure by hand.
    pub fn keep(mut self) -> PathBuf {
        self.keep = true;
        self.path.clone()
    }
}

// Call sites treat the value as a path (`&dir`, `dir.join(..)`, `dir.display()`), so it behaves
// as one rather than needing every line rewritten.
impl std::ops::Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if !self.keep {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

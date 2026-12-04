//! A temporary directory that removes itself.
//!
//! The crawler does not use this; it is scratch space for the window's export downloads and for
//! the test suites of all three crates. Every test used to build `tmp/sf-<name>-<pid>` by hand
//! and remove it on its last line, so a panicking test leaked its directory: 49 were left over
//! from a single day of runs, and one file never cleaned up at all. Removal in `Drop` also runs
//! during a panic unwind.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Distinguishes the directories of one process, so two live values never share a path.
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub struct TempDir {
    path: PathBuf,
    keep: bool,
}

impl TempDir {
    /// Create a directory of its own.
    ///
    /// The name alone used to decide the path, so two values with the same name in one process
    /// were one directory: the second emptied it under the first, and whichever was dropped
    /// first removed it under the other. Two tests sharing a helper, or two exports running at
    /// once, did exactly that.
    pub fn new(name: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!(
            "sf-{name}-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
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

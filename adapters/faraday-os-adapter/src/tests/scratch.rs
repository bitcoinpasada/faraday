//! A folder of a test's own in the temporary folder, gone when the test ends.

use std::ops::Deref;
use std::path::{Path, PathBuf};

/// A fresh folder, removed when dropped.
pub struct Scratch(PathBuf);

impl Scratch {
    /// A new empty folder named for `name` and this process.
    pub fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("faraday-os-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        Scratch(dir)
    }
}

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The folder the tests that keep files between steps work in: one per
/// test (the test's thread name), so tests running side by side in one
/// process never write the same file. Gone when the test's thread ends.
#[cfg(unix)]
pub fn root() -> PathBuf {
    thread_local!(static ROOT: Scratch = {
        let thread = std::thread::current();
        let who: String = thread
            .name()
            .unwrap_or("main")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        Scratch::new(&format!("tests-{who}"))
    });
    ROOT.with(|r| r.0.clone())
}

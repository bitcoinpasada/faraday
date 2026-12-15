//! The few files this shell writes itself where there is no disk process:
//! the dev medium's timings (`--timings`) and boot report
//! (`--boot-report`), each under a name of this shell's choosing. Nothing
//! is mounted on the device, so on it every write here is refused; the
//! one directory this writes to is the one `--files DIR` names on a build
//! box. The sticks' files, and everything a person reads or saves, go
//! through the disk process (`faraday-storage`).
//!
//! Nothing here is `unsafe`, a whole write is the storage adapter's one atomic write, and no
//! file's contents ever reach a diagnostic.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use faraday_storage::atomic::write_replacing;

/// What `--timings` writes on a dev card.
pub const TIMINGS: &str = "faraday-timings.txt";

/// What `--boot-report` writes on a dev card, whole, every 30 seconds.
pub const BOOT_REPORT: &str = "faraday-boot-report.txt";

/// The directory the dev files are written to, and whether it is the
/// device's own medium.
pub struct Files {
    dir: PathBuf,
    /// True on the device, where nothing is mounted and so nothing is
    /// written; false when `--files` named a plain directory on a build
    /// box.
    on_device: bool,
}

impl Files {
    pub fn new(dir: PathBuf, on_device: bool) -> Files {
        Files { dir, on_device }
    }

    /// Keeps `bytes` as the file `name` on the exchange partition, whole,
    /// over the one before it: the dev
    /// boot report, where the image runs no disk process.
    pub fn write_named(&self, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        self.mounted()?;
        let path = self.dir.join(name);
        write_replacing(&path, bytes)
            // not shown: the stick shell's console, log and timing report; no screen shows it
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        Ok(path)
    }

    /// Adds one block to the timings file, keeping what earlier runs
    /// left. The exchange partition is the device's own medium, so the
    /// block is flushed: a card pulled a moment later
    /// still holds it.
    pub fn append_timings(&self, text: &str) -> Result<PathBuf, String> {
        self.mounted()?;
        let path = self.dir.join(TIMINGS);
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            // not shown: the stick shell's console, log and timing report; no screen shows it
            .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        file.write_all(text.as_bytes())
            // not shown: the stick shell's console, log and timing report; no screen shows it
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        file.sync_all()
            // not shown: the stick shell's console, log and timing report; no screen shows it
            .map_err(|e| format!("cannot flush {}: {e}", path.display()))?;
        Ok(path)
    }

    /// On the device the exchange directory would be the initramfs, which
    /// no one can read afterwards, so a write there is refused; only
    /// the directory `--files` named is written to.
    fn mounted(&self) -> Result<(), String> {
        if self.on_device {
            // not shown: the stick shell's console, log and timing report; no screen shows it
            Err(String::from("the exchange partition is not mounted"))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("faraday-files-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &std::path::Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    /// Invariant: the dev boot report replaces the one before it whole, and a report that cannot be placed leaves the old one and no staging file.
    /// Regression: the report staged under a fixed `.tmp` name and left it behind when the rename failed.
    /// Owner: adapter
    #[test]
    fn a_report_replaces_the_last_whole_and_a_failed_one_leaves_no_file() {
        let dir = temp("report");
        let files = Files::new(dir.clone(), false);
        files.write_named(BOOT_REPORT, b"first report").unwrap();
        files.write_named(BOOT_REPORT, b"second").unwrap();
        assert_eq!(std::fs::read(dir.join(BOOT_REPORT)).unwrap(), b"second");
        assert_eq!(names(&dir), vec![BOOT_REPORT.to_string()]);
        // A folder under the name: the rename fails after the bytes were staged.
        std::fs::create_dir_all(dir.join("blocked")).unwrap();
        assert!(files.write_named("blocked", b"x").is_err());
        assert_eq!(
            names(&dir),
            vec!["blocked".to_string(), BOOT_REPORT.to_string()]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! The carry across a lock (02 §4.2): named files in the RAM directory, each written whole
//! (a temporary file, then a rename) in the order given, read once at the next start and
//! removed.

use std::fs;
use std::path::{Path, PathBuf};

use faraday_crypto::Secret;
use faraday_files::checked_for_write;
use faraday_port::Failure;
use faraday_port::storage::{Carry, Files};
use faraday_text::Text;

use crate::atomic::{discard, io_failure, is_staging, write_replacing};

/// The three folders of a carry, in the order they are written.
const FOLDERS: [&str; 3] = ["kept", "inbox", "outbox"];

/// Where the carry waits between processes: a RAM directory on the device, memory alone where a
/// lock does not end the process.
pub enum Keeping {
    Dir(PathBuf),
    Memory(Option<Carry>),
}

impl Keeping {
    pub fn dir(path: &str) -> Self {
        Keeping::Dir(PathBuf::from(path))
    }

    pub fn memory() -> Self {
        Keeping::Memory(None)
    }

    /// Keeps the carry. Every file goes through a temporary file and a rename, in the order the
    /// app gave. A failed keep removes what it wrote, zeroing each file, and hands the carry
    /// back (`Err((failure, carry))`), so the app still holds it.
    pub fn keep(&mut self, carry: Carry) -> Result<(), (Failure, Carry)> {
        match self {
            Keeping::Memory(held) => {
                *held = Some(carry);
                Ok(())
            }
            Keeping::Dir(dir) => match write_all(dir, &carry) {
                Ok(()) => {
                    // The adapter's copy is the files; the carry's own wipes as it drops.
                    Ok(())
                }
                Err(why) => {
                    remove_all(dir);
                    Err((why, carry))
                }
            },
        }
    }

    /// Removes every carried file, zeros first.
    pub fn forget(&mut self) {
        match self {
            Keeping::Memory(held) => *held = None,
            Keeping::Dir(dir) => remove_all(dir),
        }
    }

    /// The carry the previous process left, once: the files are read and then removed. `None`
    /// when nothing was kept.
    pub fn take(&mut self) -> Option<Carry> {
        match self {
            Keeping::Memory(held) => held.take(),
            Keeping::Dir(dir) => {
                let carry = Carry {
                    inbox: load(dir, "inbox"),
                    outbox: load(dir, "outbox"),
                    kept: load(dir, "kept"),
                };
                remove_all(dir);
                let empty =
                    carry.inbox.is_empty() && carry.outbox.is_empty() && carry.kept.is_empty();
                (!empty).then_some(carry)
            }
        }
    }
}

fn write_all(dir: &Path, carry: &Carry) -> Result<(), Failure> {
    for (sub, files) in [
        ("kept", &carry.kept),
        ("inbox", &carry.inbox),
        ("outbox", &carry.outbox),
    ] {
        let folder = dir.join(sub); // public text: a file path
        fs::create_dir_all(&folder).map_err(|e| io_failure(&e))?;
        for (name, bytes) in files {
            let name = checked_for_write(name).map_err(|_| Failure::Adapter)?;
            // The one atomic write (a staged file, then a rename): a file already there is
            // whole until the new one is.
            write_replacing(&folder.join(name), bytes.expose()) // public text: a file path
                .map_err(|e| io_failure(&e))?;
        }
    }
    Ok(())
}

fn load(dir: &Path, sub: &str) -> Files {
    let at = dir.join(sub); // public text: a file path
    let Ok(entries) = fs::read_dir(at) else {
        return Vec::new();
    };
    let mut files: Files = Vec::new();
    for entry in entries.flatten() {
        let file = entry.file_name();
        let name = file.to_string_lossy();
        // A staging file of a keep that was cut off is not kept.
        if is_staging(&name) {
            continue;
        }
        if let Ok(bytes) = fs::read(entry.path()) {
            files.push((Text::of(name.as_ref()), Secret::new(bytes)));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

/// Every file of the three folders: zeros over it, then removed.
fn remove_all(dir: &Path) {
    for sub in FOLDERS {
        let at = dir.join(sub); // public text: a file path
        let Ok(entries) = fs::read_dir(at) else {
            continue;
        };
        for entry in entries.flatten() {
            discard(&entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("faraday-keep-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn files(names: &[&str]) -> Files {
        names
            .iter()
            .map(|n| (Text::of(n), Secret::new(n.as_bytes().to_vec())))
            .collect()
    }

    fn empty() -> Carry {
        Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: Vec::new(),
        }
    }

    /// Invariant: a failed keep leaves no file or temporary file, and the carry comes back.
    /// Regression: a keep's failed write removes what it wrote (P11, spec 02-port).
    /// Owner: adapter
    #[test]
    fn a_failed_keep_leaves_nothing_and_hands_the_carry_back() {
        // Over a tenth of a second: each file is made durable.
        let root = scratch("failed");
        // A folder where the second file belongs: its rename fails after the first was kept.
        fs::create_dir_all(root.join("kept").join("b")).unwrap();
        let mut keeping = Keeping::Dir(root.clone());
        let carry = Carry {
            kept: files(&["a", "b"]),
            ..empty()
        };
        let Err((_, back)) = keeping.keep(carry) else {
            panic!("the keep over a folder succeeded");
        };
        assert_eq!(back.kept.len(), 2);
        let left: Vec<String> = fs::read_dir(root.join("kept"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, vec!["b".to_string()], "only the folder stays");
        let _ = fs::remove_dir_all(&root);
    }

    /// Invariant: a cut-off keep's temporary file is never carried; whole files are.
    /// Regression: a power cut between the temporary file and its rename.
    /// Owner: adapter
    #[test]
    fn a_cut_off_keeps_temporary_file_is_not_carried() {
        let root = scratch("cut");
        fs::create_dir_all(root.join("kept")).unwrap();
        fs::write(root.join("kept").join("mode"), b"whole").unwrap();
        fs::write(root.join("kept").join(".faraday-1-0.part"), b"par").unwrap();
        let carry = Keeping::Dir(root.clone()).take().unwrap();
        assert_eq!(carry.kept.len(), 1);
        assert_eq!(carry.kept[0].1.expose().as_slice(), b"whole");
        let _ = fs::remove_dir_all(&root);
    }

    /// Invariant: forgetting the carry puts zeros over every carried file before it removes it, so nothing a power-off leaves in the RAM directory holds a seed or a secret.
    /// Regression: Power off and Restart left plain seed files and secrets in the RAM directory (main 3766e236a).
    /// Owner: adapter
    #[test]
    fn forgetting_the_carry_zeros_each_file_before_it_removes_it() {
        // Over a tenth of a second: each file is made durable.
        let root = scratch("forget");
        let mut keeping = Keeping::Dir(root.clone());
        let carry = Carry {
            kept: files(&["a seed's words"]),
            ..empty()
        };
        assert!(keeping.keep(carry).is_ok());
        let name = "a seed's words";
        // A second name for the file: what it holds is what a removal of the first leaves on the disk.
        let other = root.join("other");
        fs::hard_link(root.join("kept").join(name), &other).unwrap();
        keeping.forget();
        assert!(!root.join("kept").join(name).exists());
        assert_eq!(fs::read(&other).unwrap(), vec![0u8; name.len()]);
        let _ = fs::remove_dir_all(&root);
    }
}

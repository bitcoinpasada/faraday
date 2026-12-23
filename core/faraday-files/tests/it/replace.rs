//! Writing over a file on a stick, after the person chose Replace: the
//! new bytes end up under the old name and nothing else is left behind;
//! a write whose read-back differs leaves the old file as it was.

use std::collections::BTreeMap;

use crate::compute;

use faraday_files::{Place, SETTINGS_FILE, Zeroed, write_any, write_replacing};
use faraday_text::Text;

/// A stick's top level in memory. `garble` makes every read of a hidden
/// temp file come back different from what was written, as a failing
/// stick would.
#[derive(Default)]
pub(crate) struct Memory {
    pub(crate) files: BTreeMap<String, Vec<u8>>,
    garble: bool,
}

impl Place for Memory {
    fn files(&mut self) -> Result<Vec<(Text, u64)>, faraday_files::Failed> {
        Ok(self
            .files
            .iter()
            .map(|(n, b)| (Text::of(n), b.len() as u64))
            .collect())
    }
    fn read(&mut self, name: &str, _max: u64) -> Result<Vec<u8>, faraday_files::Failed> {
        let mut b = self
            .files
            .get(name)
            .cloned()
            .ok_or_else(|| faraday_files::Failed::from(Text::of("no such file")))?;
        if self.garble && name.starts_with('.') {
            b.push(0);
        }
        Ok(b)
    }
    fn create(&mut self, name: &str, bytes: &[u8]) -> Result<(), faraday_files::Failed> {
        if self.files.contains_key(name) {
            return Err(Text::of("taken").into());
        }
        self.files.insert(name.into(), bytes.to_vec());
        Ok(())
    }
    fn remove(&mut self, name: &str) -> Result<(), faraday_files::Failed> {
        self.files
            .remove(name)
            .map(|_| ())
            .ok_or_else(|| faraday_files::Failed::from(Text::of("no such file")))
    }
    fn wipe(&mut self, name: &str) -> Result<faraday_files::Wiped, faraday_files::Failed> {
        self.remove(name).map(|()| faraday_files::Wiped::Zeroed)
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), faraday_files::Failed> {
        if self.files.contains_key(to) {
            return Err(Text::of("taken").into());
        }
        let b = self
            .files
            .remove(from)
            .ok_or_else(|| faraday_files::Failed::from(Text::of("no such file")))?;
        self.files.insert(to.into(), b);
        Ok(())
    }
    fn space(&mut self) -> Result<(u64, u64), faraday_files::Failed> {
        Ok((0, 0))
    }
    fn zero_free(&mut self, _from: u32) -> Result<Zeroed, faraday_files::Failed> {
        Err(Text::of("not here").into())
    }
    fn make_empty(&mut self) -> Result<(), faraday_files::Failed> {
        self.files.clear();
        Ok(())
    }
}

fn stick(files: &[(&str, &[u8])]) -> Memory {
    Memory {
        files: files
            .iter()
            .map(|(n, b)| (n.to_string(), b.to_vec()))
            .collect(),
        garble: false,
    }
}

/// Invariant: Replacing a file puts the new bytes under the name the file has on the stick, whatever its case, and leaves no other file.
/// Regression: The replacing write keeps the asked name's case, or leaves its hidden copy or the old file beside the new one.
/// Owner: domain
#[test]
fn replacing_writes_the_new_bytes_under_the_old_name_and_leaves_no_temp() {
    let mut s = stick(&[("Wallet.json", b"old"), ("other.txt", b"x")]);
    // The name matches whatever its case on the stick.
    let wrote = write_replacing(&mut s, "wallet.json", b"new bytes").unwrap();
    assert_eq!(wrote, "Wallet.json");
    let names: Vec<&String> = s.files.keys().collect();
    assert_eq!(names, ["Wallet.json", "other.txt"], "no temp, no copy");
    assert_eq!(s.files["Wallet.json"], b"new bytes");
}

/// Invariant: A replacing write whose copy does not read back as written leaves the old file as it was and no hidden copy.
/// Regression: The old file is removed before the new copy is read back, or the copy that failed is left on the stick.
/// Owner: domain
#[test]
fn a_failed_read_back_leaves_the_old_file() {
    let mut s = stick(&[("wallet.json", b"old")]);
    s.garble = true;
    assert!(write_replacing(&mut s, "wallet.json", b"new").is_err());
    let names: Vec<&String> = s.files.keys().collect();
    assert_eq!(names, ["wallet.json"], "no temp left");
    assert_eq!(s.files["wallet.json"], b"old");
}

/// Invariant: A file written without Replace goes beside a file of its name, under the next free numbered name.
/// Regression: A write that was not told to replace goes over the file of its name.
/// Owner: domain
#[test]
fn keep_both_writes_beside_the_old_file() {
    let mut s = stick(&[("wallet.json", b"old")]);
    let wrote = write_any(&compute(), &mut s, "wallet.json", b"new", false).unwrap();
    assert_eq!(wrote, "wallet-2.json");
    assert_eq!(s.files["wallet.json"], b"old");
    assert_eq!(s.files["wallet-2.json"], b"new");
}

/// Invariant: Settings written to a stick go over its settings file, whatever case its name has, and leave one settings file.
/// Regression: The settings are written as any other file, beside the old one, or only a file of the exact name is removed.
/// Owner: domain
#[test]
fn settings_go_over_the_settings_file_and_leave_one() {
    let mut s = stick(&[("FARADAY-SETTINGS.TXT", b"faraday-settings 1\nold")]);
    let new = b"faraday-settings 1\nnew";
    let wrote = write_any(&compute(), &mut s, SETTINGS_FILE, new, false).unwrap();
    assert_eq!(wrote, SETTINGS_FILE);
    let names: Vec<&String> = s.files.keys().collect();
    assert_eq!(names, [SETTINGS_FILE]);
    assert_eq!(s.files[SETTINGS_FILE], new);
}

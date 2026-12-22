//! The one atomic write of the device and desktop shells (02 P11, P30): bytes staged in a file of
//! their own beside the name, made durable, and renamed into place, so a name holds the old file
//! or the whole new one and never a cut one. Every shell write that must not be half done goes
//! through here: the carry, the settings, a print, a download, the start window, the dev reports.
//!
//! A failed write removes what it staged, with zeros written over it first, and never touches a
//! file that was already there. The staging name is made new each time (`create_new`), so a file
//! of a person's that looks like a staging file is never opened, let alone truncated.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use faraday_port::Failure;

/// How many staging names are tried before the write gives up.
const TRIES: u32 = 1000;

/// What a staging file's name begins with and ends with. A leftover from a write that was cut
/// off carries it, and no reader counts such a file as one that was kept.
const STAGE_START: &str = ".faraday-";
const STAGE_END: &str = ".part";

/// The port's failure for an operating system error of a file the shells read or write: no room,
/// a read-only medium, or the file is gone. The failure follows the error's kind and never its
/// words.
#[must_use]
pub fn io_failure(e: &std::io::Error) -> Failure {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::StorageFull => Failure::NoRoom,
        K::PermissionDenied | K::ReadOnlyFilesystem => Failure::ReadOnly,
        _ => Failure::Gone,
    }
}

/// Whether `name` is a staging file's: a leftover of a write cut off, never a file kept. The
/// carry's reader skips these.
#[must_use]
pub fn is_staging(name: &str) -> bool {
    name.starts_with(STAGE_START) && name.ends_with(STAGE_END)
}

/// Writes `bytes` as a new file in `dir`, under a name of its own that no file has, and makes
/// them durable, so a later rename or link puts a whole file at a name. A failed write removes
/// what it wrote; no file already there is touched.
///
/// # Errors
///
/// The operating system's: the folder cannot be written to, there is no room, or the bytes
/// cannot be made durable.
pub fn stage(dir: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    for n in 0..TRIES {
        let tmp = dir.join(format!(
            "{STAGE_START}{}-{n}{STAGE_END}",
            std::process::id()
        ));
        let mut f = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let wrote = f.write_all(bytes).and_then(|()| f.sync_all());
        if wrote.is_err() {
            drop(f);
            discard(&tmp);
        }
        return wrote.map(|()| tmp);
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// Writes `bytes` as the file `path`, whole or not at all: a file already there stays whole until
/// the new one is. A failed write leaves no staging file.
///
/// # Errors
///
/// The operating system's, from the staging or from the rename; what was staged is removed.
pub fn write_replacing(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let tmp = stage(dir, bytes)?;
    let placed = fs::rename(&tmp, path);
    if placed.is_err() {
        discard(&tmp);
    }
    placed
}

/// Writes `bytes` as a new file at `path`, never over one; a failed write removes the file.
///
/// # Errors
///
/// The operating system's; `AlreadyExists` when a file has the name.
pub fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let wrote = f.write_all(bytes).and_then(|()| f.sync_all());
    if wrote.is_err() {
        drop(f);
        discard(path);
    }
    wrote
}

/// Removes a file this module staged, with zeros over its bytes first: what a failed write put
/// there may be a secret's, and a removed file's bytes stay where they were written.
pub fn discard(path: &Path) {
    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.is_file()
        && let Ok(mut f) = fs::OpenOptions::new().write(true).open(path)
    {
        let zeros = [0u8; 4096];
        let mut left = meta.len();
        while left > 0 {
            let n = usize::try_from(left).map_or(zeros.len(), |l| l.min(zeros.len()));
            if f.write_all(&zeros[..n]).is_err() {
                break;
            }
            left = left.saturating_sub(n as u64);
        }
        let _ = f.sync_all();
    }
    let _ = fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("faraday-atomic-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    /// Invariant: a write replaces the file whole and leaves no staging file; one that cannot be placed leaves the file that was there and no staging file.
    /// Regression: a write made over its name, cut off part-way, or a staging file left beside it after a failed rename.
    /// Owner: adapter
    #[test]
    fn a_write_is_whole_or_not_at_all_and_leaves_no_staging_file() {
        let dir = scratch("whole");
        fs::write(dir.join("a"), b"old old old old").unwrap();
        // A second name for the old file: a write made over the first name changes it too.
        fs::hard_link(dir.join("a"), dir.join("old")).unwrap();
        write_replacing(&dir.join("a"), b"new").unwrap();
        assert_eq!(fs::read(dir.join("a")).unwrap(), b"new");
        assert_eq!(fs::read(dir.join("old")).unwrap(), b"old old old old");
        fs::remove_file(dir.join("old")).unwrap();
        assert_eq!(names(&dir), vec!["a".to_string()]);
        // A folder under the name: the rename fails after the bytes were staged.
        fs::create_dir_all(dir.join("b")).unwrap();
        assert!(write_replacing(&dir.join("b"), b"x").is_err());
        assert_eq!(names(&dir), vec!["a".to_string(), "b".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Invariant: a file of a person's that looks like a staging file is left as it was, and a staging file is told from a kept one by its name.
    /// Regression: a staging file made at a fixed name truncated and then deleted such a file.
    /// Owner: adapter
    #[test]
    fn a_file_named_like_a_staging_one_is_left_alone() {
        let dir = scratch("lookalike");
        fs::write(dir.join(".r.pdf.tmp"), b"mine").unwrap();
        fs::write(dir.join(".r.pdf.part"), b"mine too").unwrap();
        // The first name a staging file of this process would take.
        let first = format!("{STAGE_START}{}-0{STAGE_END}", std::process::id());
        fs::write(dir.join(&first), b"not mine to take").unwrap();
        write_replacing(&dir.join("r.pdf"), b"print").unwrap();
        assert_eq!(fs::read(dir.join(&first)).unwrap(), b"not mine to take");
        assert_eq!(fs::read(dir.join(".r.pdf.tmp")).unwrap(), b"mine");
        assert_eq!(fs::read(dir.join(".r.pdf.part")).unwrap(), b"mine too");
        assert_eq!(fs::read(dir.join("r.pdf")).unwrap(), b"print");
        let tmp = stage(&dir, b"half").unwrap();
        assert!(is_staging(&tmp.file_name().unwrap().to_string_lossy()));
        assert!(!is_staging("r.pdf"));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Invariant: a new file never goes over one, and a name taken is refused untouched.
    /// Regression: a received file saved over one already there.
    /// Owner: adapter
    #[test]
    fn a_new_file_never_goes_over_one() {
        let dir = scratch("new");
        fs::write(dir.join("t.txt"), b"mine").unwrap();
        let refused = write_new(&dir.join("t.txt"), b"theirs").unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(dir.join("t.txt")).unwrap(), b"mine");
        write_new(&dir.join("u.txt"), b"theirs").unwrap();
        assert_eq!(fs::read(dir.join("u.txt")).unwrap(), b"theirs");
        let _ = fs::remove_dir_all(&dir);
    }
}

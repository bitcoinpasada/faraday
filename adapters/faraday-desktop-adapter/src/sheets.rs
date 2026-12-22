//! Where a PDF to print goes (02 §4.6). Faraday Demo saves it in its print folder. The Starter
//! writes it in a new folder under the system's temporary one and opens it in the system's PDF
//! viewer, which prints to any printer or to a file: the system's own "open with the default
//! program", never a print verb that sends a file to the default printer unasked.
//!
//! The Starter's sheet with the BitLocker recovery key (`docs/STARTER.md` §6.2, F49) goes into a
//! folder named `faraday-key-…` of its own: it is overwritten and removed when the Starter ends
//! ([`Viewer::end`]), and one an earlier run left behind (a crash, a power cut) at the next start
//! ([`sweep`]). Where files have owners it is written only into a folder made just then, under a
//! name nobody can foresee, that only this user can open; a folder that is not so is refused. The
//! sweep and the wipe never follow a link, and the sweep walks only such folders.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use faraday_port::Failure;
use faraday_port::ask::PrintJob;
use faraday_storage::atomic::io_failure;
use faraday_text::Text;

/// The folder prefix of a sheet that carries the recovery key.
const KEY_PREFIX: &str = "faraday-key-";
/// The folder prefix of any other sheet opened to print.
const PREFIX: &str = "faraday-print-";

/// What opens a file in the system's default program for it.
type Opener = Box<dyn Fn(&Path) -> Result<(), Failure> + Send>;

/// Where PDFs go.
pub(crate) enum Printing {
    /// Faraday Demo's: saved in this folder under their names. A PDF that holds a secret is
    /// refused: others may read the folder, and the file would stay.
    Folder(PathBuf),
    /// The Starter's: opened in the system's viewer.
    Viewer(Viewer),
    /// The app ended: nothing is written any more.
    Ended,
}

impl Printing {
    /// Saves or opens a PDF. Answers with where it went; `Failure::Unavailable` for one that holds
    /// a secret, with nothing written, where no folder that only this user can open could be made.
    pub(crate) fn print(&mut self, job: &PrintJob) -> Result<Text, Failure> {
        match self {
            Printing::Folder(_) if job.holds_secret => Err(Failure::Unavailable),
            Printing::Folder(dir) => super::save_pdf(dir, job.name.as_str(), job.pdf.expose()),
            Printing::Viewer(viewer) => viewer.print(job),
            Printing::Ended => Err(Failure::Gone),
        }
    }

    /// The app ends: the sheets with a recovery key this run made go.
    pub(crate) fn end(&mut self) {
        if let Printing::Viewer(viewer) = std::mem::replace(self, Printing::Ended) {
            for dir in &viewer.made {
                wipe_dir(dir);
            }
        }
    }
}

/// The system's PDF viewer, and the folders the sheets are written under.
pub(crate) struct Viewer {
    /// Where a sheet's own folder is made.
    temp: PathBuf,
    /// Where the folder of a sheet with a recovery key is made.
    keys: PathBuf,
    open: Opener,
    /// The folders this run made for sheets with a recovery key.
    made: Vec<PathBuf>,
}

impl Viewer {
    /// The system's viewer, over its temporary folder. What an earlier run left of a sheet with a
    /// recovery key is removed.
    pub(crate) fn of_system() -> Viewer {
        Viewer::new(std::env::temp_dir(), key_base(), Box::new(super::open_file))
    }

    /// One whose sheets go under `temp`, those with a recovery key under `keys`, opened by `open`.
    pub(crate) fn new(temp: PathBuf, keys: PathBuf, open: Opener) -> Viewer {
        sweep(&keys);
        Viewer {
            temp,
            keys,
            open,
            made: Vec::new(),
        }
    }

    fn print(&mut self, job: &PrintJob) -> Result<Text, Failure> {
        let name = faraday_files::checked(job.name.as_str()).map_err(|_| Failure::Gone)?;
        let pdf = job.pdf.expose();
        if !job.holds_secret {
            let path = stamped_folder(&self.temp, PREFIX)?.join(name);
            fs::write(&path, pdf).map_err(|e| io_failure(&e))?;
            (self.open)(&path)?;
            return Ok(Text::of(&path.display().to_string()));
        }
        let dir = key_folder(&self.keys)?;
        self.made.push(dir.clone());
        let path = dir.join(name);
        let opened = write_private(&path, pdf)
            .map_err(|e| io_failure(&e))
            .and_then(|()| (self.open)(&path));
        // A sheet nobody can see does not stay until the Starter ends.
        if let Err(why) = opened {
            wipe_dir(&dir);
            return Err(why);
        }
        Ok(Text::of(&path.display().to_string()))
    }
}

/// A new folder `prefix…` under `base`, named by this process and the time: `create_dir` fails
/// where the name is taken.
fn stamped_folder(base: &Path, prefix: &str) -> Result<PathBuf, Failure> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = base.join(format!("{prefix}{}-{stamp}", std::process::id()));
    fs::create_dir(&dir).map_err(|e| io_failure(&e))?;
    Ok(dir)
}

/// The folder the key sheets' folders are made in and swept from. On Windows the system's
/// temporary folder, which is the user's own. Elsewhere the user's runtime folder
/// (`XDG_RUNTIME_DIR`) where it is theirs and no one else can open it, else the system's temporary
/// folder.
fn key_base() -> PathBuf {
    key_base_from(std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from))
}

/// [`key_base`] with the runtime folder given.
fn key_base_from(runtime: Option<PathBuf>) -> PathBuf {
    #[cfg(unix)]
    if let Some(p) = runtime.filter(|p| p.is_absolute() && private_dir(p)) {
        return p;
    }
    #[cfg(not(unix))]
    drop(runtime);
    std::env::temp_dir()
}

/// A new folder under `base` for one sheet with a recovery key. Where files have owners its name
/// is random, it is made for this user alone, and it is checked afterwards to be a folder (not a
/// link) of this user's that no one else can open; if anything is off it is not used.
fn key_folder(base: &Path) -> Result<PathBuf, Failure> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        let random = random_name().ok_or(Failure::Unavailable)?;
        let dir = base.join(format!("{KEY_PREFIX}{random}"));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|_| Failure::Unavailable)?;
        if !private_dir(&dir) {
            let _ = fs::remove_dir(&dir);
            return Err(Failure::Unavailable);
        }
        Ok(dir)
    }
    #[cfg(not(unix))]
    stamped_folder(base, KEY_PREFIX).map_err(|_| Failure::Unavailable)
}

/// Writes `bytes` in the new file `path`, which only this user can read where files have owners.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
}

/// Whether `path` is itself a folder (not a link) of this user's that no one else can open.
#[cfg(unix)]
fn private_dir(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Some(me) = my_uid() else {
        return false;
    };
    path.symlink_metadata()
        .is_ok_and(|m| m.is_dir() && m.uid() == me && m.mode() & 0o077 == 0)
}

/// This user's number, found by making a file in the temporary folder under a name nobody can
/// foresee.
#[cfg(unix)]
fn my_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    let probe = std::env::temp_dir().join(format!(".faraday-uid-{}", random_name()?));
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .ok()?;
    let uid = probe.symlink_metadata().ok().map(|m| m.uid());
    let _ = fs::remove_file(&probe);
    uid
}

/// Sixteen random bytes as hex, from the system. `None` if it gives none.
#[cfg(unix)]
fn random_name() -> Option<String> {
    use std::io::Read as _;
    let mut b = [0u8; 16];
    fs::File::open("/dev/urandom")
        .ok()?
        .read_exact(&mut b)
        .ok()?;
    Some(faraday_crypto::hex::encode_string(&b).as_str().to_owned())
}

/// Removes every `faraday-key-…` folder in `base`, each regular file in it overwritten first: what
/// an earlier run could not remove. A link is never followed, and where files have owners only a
/// folder of this user's that no one else can open is walked.
fn sweep(base: &Path) {
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for e in entries.flatten() {
        let named = e
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(KEY_PREFIX));
        let path = e.path();
        #[cfg(unix)]
        let ours = named && private_dir(&path);
        #[cfg(not(unix))]
        let ours = named;
        if ours {
            wipe_dir(&path);
        }
    }
}

/// Overwrites every regular file in `dir` with zeros, then removes the folder if nothing else is
/// left in it. A link, a folder or any other entry is left as it is, and a file is checked, once
/// open, to be the one listed. Best effort: a file the viewer still holds open on Windows may stay
/// until the next start's sweep.
fn wipe_dir(dir: &Path) {
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let path = e.path();
            let Ok(meta) = path.symlink_metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            if let Ok(mut f) = open_same(&path, &meta) {
                let mut zeros = std::io::Read::take(std::io::repeat(0), meta.len());
                let _ = std::io::copy(&mut zeros, &mut f);
                let _ = f.sync_all();
            }
            let _ = fs::remove_file(&path);
        }
    }
    let _ = fs::remove_dir(dir);
}

/// Opens the regular file `path`, whose link-free metadata is `meta`, for writing, and refuses it
/// when what was opened is not that file (a link put there in between). Nothing is truncated.
fn open_same(path: &Path, meta: &fs::Metadata) -> std::io::Result<fs::File> {
    let f = fs::OpenOptions::new().write(true).open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let now = f.metadata()?;
        if now.dev() != meta.dev() || now.ino() != meta.ino() || !now.is_file() {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
    }
    #[cfg(not(unix))]
    let _ = meta;
    Ok(f)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use faraday_port::bytes::Bytes;

    use super::*;

    /// A folder of this test's own.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("faraday-sheets-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn job(holds_secret: bool) -> PrintJob {
        PrintJob {
            name: Text::of("sheet.pdf"),
            pdf: Bytes::new(b"%PDF 111111-222222".to_vec()),
            holds_secret,
        }
    }

    /// Printing as the Starter's, under `base`, and what its viewer was given to open.
    fn starter(base: &Path) -> (Printing, Arc<Mutex<Vec<PathBuf>>>) {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let seen = opened.clone();
        let viewer = Viewer::new(
            base.to_path_buf(),
            base.to_path_buf(),
            Box::new(move |p| {
                seen.lock().unwrap().push(p.to_path_buf());
                Ok(())
            }),
        );
        (Printing::Viewer(viewer), opened)
    }

    /// Invariant: A sheet with the recovery key opens from a folder made for it alone that only this user can open, in a file only they can read, and both are gone once the Starter ends; a sheet without one opens too and stays.
    /// Regression: A key sheet was written to a folder other users could read, and stayed there (main 14d8f76a0)
    /// Owner: adapter
    #[test]
    fn a_key_sheet_opens_from_a_private_folder_and_goes_when_the_starter_ends() {
        let base = scratch("private");
        let (mut printing, opened) = starter(&base);
        for secret in [true, true, false] {
            printing.print(&job(secret)).unwrap();
        }
        let paths = opened.lock().unwrap().clone();
        #[cfg(unix)]
        for path in &paths[..2] {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(path), 0o600);
            assert_eq!(mode(path.parent().unwrap()), 0o700);
        }
        assert_ne!(paths[0].parent(), paths[1].parent());
        printing.end();
        assert!(!paths[0].parent().unwrap().exists() && !paths[1].parent().unwrap().exists());
        assert!(paths[2].is_file());
        assert!(
            printing.print(&job(true)).is_err(),
            "nothing is written after"
        );
        let _ = fs::remove_dir_all(&base);
    }

    /// Invariant: A PDF that holds a secret is never saved in a print folder.
    /// Regression: the print folder took every PDF, so a recovery key would have stayed in the home folder (main 14d8f76a0)
    /// Owner: adapter
    #[test]
    fn a_print_folder_takes_no_secret() {
        let base = scratch("folder");
        let mut printing = Printing::Folder(base.clone());
        assert_eq!(printing.print(&job(true)), Err(Failure::Unavailable));
        assert_eq!(fs::read_dir(&base).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&base);
    }

    /// Invariant: The Starter's start removes a key sheet an earlier run left, and touches nothing else: not a folder others can open, not a folder of another name, not what a link of its own name leads to.
    /// Regression: The sweep could touch files the Starter did not own (main 14d8f76a0)
    /// Owner: adapter
    #[cfg(unix)]
    #[test]
    fn the_start_sweeps_only_the_key_sheets_of_an_earlier_run() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let base = scratch("sweep");
        let folder = |name: &str, mode: u32| {
            let dir = base.join(name);
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("sheet.pdf"), b"held").unwrap();
            fs::set_permissions(&dir, fs::Permissions::from_mode(mode)).unwrap();
            dir
        };
        let left = folder("faraday-key-left", 0o700);
        let open_to_others = folder("faraday-key-open", 0o755);
        let another = folder("holiday", 0o700);
        symlink(&another, base.join("faraday-key-link")).unwrap();
        // A link inside a swept folder: the file it leads to is not overwritten.
        symlink(another.join("sheet.pdf"), left.join("link")).unwrap();
        drop(starter(&base));
        assert!(!left.join("sheet.pdf").exists());
        for kept in [&open_to_others, &another] {
            assert_eq!(fs::read(kept.join("sheet.pdf")).unwrap(), b"held");
        }
        let _ = fs::remove_dir_all(&base);
    }

    /// Invariant: A key sheet the viewer cannot open does not stay on the computer.
    /// Regression: The recovery key is left in its folder until the Starter ends, for a sheet nobody saw.
    /// Owner: adapter
    #[test]
    fn a_key_sheet_that_cannot_be_opened_is_removed_at_once() {
        let base = scratch("unopened");
        let open: Opener = Box::new(|_| Err(Failure::Unsupported));
        let mut printing = Printing::Viewer(Viewer::new(base.clone(), base.clone(), open));
        assert_eq!(printing.print(&job(true)), Err(Failure::Unsupported));
        assert_eq!(fs::read_dir(&base).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&base);
    }
}

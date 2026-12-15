//! Where the Starter is installed and keeps its settings (`docs/STARTER.md` §5.2), worked out from
//! the home folder and Windows' local application data folder, with no system call.

use std::io::Read;
use std::path::{Path, PathBuf};

use faraday_port::Text;
use faraday_port::system::Os;

/// The settings file's name, in the Starter's own folder.
pub(crate) const SETTINGS_FILE: &str = "settings.txt";

/// The most of the settings file read: it holds one short line.
const SETTINGS_CAP: u64 = 256;

/// The installed Starter's places on this computer.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Places {
    /// The installed program.
    pub(crate) program: PathBuf,
    /// The settings file, written only while the program is in place.
    pub(crate) settings: PathBuf,
}

/// The places for `os`, from the home folder and, on Windows, the local application data folder (the home folder's
/// `AppData\Local` when it is not set). `None` without a home folder.
pub(crate) fn of(os: Os, home: Option<&Path>, local_app_data: Option<&Path>) -> Option<Places> {
    match os {
        Os::Linux => {
            let home = home?;
            Some(Places {
                program: home.join(".local").join("bin").join("faraday-starter"),
                settings: home
                    .join(".local")
                    .join("share")
                    .join("faraday-starter")
                    .join("settings.txt"),
            })
        }
        Os::Windows => {
            let local = match local_app_data {
                Some(l) => l.to_path_buf(),
                None => home?.join("AppData").join("Local"),
            };
            let dir = local.join("Programs").join("Faraday Starter");
            Some(Places {
                program: dir.join("Faraday Starter.exe"),
                settings: dir.join("settings.txt"),
            })
        }
    }
}

/// The places on this computer.
pub(crate) fn here() -> Option<Places> {
    let os = if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    };
    // As install works it out, so the settings file is the installed copy's.
    #[cfg(windows)]
    let local = crate::os::local_app_data();
    #[cfg(not(windows))]
    let local: Option<PathBuf> = None;
    of(os, crate::home().as_deref(), local.as_deref())
}

/// The settings file's text, trimmed, as the app reads it; `None` when it is missing, empty, too
/// long to be the Starter's or not text.
pub(crate) fn read_settings(file: &Path) -> Option<Text> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .ok()?
        .take(SETTINGS_CAP + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > SETTINGS_CAP {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| Text::of(text))
}

/// Removes the settings file, then its folder where that leaves it empty. A file already gone is
/// not an error. The staging file of a write left by a crash goes with it.
pub(crate) fn remove_settings(path: &Path) -> std::io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let _ = std::fs::remove_file(folder.join(format!(".{SETTINGS_FILE}.new")));
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let _ = std::fs::remove_dir(folder);
    Ok(())
}

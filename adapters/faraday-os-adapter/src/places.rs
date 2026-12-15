//! Where the Starter is installed and keeps its settings (`docs/STARTER.md` §5.2), worked out from
//! the home folder and Windows' local application data folder, with no system call.

use std::io::Read;
use std::path::{Path, PathBuf};

use faraday_port::Text;
use faraday_port::system::Os;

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

/// The places for `os`, from the home folder and, on Windows, `LOCALAPPDATA` (the home folder's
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
    let local = std::env::var_os("LOCALAPPDATA")
        .filter(|l| !l.is_empty())
        .map(PathBuf::from);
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

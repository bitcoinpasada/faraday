//! An adapter: `SystemAsk`, `SystemFact`, `settings.txt`, the colour scheme, writing a stick
//! (09 §6; 02 §4.10).
//!
//! [`System`] answers the Starter's operating-system asks on threads of its own (`work`) and
//! tells the facts of this computer: at its start what the Starter reads about it
//! (`docs/STARTER.md` §7.1), the disks as udisks2 lists them, what is of concern, the install and
//! the boot entry, the images wanted and the developer's image; and again before it answers each
//! `CheckAgain`. The root reads the settings file and the colour scheme for its `Start` through
//! [`System::settings`], [`System::settings_file`] and [`System::scheme`].
//!
//! What each platform reads is in `linux` and `windows`; what the readings mean (where the Starter
//! is installed, a USB camera's formats, the colour scheme's words, the firmware's facts) is read
//! in modules with no system call in them, tested on Linux. Every Windows call is in `windows`,
//! behind `cfg(windows)`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use faraday_port::event::Scheme;
use faraday_port::system::SystemAsk;
use faraday_port::{Adapters, Ask, AskId, Effect, Event, Text, Waker};

mod camera;
mod concern;
mod fat;
mod finder;
mod gpt;
mod ids;
mod image;
#[cfg(not(windows))]
mod linux;
mod names;
mod places;
mod scheme;
mod shown;
mod signed;
mod stick;
mod tool;
mod version;
#[cfg(any(windows, test))]
mod windows;
mod work;
mod writer;

#[cfg(test)]
mod tests;

/// The platform's readings and acts.
#[cfg(not(windows))]
use linux as os;
#[cfg(windows)]
use windows as os;

/// What the Starter's root says of how it was started.
#[derive(Debug, Clone, Default)]
pub struct Setup {
    /// The folder a boot file is looked for in and an image is found in (`--downloads`); `None`:
    /// `Downloads` in the home folder.
    pub downloads: Option<Text>,
    /// The developer's image (`--image`), hashed at start.
    pub image: Option<Text>,
}

/// The Starter's operating system.
pub struct System {
    asks: Sender<(AskId, SystemAsk)>,
    events: Receiver<Event>,
}

impl System {
    /// Makes the adapter as the Starter started with no options; it wakes the runtime through the
    /// waker. Its threads start at once and tell this computer's facts first.
    #[must_use]
    pub fn new(waker: Arc<dyn Waker>) -> Self {
        Self::with(waker, Setup::default())
    }

    /// Makes the adapter for the Starter started with `setup`.
    #[must_use]
    pub fn with(waker: Arc<dyn Waker>, setup: Setup) -> Self {
        let downloads = setup
            .downloads
            .as_ref()
            .map_or_else(downloads_folder, |d| PathBuf::from(d.as_str()));
        let image = setup.image.as_ref().map(|i| PathBuf::from(i.as_str()));
        Self::made(
            waker,
            work::Env {
                downloads,
                image,
                host: os::Host::default(),
            },
        )
    }

    /// The adapter over `env`: tests give it a home of their own.
    fn made(waker: Arc<dyn Waker>, env: work::Env) -> Self {
        let (asks, asked) = mpsc::channel();
        let (out, events) = mpsc::channel();
        work::start(env, asked, out, waker);
        System { asks, events }
    }

    /// The person's Downloads folder, for the desktop adapter to look in the one this adapter does.
    #[must_use]
    pub fn downloads() -> Text {
        Text::of(&downloads_folder().display().to_string())
    }

    /// The Starter's settings text, read from its settings file whether or not the copy running
    /// is the installed one (`docs/STARTER.md` §5.2), for the root's `Start`; `None` when there is
    /// none or it cannot be read. The app reads it.
    #[must_use]
    pub fn settings() -> Option<Text> {
        places::here().and_then(|p| places::read_settings(&p.settings))
    }

    /// The settings file, while the Starter is installed (its program is in place), for the
    /// desktop adapter's `keep_settings_in`; `None` otherwise, and then no setting is kept.
    #[must_use]
    pub fn settings_file() -> Option<Text> {
        let p = places::here()?;
        p.program
            .is_file()
            .then(|| Text::of(&p.settings.display().to_string()))
    }

    /// This computer's light or dark scheme, as its own setting asks apps, for the root's `Start`;
    /// `None` where the setting says neither or cannot be read (`docs/STARTER.md` §5.3). Costs a
    /// registry read on Windows and up to 0.7 seconds of running `gsettings` on Linux.
    #[must_use]
    pub fn scheme() -> Option<Scheme> {
        os::scheme()
    }
}

impl Adapters for System {
    fn carry(&mut self, effect: Effect) {
        match effect {
            Effect::Ask(id, Ask::System(ask)) => {
                // The thread ends only with the adapter, so a send fails only as it is dropped.
                let _ = self.asks.send((id, ask));
            }
            Effect::Ask(id, ask) => {
                // The root routes each ask to its family's adapter: this one is not the system's.
                eprintln!("faraday: the system adapter does not carry {id:?} {ask:?}");
            }
            // No order is the system's: a lock or a reset leaves this computer's facts as they are.
            Effect::Order(_) => {}
        }
    }

    fn poll(&mut self) -> Option<Event> {
        self.events.try_recv().ok()
    }
}

/// Answers the arguments of a copy the Starter starts of itself, and of the recordings, before
/// anything else is made: on Windows the elevated copy that writes a stick, reads one's version or
/// takes a BitLocker step (`docs/STARTER.md` §2). `None`: the program goes on as the Starter.
#[must_use]
pub fn early(args: &[String]) -> Option<ExitCode> {
    #[cfg(windows)]
    return os::early(args);
    #[cfg(not(windows))]
    {
        let _ = args;
        None
    }
}

/// The memory this computer has free now, in MiB, where the storage adapter has no reading of its
/// own: Windows. `None` elsewhere, and where Windows does not say.
#[must_use]
pub fn free_memory_mib() -> Option<u32> {
    #[cfg(windows)]
    return os::free_memory_mib();
    #[cfg(not(windows))]
    None
}

/// What is left to do once the window has closed: on Windows, after an uninstall run from the
/// installed Starter, the command that removes its own file and folder. The root calls it last.
pub fn exiting() {
    #[cfg(windows)]
    os::exiting();
}

/// The person's Downloads folder, where `--downloads` names none: where Windows has it, else
/// `Downloads` in the home folder.
fn downloads_folder() -> PathBuf {
    #[cfg(windows)]
    if let Some(folder) = os::downloads_folder() {
        return folder;
    }
    home().map_or_else(|| PathBuf::from("Downloads"), |h| h.join("Downloads"))
}

/// The person's home folder: `HOME`, and on Windows `USERPROFILE` when `HOME` is not set.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

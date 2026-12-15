//! An adapter: `SystemAsk`, `SystemFact`, `settings.txt`, the colour scheme, writing a stick
//! (09 §6; 02 §4.10).
//!
//! [`System`] answers the Starter's operating-system asks on a thread of its own and tells the
//! facts of this computer: at its start what the Starter reads about it (`docs/STARTER.md` §7.1)
//! and that this build has no writer yet, and again before it answers each `CheckAgain`. The root
//! reads the settings file and the colour scheme for its `Start` through [`System::settings`],
//! [`System::settings_file`] and [`System::scheme`].
//!
//! What each platform reads is in `linux` and `windows`; what the readings mean (where the Starter
//! is installed, a USB camera's formats, the colour scheme's words, the firmware's facts) is read
//! in modules with no system call in them, tested on Linux. Every Windows call is in `windows`,
//! behind `cfg(windows)`.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use faraday_port::event::{Scheme, SystemFact};
use faraday_port::system::{Computer, Reason, SystemAnswer, SystemAsk, Version};
use faraday_port::{Adapters, Answer, Ask, AskId, Effect, Event, Text, Waker};

mod camera;
#[cfg(not(windows))]
mod linux;
mod places;
mod scheme;
mod tool;
#[cfg(windows)]
mod windows;

#[cfg(test)]
mod tests;

/// The platform's readings and acts.
#[cfg(not(windows))]
use linux as os;
#[cfg(windows)]
use windows as os;

/// The Starter's operating system.
pub struct System {
    asks: Sender<(AskId, SystemAsk)>,
    events: Receiver<Event>,
}

impl System {
    /// Makes the adapter; it wakes the runtime through the waker. Its thread starts at once and
    /// tells this computer's facts first.
    #[must_use]
    pub fn new(waker: Arc<dyn Waker>) -> Self {
        let (asks, asked) = mpsc::channel();
        let (out, events) = mpsc::channel();
        work(asked, out, waker);
        System { asks, events }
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

/// Runs the asks one at a time, off the caller's thread, after telling the facts.
fn work(asked: Receiver<(AskId, SystemAsk)>, out: Sender<Event>, waker: Arc<dyn Waker>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("system"))
        .spawn(move || {
            let tell = |event: Event| {
                let sent = out.send(event).is_ok();
                waker.wake();
                sent
            };
            if !facts().into_iter().all(|f| tell(Event::System(f))) {
                return;
            }
            for (id, ask) in asked {
                // `CheckAgain`'s answer comes after the facts it made, so the app knows the check
                // is done (02 §4.10).
                if matches!(ask, SystemAsk::CheckAgain)
                    && !facts().into_iter().all(|f| tell(Event::System(f)))
                {
                    return;
                }
                if !tell(Event::Answer(id, Answer::System(answer(ask)))) {
                    return;
                }
            }
        });
    drop(spawned);
}

/// What the Starter is told of this computer: what it reads about it, and that this build writes
/// no stick (the writer is not built: udisks2 on Linux, the elevated copy on Windows).
fn facts() -> Vec<SystemFact> {
    vec![SystemFact::Computer(computer()), SystemFact::NoWriter]
}

/// What the Starter reads about this computer (`docs/STARTER.md` §7.1).
fn computer() -> Computer {
    os::computer()
}

/// The answer to one ask. What this build does not carry yet is answered `NotCarried`, as the
/// fixtures answer it, never left unanswered.
fn answer(ask: SystemAsk) -> SystemAnswer {
    let no = || Reason::NotCarried;
    match ask {
        SystemAsk::RestartIntoFirmware => {
            SystemAnswer::RestartIntoFirmware(os::restart_into_firmware())
        }
        SystemAsk::CheckAgain => SystemAnswer::CheckedAgain,
        // BitLocker is not read (F33); its suspension and key (F49) need the elevated copy.
        SystemAsk::ReadBitLocker => SystemAnswer::ReadBitLocker(None),
        SystemAsk::BitLocker(step) => SystemAnswer::BitLocker {
            step,
            result: Err(no()),
        },
        SystemAsk::ReadRecoveryKey => SystemAnswer::RecoveryKey(Err(no())),
        SystemAsk::WriteStick(_) => SystemAnswer::WriteStick(Err(no())),
        SystemAsk::Install => SystemAnswer::Install(Err(no())),
        SystemAsk::Uninstall => SystemAnswer::Uninstall(Err(no())),
        SystemAsk::RemoveBootEntry => SystemAnswer::RemoveBootEntry(Err(no())),
        SystemAsk::RestartFromStick { .. } => {
            SystemAnswer::RestartFromStick(os::restart_from_stick())
        }
        SystemAsk::ReadVersion {
            disk, serial, size, ..
        } => SystemAnswer::VersionRead {
            disk,
            serial,
            size,
            version: Version {
                result: Err(no()),
                signed: None,
            },
        },
        SystemAsk::ListBootFiles => SystemAnswer::BootFiles {
            folder: Text::new(),
            files: Vec::new(),
        },
        SystemAsk::JudgeBoot {
            disk,
            serial,
            size,
            sha256,
            want,
            ..
        } => SystemAnswer::BootJudged {
            disk,
            serial,
            size,
            sha256,
            want,
            signed: None,
        },
        SystemAsk::CheckBootFile { path, .. } => SystemAnswer::BootFileChecked {
            path,
            result: Err(no()),
        },
        SystemAsk::FindImages { .. } => SystemAnswer::ImagesFound(Vec::new()),
        // The desktop adapter makes the Demo's sticks (06 §5.3): the root routes this ask there.
        SystemAsk::PrepareDemoSticks => SystemAnswer::PrepareDemoSticks(Err(no())),
    }
}

/// The person's home folder: `HOME`, and on Windows `USERPROFILE` when `HOME` is not set.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

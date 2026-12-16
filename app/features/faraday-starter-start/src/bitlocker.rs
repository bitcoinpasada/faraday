//! BitLocker on the system drive as the Start page knows it (`docs/STARTER.md` §6.2, F49): what
//! was read, the one step it allows, and the recovery key's read for the sheet.

use faraday_kernel::{Public, View};
use faraday_port::Text;
use faraday_port::system::{BitLocker, BitLockerStep, Computer, Os, Protection};

use crate::State;

/// BitLocker's protection, as last read.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Guard {
    /// Protection is on.
    On,
    /// Protection is suspended.
    Suspended,
    /// The drive is not protected.
    Off,
    /// Windows answered something that is none of these.
    Unknown,
}

/// The system drive as last read.
#[derive(Public, PartialEq, Eq)]
pub struct Drive {
    /// Its letter (`C:`).
    pub(crate) letter: Text,
    /// Its protection.
    pub(crate) guard: Guard,
    /// How many more times Windows starts before a suspension ends: none where it was not read.
    pub(crate) starts_left: Option<u32>,
}

/// The recovery key's read for the sheet. The keys themselves are never kept: the sheet is made
/// in the step that takes them.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum KeyRead {
    /// None is under way.
    No,
    /// Asked by Print, and the sheet is made when it ends.
    Wanted,
    /// Asked by Print, but the page was left since: what it gives is dropped.
    Dropped,
}

impl State {
    /// Takes what was read. The read without elevation has no count: the one the elevated copy
    /// read in this run stands while the drive stays suspended (Windows has not started since).
    pub(crate) fn drive_read(&mut self, read: Option<BitLocker>) {
        let kept = self
            .drive
            .as_ref()
            .filter(|d| d.guard == Guard::Suspended)
            .and_then(|d| d.starts_left);
        self.drive = read.map(|b| {
            let guard = match b.protection {
                Protection::On => Guard::On,
                Protection::Suspended => Guard::Suspended,
                Protection::None => Guard::Off,
                Protection::Unknown => Guard::Unknown,
            };
            Drive {
                letter: b.drive,
                guard,
                starts_left: b.starts_left.or(kept).filter(|_| guard == Guard::Suspended),
            }
        });
    }

    /// Whether the last read says the system drive is protected now.
    pub(crate) fn protected(&self) -> bool {
        self.drive.as_ref().is_some_and(|d| d.guard == Guard::On)
    }

    /// The drive whose BitLocker the page offers a step and the key on the sheet for: on Windows,
    /// with protection on or suspended as last read. Not encrypted, or not read, offers nothing.
    pub(crate) fn bitlocker_offered(&self, view: &View<'_>) -> Option<&Drive> {
        self.drive
            .as_ref()
            .filter(|d| on_windows(view) && matches!(d.guard, Guard::On | Guard::Suspended))
    }

    /// Whether BitLocker's state on this Windows computer is not known: not yet read, the read
    /// failed, or Windows gave an answer that is none of the three (§6.2).
    pub(crate) fn bitlocker_unread(&self, view: &View<'_>) -> bool {
        on_windows(view)
            && self
                .drive
                .as_ref()
                .is_none_or(|d| d.guard == Guard::Unknown)
    }

    /// Whether the restart is a hold (F136): on Windows, BitLocker is on or not read, neither
    /// suspended nor with its recovery key printed in this run, so Windows may ask for the key at
    /// the next start. An unencrypted computer whose state was not read is held too: not knowing
    /// fails closed.
    pub(crate) fn restart_needs_key(&self, view: &View<'_>) -> bool {
        !self.key_printed && (self.bitlocker_unread(view) || (on_windows(view) && self.protected()))
    }

    /// Whether the drive is as `step` needs it: Suspend with protection on, Resume while
    /// suspended.
    pub(crate) fn step_open(&self, step: BitLockerStep, view: &View<'_>) -> bool {
        let want = match step {
            BitLockerStep::Suspend => Guard::On,
            BitLockerStep::Resume => Guard::Suspended,
        };
        self.bitlocker_offered(view)
            .is_some_and(|d| d.guard == want)
    }
}

/// Whether the computer read is a Windows one.
fn on_windows(view: &View<'_>) -> bool {
    view.facts
        .system
        .computer
        .as_ref()
        .is_some_and(|c: &Computer| c.os == Os::Windows)
}

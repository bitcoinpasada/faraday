use faraday_kernel::{AtLock, FileId, Public, Ticket};
use faraday_keys::vault::VaultId;
use faraday_port::Text;

use crate::facts::Shown;
use crate::release::Judged;

/// The keys a sheet is about: the open vault that holds them and the owner GUID, which names the
/// record whatever place it is at when the vault changes.
#[derive(Public, PartialEq, Eq)]
pub struct Subject {
    /// The open vault that holds the keys.
    pub vault: VaultId,
    /// The owner GUID.
    pub owner: [u8; 16],
}

/// How far the keys' backup is written, where a backup flow made them (`main`'s `BackupRow`):
/// none for keys unlocked from a stick, which sign at once.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Backup {
    /// The sticks written.
    pub written: usize,
    /// The sticks the plan gives the keys.
    pub places: usize,
    /// Every place is written: the keys no longer wait.
    pub all: bool,
}

/// Which page of the sheet is on show (`main`'s `sb_images` and `sb_sign`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The record's enrolment controls.
    Keys,
    /// Sign or check: the Inbox's EFI images.
    Images,
    /// Sign the image picked.
    Sign(FileId),
}

/// The backup flow's Make in flight: its own slot, which the sheet's asks and the sheet going
/// down leave alone, so the flow is always answered (rule A25).
#[derive(Public)]
pub(crate) enum Making {
    /// The draw is asked.
    Draw { by: Ticket, owner: Text, now: u64 },
    /// The keys are being made on the pool.
    Pool { by: Ticket },
}

/// What an answer of the sheet in flight is for. One at a time: while one waits, the sheet takes
/// no press but Close.
#[derive(Public)]
pub(crate) enum Stage {
    /// Enrolment files for these keys: the draw is asked.
    Enrol { subject: Subject, now: u64 },
    /// Taking the image, `SHA256SUMS` and its signature to judge an image: `then` says what
    /// the judgement is for.
    Collect(Collect),
    /// Signing: the release is judged and the blinding draw is asked.
    Signing(Collect),
    /// Taking the image to check its signature against the db certificate.
    Checking { name: Text },
    /// Files put in the Outbox: how many were asked, how many have answered and how many were
    /// put, and what to say of them.
    Putting {
        asked: u32,
        answered: u32,
        put: u32,
        what: Put,
    },
}

/// What the files put in the Outbox are.
#[derive(Public)]
pub(crate) enum Put {
    Enrolment,
    Signed(Text),
}

/// What a judgement of an image is for.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Then {
    /// Show it on the Sign page.
    Pick,
    /// Sign the image if it passes.
    Sign,
}

/// What came of each file taken: waiting, absent (not in the Inbox) or the bytes.
#[derive(Public)]
pub(crate) enum Got {
    Waiting,
    Absent,
    Is(Vec<u8>),
}

impl Got {
    pub(crate) fn bytes(&self) -> Option<&[u8]> {
        match self {
            Got::Is(b) => Some(b),
            Got::Waiting | Got::Absent => None,
        }
    }
}

/// An image taken with the sums beside it.
#[derive(Public)]
pub(crate) struct Collect {
    pub(crate) file: FileId,
    pub(crate) name: Text,
    pub(crate) efi: bool,
    pub(crate) then: Then,
    pub(crate) image: Got,
    pub(crate) sums: Got,
    pub(crate) signature: Got,
}

impl Collect {
    /// Every file asked has answered.
    pub(crate) fn complete(&self) -> bool {
        ![&self.image, &self.sums, &self.signature]
            .iter()
            .any(|g| matches!(g, Got::Waiting))
    }
}

/// The sheet: what is up and what is in flight. Nothing here is secret: the keys stay in the
/// open vault, a made key is moved out whole in the answer, and every file held is public.
#[derive(AtLock)]
pub struct State {
    /// The keys the sheet is about; none while the sheet is down.
    #[lock(public)]
    pub(crate) subject: Option<Subject>,
    /// What the record shows, read when the sheet opened and when the vault changed.
    #[lock(public)]
    pub(crate) shown: Option<Shown>,
    /// The page the sheet is over is not shown: the sheet is off the screen until it is.
    #[lock(public)]
    pub(crate) away: bool,
    #[lock(public)]
    pub(crate) page: Page,
    /// How far the keys' backup is written, as the sheet opened: while it waits, signing and
    /// enrolment open the backup first.
    #[lock(public)]
    pub(crate) backup: Option<Backup>,
    /// Enrolment under the owner's keys alone (`main`'s `sb_own_only`).
    #[lock(public)]
    pub(crate) own_only: bool,
    /// The image picked and what the release check found of it.
    #[lock(public)]
    pub(crate) picked: Option<(FileId, Judged)>,
    /// The last check's line.
    #[lock(public)]
    pub(crate) checked: Option<Text>,
    /// The ask in flight, by its ticket.
    #[lock(public)]
    pub(crate) pending: Option<(u32, Stage)>,
    /// The backup flow's Make in flight, by its ticket.
    #[lock(public)]
    pub(crate) making: Option<(u32, Making)>,
    #[lock(public)]
    pub(crate) ticket: u32,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            subject: None,
            shown: None,
            away: false,
            page: Page::Keys,
            backup: None,
            own_only: false,
            picked: None,
            checked: None,
            pending: None,
            making: None,
            ticket: 0,
        }
    }

    /// The keys wait for their backup: made in a flow and not yet written to every place.
    pub(crate) fn waits(&self) -> bool {
        self.backup.is_some_and(|b| !b.all)
    }

    /// Whether the sheet is up: the keys-area composite draws it only then.
    #[must_use]
    pub fn up(&self) -> bool {
        self.subject.is_some() && !self.away
    }

    /// Whether the sheet is off the screen with the page it was up over, to come back with it.
    #[must_use]
    pub fn away(&self) -> bool {
        self.subject.is_some() && self.away
    }

    /// The page on show.
    #[must_use]
    pub fn page(&self) -> Page {
        self.page
    }

    /// The image picked and what the release check found of it.
    #[must_use]
    pub fn picked(&self) -> Option<&(FileId, Judged)> {
        self.picked.as_ref()
    }

    /// The last check's line.
    #[must_use]
    pub fn checked(&self) -> Option<&Text> {
        self.checked.as_ref()
    }

    /// A new ask replaces what waited: its answer comes to no one.
    pub(crate) fn begin(&mut self, stage: Stage) -> u32 {
        self.ticket = self.ticket.wrapping_add(1);
        self.pending = Some((self.ticket, stage));
        self.ticket
    }

    /// The Make in flight starts or moves on, under a ticket of its own.
    pub(crate) fn begin_make(&mut self, making: Making) -> u32 {
        self.ticket = self.ticket.wrapping_add(1);
        self.making = Some((self.ticket, making));
        self.ticket
    }

    /// The Make of `ticket`, when it is the one in flight.
    pub(crate) fn take_make(&mut self, ticket: u32) -> Option<Making> {
        self.making.take_if(|(t, _)| *t == ticket).map(|(_, m)| m)
    }

    /// The stage of `ticket`, when it is the ask in flight; a late answer, or one of another
    /// ask, finds none.
    pub(crate) fn take(&mut self, ticket: u32) -> Option<Stage> {
        self.pending.take_if(|(t, _)| *t == ticket).map(|(_, s)| s)
    }

    /// The sign page's and the images' state back to the record's page (`main`'s `sb_reset`).
    pub(crate) fn reset(&mut self) {
        self.page = Page::Keys;
        self.picked = None;
        self.checked = None;
    }

    /// The sheet goes down; what the sheet asked is answered to no one. The backup flow's Make is
    /// not the sheet's and goes on.
    pub(crate) fn close(&mut self) {
        self.subject = None;
        self.shown = None;
        self.away = false;
        self.page = Page::Keys;
        self.backup = None;
        self.picked = None;
        self.checked = None;
        self.pending = None;
    }
}

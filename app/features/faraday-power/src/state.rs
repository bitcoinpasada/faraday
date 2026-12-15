use faraday_codec::qr::QrMatrix;
use faraday_kernel::{AtLock, Holds, Wiped};

use crate::{Locked, Which};

/// The sheet on show. A lock leaves it (the next build starts over).
#[derive(AtLock)]
pub struct State {
    #[lock(public)]
    sheet: Option<Which>,
    /// The Lock sheet on show is a mode change's, and the mode it asks for (`Mode::index`): it
    /// says "Change to X?". Public data, and still dropped with the sheet.
    #[lock(public)]
    mode_change: Option<u8>,
    /// The mode a mode change's Lock asked for, from the press until the lock goes on or stops:
    /// a stopped lock shows the sheet again over it.
    #[lock(public)]
    lock_mode: Option<u8>,
    /// The sheet the idle warning came over, which comes back when the warning is put away.
    #[lock(public)]
    under: Option<Which>,
    /// When the idle count began: the first wall second this build saw (the runtime's last input
    /// reads 0 until the first one), and again each time a job ran.
    #[lock(public)]
    since: Option<u64>,
    /// The whole minutes the person had been idle when the warning came up, frozen so the sheet
    /// does not change under their eyes.
    #[lock(public)]
    warn_min: u64,
    /// A held key's words were put away at the warning time since the last input.
    #[lock(public)]
    masked: bool,
    /// The idle lock or the idle power-off was begun: it is not begun twice.
    #[lock(public)]
    ending: bool,
    /// What the lock before this build was, when this build follows one.
    #[lock(public)]
    locked: Option<Locked>,
    /// The milliseconds without input the lock before this build carried, counted on toward the
    /// idle power-off until the first input.
    #[lock(public)]
    carried_ms: u64,
    /// The idle time the idle lock began after: what the lock carries.
    #[lock(public)]
    idle_at_lock: Option<u64>,
    /// The code of the Secure Boot guide's address, made once when the Power sheet first shows
    /// the reminder (`main`'s `public_qr`). Public: the address is the website's.
    #[lock(kept)]
    guide_code: Wiped<Option<QrMatrix>>,
}

impl State {
    pub(crate) fn new(sheet: Option<Which>) -> State {
        State {
            sheet,
            mode_change: None,
            lock_mode: None,
            under: None,
            since: None,
            warn_min: 0,
            masked: false,
            ending: false,
            locked: None,
            carried_ms: 0,
            idle_at_lock: None,
            guide_code: Wiped::new(None, |_| Holds::NONE, |q| *q = None),
        }
    }

    /// The build that follows a lock: the Locked sheet up, and the idle time counted on.
    pub(crate) fn after_lock(locked: Locked) -> State {
        let mut state = State::new(Some(Which::Locked));
        state.carried_ms = match locked {
            Locked::Idle(ms) => ms,
            Locked::Asked => 0,
        };
        state.locked = Some(locked);
        state
    }

    /// The code of the Secure Boot guide's address, once made.
    pub(crate) fn guide_code(&self) -> Option<&QrMatrix> {
        self.guide_code.as_ref()
    }

    /// Keeps the code of the Secure Boot guide's address.
    pub(crate) fn set_guide_code(&mut self, code: Option<QrMatrix>) {
        *self.guide_code = code;
    }

    /// The sheet on show, if one is.
    #[must_use]
    pub fn sheet(&self) -> Option<Which> {
        self.sheet
    }

    /// The mode the Lock sheet on show asks for, when it is a mode change's.
    #[must_use]
    pub fn mode_change(&self) -> Option<u8> {
        self.mode_change
    }

    /// The sheet the idle warning came over.
    #[must_use]
    pub fn under(&self) -> Option<Which> {
        self.under
    }

    /// The whole minutes of idleness the warning on show was raised at.
    #[must_use]
    pub fn warn_min(&self) -> u64 {
        self.warn_min
    }

    pub(crate) fn set_lock_mode(&mut self, mode: Option<u8>) {
        self.lock_mode = mode;
    }

    pub(crate) fn take_lock_mode(&mut self) -> Option<u8> {
        self.lock_mode.take()
    }

    pub(crate) fn set_mode_change(&mut self, mode: Option<u8>) {
        self.mode_change = mode;
    }

    pub(crate) fn show(&mut self, sheet: Option<Which>) {
        if sheet != Some(Which::LockAsk) {
            self.mode_change = None;
        }
        if sheet != Some(Which::IdleWarn) {
            self.under = None;
        }
        self.sheet = sheet;
    }

    pub(crate) fn warn_over(&mut self, under: Option<Which>, min: u64) {
        self.under = under;
        self.warn_min = min;
    }

    pub(crate) fn since(&self) -> Option<u64> {
        self.since
    }

    pub(crate) fn set_since(&mut self, now_ms: u64) {
        self.since = Some(now_ms);
    }

    /// The idle warning has put every secret away and the person has not returned: the hide
    /// stands (`Top::Hiding`). It falls at the first tick after input, or at once when the
    /// warning's own press puts it away.
    #[must_use]
    pub fn hiding(&self) -> bool {
        self.masked
    }

    pub(crate) fn masked(&self) -> bool {
        self.masked
    }

    pub(crate) fn set_masked(&mut self, masked: bool) {
        self.masked = masked;
    }

    pub(crate) fn ending(&self) -> bool {
        self.ending
    }

    pub(crate) fn set_ending(&mut self, ending: bool) {
        self.ending = ending;
    }

    /// What the lock before this build was; `None` when this build does not follow one.
    #[must_use]
    pub fn locked(&self) -> Option<Locked> {
        self.locked
    }

    pub(crate) fn carried_ms(&self) -> u64 {
        self.carried_ms
    }

    pub(crate) fn set_carried_ms(&mut self, ms: u64) {
        self.carried_ms = ms;
    }

    pub(crate) fn idle_at_lock(&self) -> Option<u64> {
        self.idle_at_lock
    }

    pub(crate) fn set_idle_at_lock(&mut self, ms: Option<u64>) {
        self.idle_at_lock = ms;
    }
}

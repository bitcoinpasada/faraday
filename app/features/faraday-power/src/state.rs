use faraday_kernel::AtLock;

use crate::Which;

/// The sheet on show. A lock leaves it (the next build starts over).
#[derive(AtLock)]
pub struct State {
    #[lock(public)]
    sheet: Option<Which>,
    /// The Lock sheet on show is a mode change's, and the mode it asks for (`Mode::index`): it
    /// says "Change to X?". Public data, and still dropped with the sheet.
    #[lock(public)]
    mode_change: Option<u8>,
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
}

impl State {
    pub(crate) fn new(sheet: Option<Which>) -> State {
        State {
            sheet,
            mode_change: None,
            under: None,
            since: None,
            warn_min: 0,
            masked: false,
            ending: false,
        }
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
}

use faraday_kernel::{AtLock, WalletId};

use crate::PublicFile;

#[derive(AtLock)]
/// The feature's own state: the wallet whose sheet is up and the kind being made. Everything is
/// public (a wallet's public files are made from its public policy), so a lock keeps nothing.
pub struct State {
    /// The wallet whose Public files sheet is up.
    #[lock(public)]
    open: Option<WalletId>,
    /// The kind being made, while its worker runs.
    #[lock(public)]
    making: Option<PublicFile>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            open: None,
            making: None,
        }
    }

    /// The wallet whose sheet is up.
    #[must_use]
    pub fn open(&self) -> Option<WalletId> {
        self.open
    }

    pub(crate) fn set_open(&mut self, id: Option<WalletId>) {
        self.open = id;
        self.making = None;
    }

    pub(crate) fn making(&self) -> Option<PublicFile> {
        self.making
    }

    pub(crate) fn set_making(&mut self, what: Option<PublicFile>) {
        self.making = what;
    }
}

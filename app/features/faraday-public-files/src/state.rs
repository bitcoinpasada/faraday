use faraday_kernel::{AtLock, WalletId};

use faraday_plan::Item;

use crate::{CodeRow, PublicFile};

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
    /// The row whose code is being made, while its worker runs.
    #[lock(public)]
    coding: Option<CodeRow>,
    /// The wallet's keys loaded here as the sheet opened: the fingerprint of each and whether it
    /// has a signed record.
    #[lock(public)]
    keys: Vec<([u8; 4], bool)>,
    /// More options was pressed.
    #[lock(public)]
    more: bool,
    /// The wallet stands open only for one key's code, asked from the key's details: no sheet is
    /// drawn, and it is put away with the code.
    #[lock(public)]
    quiet: bool,
    /// The wallet and the checklist's item whose files are being made for Back up.
    #[lock(public)]
    listing: Option<(WalletId, Item)>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            open: None,
            making: None,
            coding: None,
            keys: Vec::new(),
            more: false,
            quiet: false,
            listing: None,
        }
    }

    /// The wallet whose sheet is up.
    #[must_use]
    pub fn open(&self) -> Option<WalletId> {
        self.open
    }

    pub(crate) fn set_open(&mut self, id: Option<WalletId>, keys: Vec<([u8; 4], bool)>) {
        self.open = id;
        self.making = None;
        self.coding = None;
        self.keys = keys;
        self.more = false;
        self.quiet = false;
    }

    /// Whether the wallet stands open for one key's code alone.
    pub(crate) fn quiet(&self) -> bool {
        self.quiet
    }

    /// The wallet stands open for one key's code alone: no sheet.
    pub(crate) fn set_quiet(&mut self) {
        self.quiet = true;
    }

    /// Whether a file or a code is being made for the sheet: one at a time.
    pub(crate) fn busy(&self) -> bool {
        self.making.is_some() || self.coding.is_some()
    }

    pub(crate) fn coding(&self) -> Option<CodeRow> {
        self.coding
    }

    pub(crate) fn set_coding(&mut self, row: Option<CodeRow>) {
        self.coding = row;
    }

    pub(crate) fn keys(&self) -> &[([u8; 4], bool)] {
        &self.keys
    }

    pub(crate) fn more(&self) -> bool {
        self.more
    }

    pub(crate) fn show_more(&mut self) {
        self.more = true;
    }

    pub(crate) fn making(&self) -> Option<PublicFile> {
        self.making
    }

    pub(crate) fn set_making(&mut self, what: Option<PublicFile>) {
        self.making = what;
    }

    pub(crate) fn listing(&self) -> Option<(WalletId, Item)> {
        self.listing
    }

    pub(crate) fn set_listing(&mut self, to: Option<(WalletId, Item)>) {
        self.listing = to;
    }
}

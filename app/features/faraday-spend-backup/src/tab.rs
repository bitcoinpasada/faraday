//! The tab's pages, its route, the card open and what came in (`main`'s `spend_backup/mod.rs`
//! `Route`, `page`, `Open`, `Came`).

use faraday_bip::keys::Fingerprint;
use faraday_kernel::{FileId, Public};

/// How the wallet was opened, set from what came in: a vault unlocked here, a description, or
/// seeds alone.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Route {
    /// A vault unlocked here.
    Vault,
    /// Seeds alone.
    Words,
    /// A wallet description came in.
    Paper,
}

/// The tab's own pages, in order; the spend's steps go between Bring and Away. The numbers are
/// `main`'s `page` constants, which its kept state names (3 was Open the wallet, which is one
/// card with Holding now).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// How to spend bitcoin: the map.
    Map,
    /// Starting from the stick.
    Safe,
    /// What do you have?: everything in the envelope comes in here.
    Holding,
    /// Check the money is really there.
    Check,
    /// Write the payment, online.
    Write,
    /// Bring the transaction here.
    Bring,
    /// Put everything away.
    Away,
}

impl Page {
    /// How many codes `main` numbers the pages with, Open the wallet's included.
    pub const COUNT: usize = 8;

    /// The page's place in `closed`.
    #[must_use]
    pub fn code(self) -> usize {
        match self {
            Page::Map => 0,
            Page::Safe => 1,
            Page::Holding => 2,
            Page::Check => 4,
            Page::Write => 5,
            Page::Bring => 6,
            Page::Away => 7,
        }
    }

    /// The page a kept code names: a page open from before maps to Holding (code 3), a code past
    /// the count names none.
    #[must_use]
    pub fn kept(code: u8) -> Option<Page> {
        match code {
            0 => Some(Page::Map),
            1 => Some(Page::Safe),
            2 | 3 => Some(Page::Holding),
            4 => Some(Page::Check),
            5 => Some(Page::Write),
            6 => Some(Page::Bring),
            7 => Some(Page::Away),
            _ => None,
        }
    }

    /// The tab's pages before the spend's steps. From a wallet's card the wallet is open
    /// already: Check, then Write the payment, which brings the PSBT too. Starting from the stick
    /// heads What do you have? and is no page of its own.
    #[must_use]
    pub fn listed(from_card: bool) -> Vec<Page> {
        if from_card {
            vec![Page::Check, Page::Write]
        } else {
            vec![
                Page::Map,
                Page::Holding,
                Page::Check,
                Page::Write,
                Page::Bring,
            ]
        }
    }

    /// The page that brings the transaction here.
    #[must_use]
    pub fn bring(from_card: bool) -> Page {
        if from_card { Page::Write } else { Page::Bring }
    }
}

/// The card open: one of the tab's pages, or whichever of the spend's steps the spend has open.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Open {
    /// A page of the tab.
    Page(Page),
    /// The spend's open step.
    Spend,
}

/// One thing brought in on What do you have?, in the order it came. A file is named by its place
/// in Files, which a lock does not keep (`main` kept its name).
#[derive(Public, PartialEq, Eq)]
pub enum Came {
    /// A seed, by its key's fingerprint.
    Seed(Fingerprint),
    /// A file in Files.
    File(FileId),
}

/// The screen the tab was opened from, for Back: Home or Wallets, else none.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum From {
    /// The tab was opened from the Home page.
    Home,
    /// The tab was opened from the Wallets page.
    Wallets,
}

/// The question What do you have? asks next, from what came in.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Question {
    /// Nothing to ask.
    None,
    /// One seed: anything else in the envelope?
    Anything,
    /// Seeds and no description: scan it, or say it cannot be found.
    Description,
    /// Seeds and no description to be had: the wallet's shape by hand.
    Shape,
}

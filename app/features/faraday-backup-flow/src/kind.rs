//! What the flow makes and where it is: the kinds of key and the seven steps.

use faraday_kernel::Public;
use faraday_vault::records::kind as rkind;

/// The fewest places a key that cannot be made again from seed words is planned at.
pub const MIN_PLACES: usize = 2;

/// What the flow makes: a GPG key, a set of Secure Boot keys, or a Bitcoin wallet's keys with the
/// backup plan of its checklist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A GPG key.
    Gpg,
    /// A set of Secure Boot keys.
    SecureBoot,
    /// A Bitcoin wallet's keys.
    Wallet,
}

impl Kind {
    /// Its code in the kept state.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Kind::Gpg => "gpg",
            Kind::SecureBoot => "sb",
            Kind::Wallet => "w",
        }
    }

    /// The kind a kept code names; an unknown code is none.
    pub(crate) fn from_code(s: &str) -> Option<Kind> {
        Some(match s {
            "gpg" => Kind::Gpg,
            "sb" => Kind::SecureBoot,
            "w" => Kind::Wallet,
            _ => return None,
        })
    }

    /// The vault category its keys are listed in.
    pub fn category(self) -> usize {
        match self {
            Kind::Gpg => 4,
            Kind::SecureBoot => 5,
            // A wallet's keys are listed under Keys.
            Kind::Wallet => 0,
        }
    }

    /// The kind whose keys a vault category lists, when the flow makes them.
    pub fn of_category(c: usize) -> Option<Kind> {
        match c {
            4 => Some(Kind::Gpg),
            5 => Some(Kind::SecureBoot),
            _ => None,
        }
    }

    /// The record type its keys are kept as.
    pub fn record_kind(self) -> u8 {
        match self {
            Kind::Gpg => rkind::GPG,
            Kind::SecureBoot => rkind::SECURE_BOOT,
            Kind::Wallet => rkind::KEY,
        }
    }

    /// The fewest places with a stick: two for a key that cannot be made again from seed words, one
    /// for a wallet.
    pub fn min_places(self) -> usize {
        match self {
            Kind::Wallet => 1,
            _ => MIN_PLACES,
        }
    }

    /// A wallet's keys.
    pub fn is_wallet(self) -> bool {
        self == Kind::Wallet
    }
}

/// Where the flow is. The numbers are the cards'; a card a plan skips is not drawn.
#[derive(Public, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// 1: where it will be kept.
    Where,
    /// 2: bring in the sticks.
    Sticks,
    /// 3: unlock and make the vaults.
    Vaults,
    /// 4: make the key.
    Make,
    /// 5: lock once.
    Lock,
    /// 6: write each stick by place.
    Write,
    /// 7: done.
    Done,
}

impl Step {
    pub(crate) const ALL: [Step; 7] = [
        Step::Where,
        Step::Sticks,
        Step::Vaults,
        Step::Make,
        Step::Lock,
        Step::Write,
        Step::Done,
    ];

    /// Its place in [`Step::ALL`].
    pub fn n(self) -> u8 {
        self as u8
    }

    /// The step at place `n`; none past the last.
    pub(crate) fn of(n: u8) -> Option<Step> {
        Step::ALL.get(usize::from(n)).copied()
    }
}

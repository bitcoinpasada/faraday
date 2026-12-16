//! The ways a key reaches a screen: one component for every screen that takes a key
//! (`docs/KEY-FORMS.md` §4; `main`'s `ways_in`). The table gives it the forms; an [`Opener`] says
//! which forms its screen takes and which ways show first; everything the opener takes that is not
//! shown first is under Other forms, worked out here so no screen lists it by hand.

use faraday_forms::Form;
use faraday_kernel::Public;

/// A way a key reaches a screen. A Form way is any form of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Scan a code: it switches form itself (`docs/KEY-FORMS.md` §3.3).
    Scan,
    /// A SeedQR: a writing of BIP-39 words, with a tool of its own.
    SeedQr,
    /// One form of the table.
    Form(Form),
    /// A loaded key, by its place among the loaded keys.
    Holder(usize),
    /// An LND aezeed, read by Lightning's tool.
    Aezeed,
    /// Add a key: its screen takes every form.
    AddAKey,
}

/// What a screen takes and what it shows first.
#[derive(Debug, Clone, Copy)]
pub struct Opener {
    /// The forms the screen takes.
    pub forms: &'static [Form],
    /// The ways shown first, in order.
    pub up_front: &'static [Way],
    /// Ways under Other forms that are not forms of the table.
    pub other_ways: &'static [Way],
}

/// Add a key: every form; Scan, the words and codex32 first. The words' lengths are the word
/// grid's counts, not ways of their own (`docs/DESIGN.md`'s Add a key).
pub const ADD_A_KEY: Opener = Opener {
    forms: &Form::ALL,
    up_front: &[Way::Scan, Way::Form(Form::Words), Way::Form(Form::Codex32)],
    other_ways: &[],
};

/// My seed makes my wallet: every form; Type, Scan and codex32 first.
pub const SEED_MAKES_WALLET: Opener = Opener {
    forms: &Form::ALL,
    up_front: &[Way::Form(Form::Words), Way::Scan, Way::Form(Form::Codex32)],
    other_ways: &[],
};

/// Check a signer's Load the seed: every form; Type, Scan and codex32 first.
pub const CHECK_A_SIGNER: Opener = Opener {
    forms: &Form::ALL,
    up_front: &[Way::Form(Form::Words), Way::Scan, Way::Form(Form::Codex32)],
    other_ways: &[],
};

/// Spend's sign card: every form; Type, Scan and codex32 first.
pub const SPEND_SIGN: Opener = Opener {
    forms: &Form::ALL,
    up_front: &[Way::Form(Form::Words), Way::Scan, Way::Form(Form::Codex32)],
    other_ways: &[],
};

/// Spend's Signers card, short of a key of its wallet: Scan and the words, and no Other forms (the
/// words open Add a key, which has every form).
pub const SPEND_SIGNERS: Opener = Opener {
    forms: &[Form::Words],
    up_front: &[Way::Scan, Way::Form(Form::Words)],
    other_ways: &[],
};

/// Restore's open slot: every form; Type, Scan and codex32 first.
pub const RESTORE_SLOT: Opener = Opener {
    forms: &Form::ALL,
    up_front: &[Way::Form(Form::Words), Way::Scan, Way::Form(Form::Codex32)],
    other_ways: &[],
};

/// Check's backup menu: SLIP-39, Seed XOR, codex32 and Krux; a SeedQR and codex32 first. It has no
/// word form.
pub const CHECK_BACKUP: Opener = Opener {
    forms: &[Form::Slip39, Form::Xor, Form::Codex32, Form::Krux],
    up_front: &[Way::SeedQr, Way::Form(Form::Codex32)],
    other_ways: &[],
};

/// Check a multisig setup's Setup card: no key form; its Scan, which reads a wallet's setup. The
/// files Files reads as a wallet and the wallets loaded here are the step's pick, which the fill
/// lists (`docs/spec/04-presentation.md` §12.6.10).
pub const MULTISIG_SETUP: Opener = Opener {
    forms: &[],
    up_front: &[Way::Scan],
    other_ways: &[],
};

/// Convert's source: every form as a loaded key, through Add a key shown first; under Other forms
/// the forms Convert takes beyond Add a key (a SLIP-39 set, typed one share at a time, which is no
/// key) and an aezeed.
pub const CONVERT_FROM: Opener = Opener {
    forms: &[Form::Slip39],
    up_front: &[Way::AddAKey],
    other_ways: &[Way::Aezeed],
};

/// Which opener drew an Other forms control: its press and its sheet carry it, so every opener's
/// rows come from its own constant.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Opening {
    /// Add a key.
    AddAKey,
    /// My seed makes my wallet: the Seed card.
    SeedMakesWallet,
    /// Check a multisig setup's Check a seed against it: the Seed card, with no loaded key
    /// offered.
    SeedAgainst,
    /// Check a multisig setup: the Setup card.
    MultisigSetup,
    /// Check a signer: Load the seed.
    CheckSigner,
    /// Spend's sign card.
    SpendSign,
    /// Spend's signers card.
    SpendSigners,
    /// Restore's open slot.
    RestoreSlot,
    /// Check's backup menu.
    CheckBackup,
    /// Convert's From card.
    ConvertFrom,
}

impl Opening {
    /// The opener this is.
    #[must_use]
    pub fn opener(self) -> &'static Opener {
        match self {
            Opening::AddAKey => &ADD_A_KEY,
            Opening::SeedMakesWallet | Opening::SeedAgainst => &SEED_MAKES_WALLET,
            Opening::MultisigSetup => &MULTISIG_SETUP,
            Opening::CheckSigner => &CHECK_A_SIGNER,
            Opening::SpendSign => &SPEND_SIGN,
            Opening::SpendSigners => &SPEND_SIGNERS,
            Opening::RestoreSlot => &RESTORE_SLOT,
            Opening::CheckBackup => &CHECK_BACKUP,
            Opening::ConvertFrom => &CONVERT_FROM,
        }
    }

    /// Whether Other forms is a sheet on every panel: the opener is a dialog, with no page to open
    /// its rows in.
    #[must_use]
    pub fn sheet_only(self) -> bool {
        self == Opening::CheckSigner
    }

    /// Whether the loaded keys are ways of this opener, under Other forms: the screen does not
    /// know which key it wants.
    #[must_use]
    pub fn holders(self) -> bool {
        self == Opening::SeedMakesWallet
    }

    /// The ways shown first, in order.
    #[must_use]
    pub fn up_front(self) -> &'static [Way] {
        self.opener().up_front
    }

    /// The ways under Other forms, in order: the forms the opener takes and does not show first,
    /// then its other ways that are not forms (Convert's aezeed), then, where the opener has
    /// holders, the `holders` loaded keys.
    #[must_use]
    pub fn others(self, holders: usize) -> Vec<Way> {
        let opener = self.opener();
        let mut rows: Vec<Way> = opener.other_forms().into_iter().map(Way::Form).collect();
        rows.extend_from_slice(opener.other_ways);
        if self.holders() {
            rows.extend((0..holders).map(Way::Holder));
        }
        rows
    }
}

impl Opener {
    /// The forms shown first.
    pub fn up_front_forms(&self) -> impl Iterator<Item = Form> + '_ {
        self.up_front.iter().filter_map(|w| match w {
            Way::Form(f) => Some(*f),
            Way::Scan | Way::Holder(_) | Way::SeedQr | Way::Aezeed | Way::AddAKey => None,
        })
    }

    /// The forms the opener takes that are not shown first.
    #[must_use]
    pub fn other_forms(&self) -> Vec<Form> {
        self.forms
            .iter()
            .copied()
            .filter(|f| !self.up_front.contains(&Way::Form(*f)))
            .collect()
    }
}

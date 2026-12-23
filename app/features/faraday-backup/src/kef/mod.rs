//! A seed's Krux code item (`docs/KEF.md` §15.1 on `main`): the code made of the seed's words
//! inside the key store under a passphrase typed twice, the picture and `.kef` file put in the
//! Outbox, Check my code, and on Paper the squares to copy by hand, Scan my copy and Not on Paper.
//! The code's picture, the pair the Outbox is given and the Code card's lines are the presentation
//! kernel's (`faraday_present::kef_code`), the same the Krux tool uses.

mod act;
mod card;

pub(crate) use act::KefOnward;

use faraday_kernel::{AtLock, Public, Waiting};
use faraday_pass_field::{Kind, State as Pass, Where};
use faraday_present::kef_code::{Check, Made};
use faraday_present::kef_options::OptionsForm;

/// What the item's last press, draw or seal said.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// No random bytes came for the code.
    NoRandom,
    /// A stick or card is in the way.
    Stick,
    /// The key is not loaded, or its words make no code.
    NoKey,
    /// The session would not seal now.
    Held,
    /// The seal refused the code's options.
    Refused,
    /// What was scanned is not this code.
    NotThisCode,
}

/// The Krux code items' state: the codes made in this backup, by seed, and the open item's
/// passphrases and jobs. Each passphrase is held by the passphrase part and wiped at a lock, a
/// stick, Back and the item closed; a code made is public (`docs/QR.md` §7.1) and kept until the
/// lock, so the item, closed before it is checked, keeps its code.
#[derive(AtLock)]
pub(crate) struct Kef {
    /// The seed whose item is open.
    #[lock(public)]
    seed: Option<usize>,
    /// The passphrase the code is made under, typed twice.
    #[lock(typed)]
    pass: Pass,
    /// The passphrase typed once more to check the code made.
    #[lock(typed)]
    check_pass: Pass,
    /// The options the code is made with (`main`'s Options sheet).
    #[lock(typed)]
    options: OptionsForm,
    /// The options' sheet is open.
    #[lock(public)]
    options_open: bool,
    /// The draw for the IV, a random id and the count's change.
    #[lock(session)]
    draw: Waiting,
    /// The seal.
    #[lock(session)]
    seal: Waiting,
    /// The pair put in the Outbox.
    #[lock(session)]
    save: Waiting,
    /// Check my code's open.
    #[lock(session)]
    compare: Waiting,
    /// The codes made, by seed.
    #[lock(typed)]
    codes: Vec<Code>,
    /// The open item's Check my code.
    #[lock(public)]
    check: Check,
    /// The squares to copy by hand are shown in place of the picture.
    #[lock(public)]
    copying: bool,
    /// The marked block, or row.
    #[lock(public)]
    pin: usize,
    /// Row by row, not block by block.
    #[lock(public)]
    by_rows: bool,
    /// What the last press said.
    #[lock(public)]
    said: Option<Said>,
}

/// A seed's code made, and whether its drawn copy was scanned.
#[derive(AtLock)]
pub(crate) struct Code {
    /// The seed.
    #[lock(public)]
    seed: usize,
    /// The code.
    #[lock(typed)]
    made: Made,
    /// Its drawn copy on Paper was scanned and read as these very bytes.
    #[lock(public)]
    scanned: bool,
}

impl Default for Kef {
    fn default() -> Kef {
        Kef {
            seed: None,
            pass: Pass::pair(Kind::KefMake, Where::KefMake),
            check_pass: Pass::new(Kind::KefMake, Where::KefCheck),
            options: OptionsForm::default(),
            options_open: false,
            draw: Waiting::default(),
            seal: Waiting::default(),
            save: Waiting::default(),
            compare: Waiting::default(),
            codes: Vec::new(),
            check: Check::Idle,
            copying: false,
            pin: 0,
            by_rows: false,
            said: None,
        }
    }
}

impl Kef {
    /// The item of seed `seed` opens, or the open one closes (`None`): what was typed is wiped and
    /// a job asked for is dropped; the codes made stay.
    pub(crate) fn open(&mut self, seed: Option<usize>) {
        if self.seed == seed {
            return;
        }
        self.put_away();
        self.seed = seed;
    }

    /// The typed passphrases are wiped, the jobs asked for are dropped and the card is as it was
    /// opened: the codes made stay.
    pub(crate) fn put_away(&mut self) {
        self.pass = Pass::pair(Kind::KefMake, Where::KefMake);
        self.check_pass = Pass::new(Kind::KefMake, Where::KefCheck);
        self.options = OptionsForm::default();
        self.options_open = false;
        self.draw.forget();
        self.seal.forget();
        self.save.forget();
        self.compare.forget();
        self.check = Check::Idle;
        self.copying = false;
        self.pin = 0;
        self.by_rows = false;
        self.said = None;
    }

    /// The code made of seed `i`.
    pub(crate) fn code(&self, i: usize) -> Option<&Made> {
        self.codes.iter().find(|c| c.seed == i).map(|c| &c.made)
    }

    /// Whether seed `i`'s drawn copy was scanned.
    pub(crate) fn scanned(&self, i: usize) -> bool {
        self.codes.iter().any(|c| c.seed == i && c.scanned)
    }

    /// The open item's seed.
    pub(crate) fn seed(&self) -> Option<usize> {
        self.seed
    }

    /// The open item's Check my code.
    pub(crate) fn check(&self) -> Check {
        self.check
    }

    /// A seal or a check is under way.
    pub(crate) fn working(&self) -> bool {
        self.draw.live() || self.seal.live() || self.compare.live()
    }

    /// A seal is under way.
    pub(crate) fn sealing(&self) -> bool {
        self.draw.live() || self.seal.live()
    }

    /// Whether either passphrase field holds anything typed.
    pub(crate) fn typed(&self) -> bool {
        self.pass.holds_any() || self.check_pass.holds_any()
    }
}

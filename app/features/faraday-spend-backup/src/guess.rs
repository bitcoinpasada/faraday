//! A wallet worked out from seeds alone, and the kinds tried on Check the money (`main`'s
//! `Guess`, `guess_way`, `guess_total`, `spend_backup_no_money`, `spend_backup_guess_step`).

use faraday_bip::keys::Fingerprint;
use faraday_kernel::Public;

/// The kinds a guessed wallet is made as.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A native SegWit wallet.
    NativeSegwit,
    /// A Taproot wallet.
    Taproot,
    /// A nested SegWit wallet.
    NestedSegwit,
    /// A legacy wallet.
    Legacy,
    /// A native SegWit multisig wallet.
    Multi,
    /// A Taproot multisig wallet.
    TapMulti,
    /// A nested SegWit multisig wallet.
    MultiNested,
    /// A legacy multisig wallet.
    MultiLegacy,
}

/// The multisig kinds a guessed wallet of several keys walks through, the most common first.
pub const MULTI_ORDER: [Kind; 4] = [
    Kind::Multi,
    Kind::TapMulti,
    Kind::MultiNested,
    Kind::MultiLegacy,
];

/// The single-key wallets typed words may open, the most common first.
pub const SINGLE: [Kind; 4] = [
    Kind::NativeSegwit,
    Kind::Taproot,
    Kind::NestedSegwit,
    Kind::Legacy,
];

/// The single-key ways: native SegWit without and with a passphrase, then the other kinds.
const SINGLE_WAYS: usize = 5;

/// One way a guess tries: a kind, and whether the seed's key is the one made with a passphrase.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct GuessWay {
    /// The kind of wallet to make.
    pub kind: Kind,
    /// Whether the seed's key is the one made with a passphrase.
    pub passphrase: bool,
}

/// Where a guess stands after a step.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Stepped {
    /// The wallet is made again as this way.
    Way(GuessWay),
    /// Every way was tried.
    Done,
    /// The passphrase question is asked first.
    Asking,
}

/// A wallet worked out from seeds alone, and the kinds tried on Check the money.
#[derive(Public, Default)]
pub struct Guess {
    /// Several keys: the multisig kinds, else the single-key ways.
    multi: bool,
    /// A single-key guess: the key it was made from. Its other kinds are made from this key only.
    key: Option<Fingerprint>,
    /// Several keys: the place in the multisig kinds of the one the seeds were shaped as, tried
    /// first.
    first: usize,
    /// The way tried now, by its place among the wallet's ways.
    at: usize,
    /// A passphrase was typed for the seed.
    pass: bool,
    /// Is there a word or sentence kept apart from the list? is asked.
    asking: bool,
    /// The ways tried that showed no money, as listed.
    tried: Vec<GuessWay>,
    /// Every way was tried.
    none: bool,
}

impl Guess {
    /// A guess of several keys, shaped as `shaped` (the first kind tried; one that is no
    /// multisig kind counts as the first of the order).
    #[must_use]
    pub fn several(shaped: Kind) -> Guess {
        Guess {
            multi: true,
            first: MULTI_ORDER.iter().position(|k| *k == shaped).unwrap_or(0),
            ..Guess::default()
        }
    }

    /// A guess of one key.
    #[must_use]
    pub fn single(key: Option<Fingerprint>) -> Guess {
        Guess {
            key,
            ..Guess::default()
        }
    }

    /// A passphrase was typed for the seed, and it made the key `fp`: from here on the guess is of
    /// that key (a guess of several keys stays as shaped), and native SegWit with it is tried.
    pub fn with_passphrase(&mut self, fp: Fingerprint) -> Stepped {
        self.pass = true;
        if !self.multi {
            self.key = Some(fp);
        }
        self.step(1)
    }

    #[must_use]
    /// Whether the guess is of a wallet of several keys.
    pub fn multi(&self) -> bool {
        self.multi
    }

    /// The key a single-key guess was made from.
    #[must_use]
    pub fn key(&self) -> Option<Fingerprint> {
        self.key
    }

    /// The way tried now.
    #[must_use]
    pub fn at(&self) -> usize {
        self.at
    }

    /// The passphrase question is asked.
    #[must_use]
    pub fn asking(&self) -> bool {
        self.asking
    }

    /// The ways tried that showed no money, each once.
    #[must_use]
    pub fn tried(&self) -> &[GuessWay] {
        &self.tried
    }

    /// Every way was tried.
    #[must_use]
    pub fn none(&self) -> bool {
        self.none
    }

    /// The way `at` of this guess, as listed: its kind, and for one key whether it is made from
    /// the seed's key with a passphrase (way 1, and the later ways once a passphrase was typed).
    #[must_use]
    pub fn way(&self, at: usize) -> GuessWay {
        if self.multi {
            // The kind the seeds were shaped as, then the others in order.
            let at = at.min(MULTI_ORDER.len() - 1);
            let place = match at {
                0 => self.first,
                _ if at > self.first => at,
                _ => at - 1,
            };
            GuessWay {
                kind: MULTI_ORDER[place],
                passphrase: false,
            }
        } else {
            let kind = match at {
                0 | 1 => Kind::NativeSegwit,
                2 => Kind::Taproot,
                3 => Kind::NestedSegwit,
                _ => Kind::Legacy,
            };
            GuessWay {
                kind,
                passphrase: at == 1 || (at > 1 && self.pass),
            }
        }
    }

    /// How many ways the guess has.
    #[must_use]
    pub fn total(&self) -> usize {
        if self.multi {
            MULTI_ORDER.len()
        } else {
            SINGLE_WAYS
        }
    }

    /// No money shows: the way tried is listed as such (once, though it is answered again after
    /// the next one was cancelled while held), and the next one goes on; for one key, first the
    /// passphrase question after way 0.
    pub fn no_money(&mut self) -> Stepped {
        let tried = self.way(self.at);
        if !self.tried.contains(&tried) {
            self.tried.push(tried);
        }
        if !self.multi && self.at == 0 {
            self.asking = true;
            return Stepped::Asking;
        }
        self.step(self.at + 1)
    }

    /// The guess goes on to way `at`: the way to make, or none of these show money after the
    /// last.
    pub fn step(&mut self, at: usize) -> Stepped {
        self.asking = false;
        if at >= self.total() {
            self.none = true;
            return Stepped::Done;
        }
        self.at = at;
        Stepped::Way(self.way(at))
    }

    /// A multisig way held back for its confirmation sheet: the way shown stays the one before
    /// until the hold, which makes this way again.
    pub fn hold_at(&mut self, before: usize) {
        self.at = before;
    }
}

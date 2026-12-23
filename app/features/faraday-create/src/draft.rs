//! The wallet being made, as plain facts: its kind, its quorum and what each key slot holds
//! (`main`'s `CreateState` and `CreateArea::edit`). Nothing here is secret: a key is named by its
//! fingerprint, a cosigner's by its public text.

use faraday_bip::keys::Fingerprint;
use faraday_forms::Form;
use faraday_kernel::{CarryValue, Public, WalletId};
use faraday_text::Text;

use crate::keyfile::at_kind;
use crate::kind::{LEAST_KEYS, MOST_ACCOUNT, MOST_KEYS, NewKind};
use crate::steps::Step;

/// Where a slot's key comes from.
#[derive(Public, CarryValue, PartialEq, Eq, Default)]
pub enum Source {
    /// Not chosen yet.
    #[default]
    Empty,
    /// A key loaded in this session, by fingerprint.
    Here(Fingerprint),
    /// A cosigner's account key, `[fingerprint/path]xpub`, from a file, a scan or typed.
    Cosigner(Text),
    /// Left for a cosigner, whose key file comes later.
    Later,
}

/// What a creation started from a loaded wallet keeps of that wallet: its name, kind and
/// account, and, by slot, the cosigners' keys it has only as xpubs.
#[derive(Public, PartialEq, Eq)]
pub struct FromWallet {
    /// The wallet's name.
    pub name: Text,
    /// Its kind.
    pub kind: NewKind,
    /// The account its keys are at.
    pub account: u32,
    /// Whether its keys are at BIP-87's path (purpose 87), not the kind's own.
    pub bip87: bool,
    /// A cosigner's `[fingerprint/path]xpub` for each slot held only as an xpub; `None` for a key
    /// held here.
    pub xpubs: Vec<Option<Text>>,
}

impl FromWallet {
    /// What slot `slot` holds while the creation is a `kind` wallet at `account`, when the
    /// wallet's key there is a cosigner's xpub: that xpub at the wallet's own account, kind and
    /// path choice (`bip87`), which it gives and no other, and only when the xpub's own origin
    /// is at that path; left for the cosigner otherwise. A path with no account (`m/45'`) is the
    /// same at any. `None` for a slot whose key is held.
    pub(crate) fn xpub_slot(
        &self,
        slot: usize,
        kind: NewKind,
        account: u32,
        bip87: bool,
    ) -> Option<Source> {
        let text = self.xpubs.get(slot)?.as_ref()?;
        let same_account = account == self.account || !(kind.has_account() || bip87);
        Some(
            if kind == self.kind
                && same_account
                && bip87 == self.bip87
                && at_kind(kind, text, bip87)
            {
                Source::Cosigner(text.clone())
            } else {
                Source::Later
            },
        )
    }
}

/// What Make a new wallet keeps of the codex32 set a single key was made as: plain facts. Check
/// shows it, and Back up is handed it for the wallet made.
#[derive(Public, PartialEq, Eq)]
pub struct SharesSet {
    /// The key the set rebuilds.
    pub fingerprint: Fingerprint,
    /// The set's four-character identifier, lower case.
    pub identifier: Text,
    /// How many strings rebuild the key.
    pub k: u8,
    /// How many strings were made.
    pub n: u8,
    /// Characters per string, `ms1` included: 48 or 74.
    pub length: usize,
}

/// What Make codex32 shares answers a single key's slot with once Lock in loaded its key: the
/// key and its set's plain facts, no string.
#[derive(Public, PartialEq, Eq)]
pub struct SharesMade {
    /// The key loaded.
    pub key: faraday_kernel::KeyId,
    /// The set's four-character identifier, lower case.
    pub identifier: Text,
    /// How many strings rebuild the key.
    pub k: u8,
    /// How many strings were made.
    pub n: u8,
    /// Characters per string, `ms1` included: 48 or 74.
    pub length: usize,
}

/// A wallet's derivation paths as Check shows them: the one path when every key has it, else each
/// key's fingerprint and path. A key that came with no origin has none.
#[derive(Public, PartialEq, Eq)]
pub enum Paths {
    /// The wallet has no keys.
    Empty,
    /// Every key has this path (`m/…`), or none was given.
    Same(Option<Text>),
    /// The keys' paths differ: each key's fingerprint and path.
    Each(Vec<(Fingerprint, Option<Text>)>),
}

impl Paths {
    /// The paths of a wallet's keys.
    pub(crate) fn of(policy: &faraday_bip::policy::WalletPolicy) -> Paths {
        let shown: Vec<(Fingerprint, Option<Text>)> = policy
            .keys()
            .iter()
            .map(|k| {
                let fp = k
                    .fingerprint()
                    .unwrap_or_else(|| k.identifier_fingerprint());
                (fp, k.path().map(|p| faraday_text::text!("m/{p}")))
            })
            .collect();
        match shown.first() {
            None => Paths::Empty,
            Some((_, first)) if shown.iter().all(|(_, p)| p == first) => Paths::Same(first.clone()),
            Some(_) => Paths::Each(shown),
        }
    }
}

/// The wallet once made: what Check shows and what taking it back undoes.
#[derive(Public, PartialEq, Eq)]
pub struct Made {
    /// The wallet, by its handle.
    pub wallet: WalletId,
    /// The wallet was added to the session by this creation, not found there already: taking it
    /// back removes it.
    pub added: bool,
    /// Keys removed while the wallet stood made: their slots are emptied when it is taken back.
    pub removed: Vec<Fingerprint>,
    /// The wallet's derivation paths as Check shows them, worked out once when it is made.
    pub paths: Paths,
    /// The wallet's first addresses (receive 0/0 and 0/1, change 1/0), worked out once when it
    /// is made.
    pub addresses: Vec<Text>,
    /// The first key recorded as a BIP-85 child seed, by fingerprint: what the child notice
    /// names (F166). Set once, when the wallet is made.
    pub child: Option<Fingerprint>,
    /// The child notice stands over Check until its OK: once for each wallet made over a child
    /// seed (F166).
    pub notice: bool,
    /// The person said the wallet matches: it is marked checked this power-on.
    pub checked: bool,
    /// Back up was begun on it: it can no longer be taken back.
    pub handed: bool,
}

/// The wallet being made.
#[derive(Public, PartialEq)]
pub(crate) struct Draft {
    pub(crate) kind: NewKind,
    /// No kind is ticked yet, `kind` only standing in: Make a new wallet opens so, and so does
    /// Move money's. A row chosen clears it; Next does nothing until then.
    pub(crate) unchosen: bool,
    /// Signatures needed.
    pub(crate) m: usize,
    /// Keys.
    pub(crate) n: usize,
    /// A single key's Backup card: how its key is backed up, none until a row is pressed.
    pub(crate) backup: Option<Form>,
    /// Where each key comes from.
    pub(crate) slots: Vec<Source>,
    /// The account every key is used at: 0 unless the creation was started from a wallet.
    pub(crate) account: u32,
    /// The Account row's stepper is open (Change); closed, the row shows the account.
    pub(crate) account_open: bool,
    /// A multisig kind's keys are taken at BIP-87's `m/87'/coin'/account'`, not at the kind's own
    /// path. False whenever the kind changes; only a kind that has BIP-87 reads it.
    pub(crate) bip87: bool,
    /// The path row's two-way choice is open.
    pub(crate) path_open: bool,
    /// The Kind card's More kinds is expanded.
    pub(crate) more_kinds: bool,
    /// A filled slot opened again to pick its key anew; else the first empty slot is picked.
    pub(crate) pick: Option<u8>,
    /// The slot whose field for a typed or pasted xpub is open.
    pub(crate) xpub_slot: Option<u8>,
    /// The wallet the creation was started from.
    pub(crate) from: Option<FromWallet>,
    /// The wallet whose money this one is made to move to.
    pub(crate) moving: Option<WalletId>,
    /// The codex32 set a single key's slot was made as.
    pub(crate) shares: Option<SharesSet>,
    /// The Vault question, asked first (F351 point 10): none, or a vault open in Faraday that the
    /// backup plan saves into.
    pub(crate) vault: faraday_present::vault_first::VaultFirst,
    /// The wallet, once made.
    pub(crate) made: Option<Made>,
}

impl Draft {
    /// Opens on Kind with nothing ticked, native SegWit 2 of 3 and one empty slot.
    pub(crate) fn new() -> Draft {
        Draft {
            kind: NewKind::NativeSegwit,
            unchosen: true,
            m: 2,
            n: 3,
            backup: None,
            slots: vec![Source::Empty],
            account: 0,
            account_open: false,
            bip87: false,
            path_open: false,
            more_kinds: false,
            pick: None,
            xpub_slot: None,
            from: None,
            moving: None,
            shares: None,
            vault: faraday_present::vault_first::VaultFirst::new(),
            made: None,
        }
    }

    pub(crate) fn built(&self) -> bool {
        self.made.is_some()
    }

    /// Whether the keys are at BIP-87's path.
    pub(crate) fn at_bip87(&self) -> bool {
        self.bip87 && self.kind.has_bip87()
    }

    /// Whether the path has an account to choose: the kind's, or any BIP-87 path.
    pub(crate) fn has_account(&self) -> bool {
        self.kind.has_account() || self.at_bip87()
    }

    /// The card that carries the Account row: Quorum, at its foot, for a kind that has one; else
    /// Keys, at its head; none for a kind with no account.
    pub(crate) fn account_card(&self) -> Option<Step> {
        if self.at_bip87() && !self.kind.has_account() {
            return Some(Step::Quorum);
        }
        if !self.kind.has_account() {
            return None;
        }
        Some(if self.kind.multi() {
            Step::Quorum
        } else {
            Step::Keys
        })
    }

    /// How many slots hold a key or wait for one.
    pub(crate) fn filled(&self) -> usize {
        self.slots.iter().filter(|s| **s != Source::Empty).count()
    }

    /// Slots left for a cosigner's key.
    pub(crate) fn waiting(&self) -> usize {
        self.slots.iter().filter(|s| **s == Source::Later).count()
    }

    /// The slot whose key is being picked: the one opened again (a press on its row in Your
    /// choices), else the first empty one; none once the wallet is made or when every slot is
    /// filled and none was opened: the pick is gone once answered (F351 point 5).
    pub(crate) fn pick_open(&self) -> Option<usize> {
        if self.built() {
            return None;
        }
        self.pick
            .map(usize::from)
            .filter(|&k| k < self.slots.len())
            .or_else(|| self.slots.iter().position(|s| *s == Source::Empty))
    }

    /// Whether slot `slot` takes a cosigner's key: a multisig's slot, empty or left for later,
    /// while the wallet is not made.
    pub(crate) fn takes_cosigner(&self, slot: u8) -> bool {
        !self.built()
            && self.kind.multi()
            && matches!(
                self.slots.get(usize::from(slot)),
                Some(Source::Empty | Source::Later)
            )
    }

    /// Whether slot `slot` holds a key.
    pub(crate) fn holds_key(&self, slot: u8) -> bool {
        matches!(
            self.slots.get(usize::from(slot)),
            Some(Source::Here(_) | Source::Cosigner(_))
        )
    }

    /// The slot, when another slot already holds the key `fp`: a key held in one slot is not
    /// offered in another.
    pub(crate) fn slot_of(&self, fp: Fingerprint) -> Option<usize> {
        self.slots.iter().position(|s| *s == Source::Here(fp))
    }

    /// Ticks the kind: a single choice moves on by itself. The shape follows: a multisig has 2 to
    /// 15 keys and m is at most n (n of n for MuSig2), a single key has one slot, and a
    /// cosigner's key at the old kind's path no longer fits and its slot is emptied.
    pub(crate) fn choose_kind(&mut self, kind: NewKind) {
        if self.built() {
            return;
        }
        self.kind = kind;
        self.unchosen = false;
        self.bip87 = false;
        self.path_open = false;
        if kind.multi() {
            self.n = self.n.clamp(LEAST_KEYS, MOST_KEYS);
            self.m = if kind.all_sign() {
                self.n
            } else {
                self.m.min(self.n)
            };
        }
        let n = if kind.multi() { self.n } else { 1 };
        self.slots.resize(n, Source::Empty);
        self.slots.truncate(n);
        self.pick = None;
        for s in &mut self.slots {
            if matches!(s, Source::Cosigner(t) if !at_kind(kind, t, false)) {
                *s = Source::Empty;
            }
        }
        self.refresh_from();
    }

    /// The Backup card's row: how the single key is backed up.
    pub(crate) fn choose_backup(&mut self, form: Form) {
        if !self.built() && !self.kind.multi() {
            self.backup = Some(form);
        }
    }

    /// The Quorum card's m, stepped by `d`, kept from 1 to n; MuSig2 forces it to n.
    pub(crate) fn step_m(&mut self, d: i8) {
        if !self.kind.multi() || self.built() {
            return;
        }
        self.m = if self.kind.all_sign() {
            self.n
        } else {
            let next = i64::try_from(self.m).unwrap_or(1) + i64::from(d);
            usize::try_from(next.clamp(1, i64::try_from(self.n).unwrap_or(1))).unwrap_or(1)
        };
    }

    /// The Quorum card's n, stepped by `d`, kept from 2 to 15; m follows it.
    pub(crate) fn step_n(&mut self, d: i8) {
        if !self.kind.multi() || self.built() {
            return;
        }
        let next = i64::try_from(self.n).unwrap_or(2) + i64::from(d);
        self.n = usize::try_from(next.clamp(
            i64::try_from(LEAST_KEYS).unwrap_or(2),
            i64::try_from(MOST_KEYS).unwrap_or(15),
        ))
        .unwrap_or(LEAST_KEYS);
        self.m = if self.kind.all_sign() {
            self.n
        } else {
            self.m.min(self.n)
        };
        self.slots.resize(self.n, Source::Empty);
        self.pick = None;
        self.refresh_from();
    }

    /// The Account row's step by `d`, where the wallet is not made and the kind has an account.
    /// 0 is the row's Change, which opens its stepper.
    pub(crate) fn step_account(&mut self, d: i8) {
        if self.built() || !self.has_account() {
            return;
        }
        self.account_open = true;
        let next = i64::from(self.account) + i64::from(d);
        self.account = u32::try_from(next.clamp(0, i64::from(MOST_ACCOUNT))).unwrap_or(0);
        self.refresh_from();
    }

    /// Opens the multisig path row's choice, where it applies.
    pub(crate) fn open_path(&mut self) {
        if !self.built() && self.kind.has_bip87() {
            self.path_open = true;
        }
    }

    /// Chooses the multisig path (BIP-87's or the kind's own); a cosigner's key at the other path
    /// no longer fits and its slot is emptied.
    pub(crate) fn choose_path(&mut self, bip87: bool) {
        if self.built() || !self.kind.has_bip87() || self.bip87 == bip87 {
            return;
        }
        self.bip87 = bip87;
        let (kind, at) = (self.kind, self.at_bip87());
        for s in &mut self.slots {
            if matches!(s, Source::Cosigner(t) if !at_kind(kind, t, at)) {
                *s = Source::Empty;
                self.pick = None;
            }
        }
        self.refresh_from();
    }

    /// Fills the slots a wallet this was started from can fill, at the kind and account now
    /// chosen, where the wallet is not made: an empty or deferred slot, or a cosigner's still the
    /// wallet's own xpub.
    pub(crate) fn refresh_from(&mut self) {
        if self.built() {
            return;
        }
        let Some(from) = self.from.as_ref() else {
            return;
        };
        let (kind, account, bip87) = (self.kind, self.account, self.at_bip87());
        let mut changed = false;
        for (i, s) in self.slots.iter_mut().enumerate() {
            let Some(want) = from.xpub_slot(i, kind, account, bip87) else {
                continue;
            };
            let auto = match &*s {
                Source::Empty | Source::Later => true,
                Source::Cosigner(t) => from.xpubs.get(i).and_then(|x| x.as_ref()) == Some(t),
                Source::Here(_) => false,
            };
            if auto {
                *s = want;
                changed = true;
            }
        }
        if changed {
            self.pick = None;
        }
    }

    /// Puts `source` in slot `slot`; its pick is made, and the next empty slot is the one open. A
    /// slot opened again keeps its pick while a key comes into another.
    pub(crate) fn set_slot(&mut self, slot: u8, source: Source) {
        if let Some(s) = self.slots.get_mut(usize::from(slot)) {
            *s = source;
            if self.pick == Some(slot) {
                self.pick = None;
            }
        }
    }

    /// Takes the made wallet back: Keys and Check are no longer done, the card that carries the
    /// Account row opens with its stepper open, and the slots of keys removed since the make are
    /// emptied. Returns what was made.
    pub(crate) fn take_back(&mut self) -> Option<Made> {
        let made = self.made.take()?;
        for s in &mut self.slots {
            if matches!(s, Source::Here(fp) if made.removed.contains(fp)) {
                *s = Source::Empty;
            }
        }
        self.account_open = true;
        Some(made)
    }

    /// A key left the session: the slots it filled are empty again, or, once the wallet is made,
    /// noted to be emptied when it is taken back (its slots stay the wallet's record, which
    /// Check's codex32 set is read by).
    pub(crate) fn key_gone(&mut self, fp: Fingerprint) {
        match self.made.as_mut() {
            Some(made) => {
                if !made.removed.contains(&fp) {
                    made.removed.push(fp);
                }
            }
            None => {
                for s in &mut self.slots {
                    if *s == Source::Here(fp) {
                        *s = Source::Empty;
                    }
                }
            }
        }
    }
}

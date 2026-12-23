use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_codec::pieces::Pieces;
use faraday_kernel::{AtLock, Flow, Holds, WalletId};
use faraday_present::confirm::{Standing, Vouched};
use faraday_present::vault_first::VaultFirst;
use faraday_text::Text;
use faraday_ways_in::{SlotKey, SlotRefusal, Wants};

use crate::{Kind, Step};

/// The highest account a seed's keys are taken at: a hardened step's index.
pub(crate) const MOST_ACCOUNT: u32 = u32::MAX >> 1;

/// The steps, in order, with Quorum for a multisig alone: the Vault question first, as Make a
/// new wallet asks it (F351 point 11).
const SINGLE: [Step; 6] = [
    Step::Vault,
    Step::Kind,
    Step::Description,
    Step::Seeds,
    Step::Check,
    Step::Done,
];
const MULTI: [Step; 7] = [
    Step::Vault,
    Step::Kind,
    Step::Quorum,
    Step::Description,
    Step::Seeds,
    Step::Check,
    Step::Done,
];

/// Restore's own state: what is chosen and what is in hand. Nothing here is secret: the seeds
/// typed are Add a key's, and Restore holds the fingerprints of those it took (`main`'s
/// `RestoreState`, whose seeds are the session's keys).
pub struct Restore {
    /// The Vault question, asked first: the shared part's own state.
    pub(crate) vault: VaultFirst,
    pub(crate) kind: Kind,
    /// Signatures needed.
    pub(crate) m: u8,
    /// Keys.
    pub(crate) n: u8,
    pub(crate) at: Step,
    /// Steps closed as done.
    pub(crate) done: [bool; 7],
    /// The seeds taken, one for each filled slot.
    pub(crate) taken: Vec<Fingerprint>,
    /// Kind's More kinds is expanded.
    pub(crate) more_kinds: bool,
    /// The open slot's Other forms is expanded.
    pub(crate) slot_forms: bool,
    /// The last key the slot refused.
    pub(crate) problem: Option<SlotRefusal>,
    /// The account the seeds' keys are taken at.
    pub(crate) account: u32,
    /// The Account row's Change is pressed: its stepper stands in its place.
    pub(crate) account_open: bool,
    /// The wallet made from the seeds, once the session holds it.
    pub(crate) made: Option<Made>,
    /// The wallet confirmation sheet standing over Keys (F254): the wallet held back, with the
    /// keys the person ticked. Its hold alone adds the wallet.
    pub(crate) confirm: Option<Standing>,
    /// What vouches for the keys of the wallet the sheet's hold is adding.
    pub(crate) vouched: Vouched,
    /// Why the last make or mark was refused.
    pub(crate) failed: Option<crate::Refusal>,
    /// A change asked of the session and not yet answered.
    pub(crate) asking: bool,
    /// The wallet's description, once one is read whole: its slots stand in for the kind's.
    pub(crate) described: Option<Described>,
    /// Pieces of a description read so far that do not yet say all of it.
    pub(crate) pieces: Pieces,
    /// The cosigners' keys a multisig's slots took as Its xpub, with no description.
    pub(crate) xpubs: Vec<Cosigner>,
    /// The path typed on Keys' Custom path row, in place of the kind's standard path and account.
    pub(crate) custom: Option<Custom>,
    /// What Keys' typed field is open for, if it is.
    pub(crate) typing: Option<Typing>,
    /// Keys' typed field: a custom path, or a cosigner's xpub. What it holds is typed text, wiped
    /// when it closes and at a lock.
    pub(crate) field: faraday_text_field::State,
    /// Why the xpub typed was not taken: under the field.
    pub(crate) field_note: Option<crate::NotRead>,
    /// Files' Load the wallet: the file's bytes asked of the session, a late answer dropped.
    pub(crate) reading: faraday_kernel::Waiting,
    /// The Inbox file Files' Load the wallet asked for, by its name, for the account sheet.
    pub(crate) file_name: Option<Text>,
    /// The share files of Files still to read, after the one being read.
    pub(crate) sheets: Vec<faraday_kernel::FileId>,
    /// Why the first of the share files read gave nothing, said once all were read.
    pub(crate) sheet_unread: Option<crate::NotRead>,
    /// What the open vaults' share sheets say beside the pieces, worked out from them
    /// (`ask_vaults`) and never put among them.
    pub(crate) from_vaults: crate::vault_sheets::FromVaults,
    /// The wallet the vaults made whole that the person's last sheet took down, with the seeds in
    /// its slots, until the vaults are asked again.
    pub(crate) stood: Option<(Described, Vec<Fingerprint>)>,
    /// A Coldcard export of a single-sig and a silent payments account waits for the account
    /// sheet: which loads. Public: the scan key sees payments and spends none.
    pub(crate) account_ask: Option<faraday_present::account::AccountAsk>,
    /// A whole description of another network waits for the session's `Follow`.
    pub(crate) following: bool,
    /// After `Moves`: the description the next lock carries to the build in the new mode.
    pub(crate) moved: Option<crate::follow::Kept>,
}

/// What Keys' typed field takes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Typing {
    /// The Custom path row's Change: a derivation path.
    Path,
    /// Its xpub, typed: a cosigner's account key with its origin.
    Xpub,
}

/// A custom path as typed: what the row shows, and the path it reads as, or `None` where it is
/// not one Restore takes (Make the wallet says why).
pub(crate) struct Custom {
    /// The path as the row shows it: written `m/48'/0'/0'/2'` where it reads, as typed otherwise.
    pub(crate) text: Text,
    /// The path, where the text is one.
    pub(crate) path: Option<faraday_bip::bitcoin::bip32::DerivationPath>,
}

/// The most characters Keys' field takes for an xpub: one with its origin and its derivation
/// (`faraday-create`'s `XPUB_MOST`).
pub(crate) const FIELD_MOST: usize = 400;

/// The most steps a custom path has: the most a wallet policy's key origin takes, so a path
/// Restore takes is one a wallet can be made at.
const MOST_STEPS: usize = faraday_bip::keys::MAX_PATH_STEPS;

/// The most characters Keys' field takes for a path: `m` and the most steps, each as long as one
/// is written (`/2147483647'`), so the rule on steps, not the field, says no.
pub(crate) const PATH_MOST: usize = 1 + MOST_STEPS * 12;

impl Custom {
    /// A custom path as typed: `m/48'/0'/0'/2'`, `48h/0h/0h/2h` or with spaces (`main`'s
    /// `normal_path`), 1 to 16 steps (`MOST_STEPS`) each below 2^31; anything else, `m` alone included, is kept
    /// as typed with no path.
    pub(crate) fn read(typed: &str) -> Custom {
        let t: Text = typed.chars().filter(|c| !c.is_whitespace()).collect();
        let body = t.trim_start_matches(['m', 'M']).trim_start_matches('/');
        let steps: Vec<&str> = body.split('/').filter(|s| !s.is_empty()).collect();
        let mut out = Text::of("m");
        let read = (1..=MOST_STEPS).contains(&steps.len())
            && steps.iter().all(|step| {
                let (num, hard) = match step.strip_suffix(['\'', 'h', 'H']) {
                    Some(n) => (n, true),
                    None => (*step, false),
                };
                let n = num
                    .bytes()
                    .all(|b| b.is_ascii_digit())
                    .then(|| num.parse::<u32>().ok())
                    .flatten()
                    .filter(|n| *n < 1 << 31);
                if let Some(n) = n {
                    out.push_str(&faraday_text::text!("/{n}"));
                    if hard {
                        out.push('\'');
                    }
                }
                n.is_some()
            });
        let path = read.then(|| out.parse().ok()).flatten();
        match path {
            Some(path) => Custom {
                text: out,
                path: Some(path),
            },
            None => Custom {
                text: Text::of(typed.trim()),
                path: None,
            },
        }
    }

    /// The path's third step, BIP-44's and BIP-48's account, where it has one.
    pub(crate) fn account(&self) -> Option<u32> {
        use faraday_bip::bitcoin::bip32::ChildNumber;
        self.path.as_ref()?.into_iter().nth(2).map(|c| match c {
            ChildNumber::Hardened { index } | ChildNumber::Normal { index } => *index,
        })
    }
}

/// A cosigner's account key a slot took: its fingerprint and the key as a descriptor writes it,
/// `[fingerprint/path]xpub`, at the kind's own path and account.
pub(crate) struct Cosigner {
    /// The fingerprint its origin names.
    pub(crate) fingerprint: Fingerprint,
    /// The key expression.
    pub(crate) key: Text,
    /// The extended public key itself, which a repeated key is told by whatever its origin.
    pub(crate) xpub: faraday_bip::bitcoin::bip32::Xpub,
}

/// A wallet's description read on Kind or Description: its own policy, which Make the wallet
/// adds, and a slot for each of its keys. Public: fingerprints, paths and extended public keys.
pub(crate) struct Described {
    /// The description's own policy.
    pub(crate) policy: WalletPolicy,
    /// The name it carries.
    pub(crate) name: Option<Text>,
    /// The checksum the description gave with its descriptor, as given: the confirmation sheet
    /// shows it with "holds". None for one read from anything else, or from text Faraday wrote.
    pub(crate) given: Option<Text>,
    /// The open vaults' share sheets made it whole with the pieces; else the person gave it.
    pub(crate) from_vaults: bool,
    /// Each key's slot, in the description's order: the whole key Add a key checks a seed
    /// against.
    pub(crate) slots: Vec<SlotKey>,
    /// What each slot holds.
    pub(crate) marks: Vec<Mark>,
}

impl Described {
    /// A description read whole, with the name it carries, for a session on `network`: a slot
    /// for each key, its whole key at its own path as the description gives it. A lookup.
    ///
    /// # Errors
    /// A key with no fingerprint or path, a key of another network than `network`, or more keys
    /// than any wallet holds.
    pub(crate) fn of(
        policy: WalletPolicy,
        name: Option<&str>,
        network: faraday_bip::keys::Network,
    ) -> Result<Described, crate::config::Unread> {
        use crate::config::Unread;
        use faraday_codec::pieces::Refusal;
        if policy.keys().len() > usize::from(crate::kind::MAX_KEYS) {
            return Err(Unread::Piece(Refusal::TooManyKeys));
        }
        let mut slots = Vec::with_capacity(policy.keys().len());
        for k in policy.keys() {
            let Some(slot) = k.stated().map(SlotKey::of) else {
                return Err(Unread::Piece(Refusal::NoOrigin));
            };
            if faraday_intake::wallet::network_of_key(k, network) != network {
                return Err(Unread::Network);
            }
            slots.push(slot);
        }
        let marks = vec![Mark::Empty; slots.len()];
        Ok(Described {
            policy,
            name: name.map(Text::of),
            given: None,
            from_vaults: false,
            slots,
            marks,
        })
    }
}

/// What a described slot holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// Nothing yet.
    Empty,
    /// Its seed, taken.
    Seed,
    /// Not here: its seed is elsewhere, and the wallet is made without it.
    Away,
}

/// The wallet Make the wallet put in the session: what Check shows of it, worked out once.
pub(crate) struct Made {
    /// The wallet's handle.
    pub(crate) wallet: WalletId,
    /// The path its keys were taken at.
    pub(crate) path: Text,
    /// Its first receive addresses.
    pub(crate) addresses: Vec<Text>,
    /// Check was answered: `Some(true)` where the wallet matches and is marked checked,
    /// `Some(false)` where there was nothing to compare.
    pub(crate) checked: Option<bool>,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Restore>;

impl Restore {
    /// A fresh Restore, open on the Vault question with nothing answered and a single key ticked.
    pub(crate) fn new() -> Restore {
        Restore {
            vault: VaultFirst::new(),
            kind: Kind::default(),
            m: 1,
            n: 1,
            at: Step::Vault,
            done: [false; 7],
            taken: Vec::new(),
            more_kinds: false,
            slot_forms: false,
            problem: None,
            account: 0,
            account_open: false,
            made: None,
            confirm: None,
            vouched: Vouched::default(),
            failed: None,
            asking: false,
            described: None,
            pieces: Pieces::new(),
            xpubs: Vec::new(),
            custom: None,
            typing: None,
            field: faraday_text_field::State::new(
                faraday_text_field::Rules::public().capped(FIELD_MOST),
            ),
            field_note: None,
            reading: faraday_kernel::Waiting::default(),
            file_name: None,
            sheets: Vec::new(),
            sheet_unread: None,
            from_vaults: Default::default(),
            stood: None,
            account_ask: None,
            following: false,
            moved: None,
        }
    }

    /// The Vault question already answered, closed and the flow on Kind: where a flow begun from a
    /// description stands when the question was answered before (an answer given is not asked
    /// again). One not answered stays the first step.
    pub(crate) fn past_vault(&mut self) {
        if self.vault.answer().is_none() {
            return;
        }
        // The question is past: its warning goes with it.
        self.vault.unwarn();
        self.done[Step::Vault.index()] = true;
        if self.at == Step::Vault {
            self.at = Step::Kind;
        }
    }

    /// The Vault question answered: the flow goes on to Kind, or, where a description was read
    /// first and kept, to the step that description leaves (Seeds for a whole one, Description for
    /// pieces of one).
    pub(crate) fn after_vault(&mut self) {
        self.done[Step::Vault.index()] = true;
        self.at = if self.described.is_some() {
            Step::Seeds
        } else if !self.pieces.keys().is_empty() {
            Step::Description
        } else {
            Step::Kind
        };
    }

    /// The steps this kind has, in order.
    pub(crate) fn steps_list(&self) -> Vec<Step> {
        if self.kind.multi() {
            MULTI.to_vec()
        } else {
            SINGLE.to_vec()
        }
    }

    /// The step after `step` in this kind's list.
    pub(crate) fn after(&self, step: Step) -> Option<Step> {
        let list = self.steps_list();
        let at = list.iter().position(|s| *s == step)?;
        list.get(at + 1).copied()
    }

    /// Closes `step` as done and opens the next.
    pub(crate) fn next(&mut self, step: Step) {
        self.done[step.index()] = true;
        if let Some(next) = self.after(step) {
            self.at = next;
        }
    }

    /// How many slots are filled, of how many: a described slot Not here is filled.
    pub(crate) fn filled(&self) -> (usize, usize) {
        match &self.described {
            Some(d) => (
                d.marks.iter().filter(|m| **m != Mark::Empty).count(),
                d.marks.len(),
            ),
            None => (
                self.taken.len() + self.xpubs.len(),
                usize::from(self.n.max(1)),
            ),
        }
    }

    /// What the open slot takes: a key of the description, the whole key at its slot's path; else
    /// a seed already taken again, a new one only while a slot is empty.
    pub(crate) fn wants(&self) -> Wants {
        if let Some(d) = &self.described {
            return Wants::Described(d.slots.clone());
        }
        Wants::Seeds {
            taken: self.taken.clone(),
            room: self.taken.len() + self.xpubs.len() < usize::from(self.n.max(1)),
        }
    }
}

/// How the step is numbered in `done`.
impl Step {
    pub(crate) fn index(self) -> usize {
        match self {
            Step::Vault => 0,
            Step::Kind => 1,
            Step::Quorum => 2,
            Step::Description => 3,
            Step::Seeds => 4,
            Step::Check => 5,
            Step::Done => 6,
        }
    }
}

impl AtLock for Restore {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        // Restore holds no secret: the fingerprints of the seeds taken are public and the seeds
        // are Add a key's. Its field holds typed text. A lock drops what is in hand.
        Holds {
            typed: AtLock::holds(&self.field).typed,
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    /// The typed field is wiped; the whole state goes with it.
    fn at_lock(&mut self) {
        AtLock::at_lock(&mut self.field);
        *self = Restore::new();
    }
}

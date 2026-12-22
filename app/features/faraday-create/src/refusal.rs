//! Why a step or a message is refused (03 §9.3).

use faraday_kernel::Public;
use faraday_kernel::session::AddRefusal;
use faraday_key_making::LockRefusal;
use faraday_text::Text;

use crate::draft::Source;
use crate::keyfile::CosignerRefusal;
use crate::kind::NewKind;

/// Why a step or a message is refused. Worded by `present`.
#[derive(Public)]
pub enum Refusal {
    /// Next on Kind with no row ticked.
    NoKind,
    /// Next on Backup form, or Keys, with a single key's backup unanswered.
    BackupFormUnanswered,
    /// Keys' Continue while the Vault question has no answer: the vault it named has closed.
    VaultUnanswered,
    /// A press on the Vault question, refused by the Vault part.
    Vault(faraday_present::vault_first::VaultWhy),
    /// The make with slot `n` (from 0) empty.
    SlotEmpty(u8),
    /// The make with slot `n` (from 0) left for a cosigner.
    SlotLater(u8),
    /// The make with a chosen key no longer in the session: its slot.
    KeyGone(u8),
    /// The make, or a key made on the card, while a passphrase typed for the slot's key is not
    /// added.
    PassphraseTyped,
    /// The make while a key is being made on the card for slot `n` (from 0), which holds another.
    BeingMade(u8),
    /// The make while an open vault's key loads for slot `n` (from 0), which holds another.
    Loading(u8),
    /// A key held in another slot is not offered in this one: the slot it is in.
    KeyTaken {
        /// The slot that was asked for.
        slot: u8,
        /// The slot that holds the key.
        other: u8,
    },
    /// A key the session does not hold is no key a slot takes.
    NotHeld,
    /// A key's account text could not be worked out: the keys' own words.
    Derive(Text),
    /// The keys do not make a wallet policy.
    Policy(faraday_bip::policy::Error),
    /// A cosigner's key a slot does not take.
    Cosigner(CosignerRefusal),
    /// An Inbox file read for a slot gave it no key and stays in Files: its name, the slot (from
    /// 0), and why.
    FileNotInSlot(Text, u8, CosignerRefusal),
    /// A cosigner's key answered for a slot that was filled since it was asked: the slot (from 0)
    /// keeps the key it holds.
    SlotFilled(u8),
    /// A held key's account key makes no code for its picture.
    NoPicture,
    /// The session refused the wallet.
    Session(Box<AddRefusal>),
    /// The session refused another change: a key, a removal, a mark.
    Keys(faraday_keys::Refusal),
    /// Lock in on a key made on the card, and why not.
    Lock(LockRefusal),
    /// The wallet is made: its kind, quorum and keys cannot be edited until it is taken back.
    Made,
    /// A press the card never draws: a replayed message, or a slot that is not there.
    NotOffered,
}

/// What the wallet is made of and the key asked for: what a refusal is given for.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct MadeOf {
    pub(crate) kind: NewKind,
    /// The quorum: signatures needed, of the keys.
    pub(crate) quorum: (usize, usize),
    pub(crate) account: u32,
    pub(crate) bip87: bool,
    pub(crate) slots: Vec<Source>,
    /// The slot whose key is asked for.
    pub(crate) asked: Option<usize>,
}

/// Why something was refused, kept with what it was refused for: it stands while that does.
pub(crate) struct Reason<T> {
    pub(crate) why: T,
    /// Set after the message that gave it; none until then.
    given_for: Option<MadeOf>,
}

impl<T> Reason<T> {
    pub(crate) fn new(why: T) -> Reason<T> {
        Reason {
            why,
            given_for: None,
        }
    }

    /// The reason stands for what the wallet is made of after this message too.
    pub(crate) fn stands_on(&mut self) {
        self.given_for = None;
    }

    /// After every message and notice: a reason just given is kept with `now`, and one given for
    /// anything else goes.
    pub(crate) fn settle(kept: &mut Option<Reason<T>>, now: &MadeOf) {
        if let Some(reason) = kept.as_mut() {
            if reason.given_for.as_ref().is_some_and(|of| of != now) {
                *kept = None;
            } else {
                reason.given_for = Some(now.clone());
            }
        }
    }
}

/// What the flow says in passing: a note the frame shows, whatever page is on.
#[derive(Public)]
pub enum Told {
    /// A cosigner's key scanned elsewhere fills a slot (from 0): its file's name and the slot.
    IsKey(Text, u8),
    /// One scanned elsewhere gave the slot (from 0) that waits no key: its file stays in Files.
    NotInSlot(Text, u8, CosignerRefusal),
    /// One scanned elsewhere is in Files, and no slot waits for it any more.
    InFiles(Text),
    /// One scanned elsewhere was not filed.
    NotFiled(faraday_keys::Refusal),
    /// A held key's file waits to be written.
    Waits(Text, faraday_port::values::Medium),
    /// The wallet the confirmation sheet's hold added: its name and how many of its keys nothing
    /// vouches for.
    Added(Text, usize),
}

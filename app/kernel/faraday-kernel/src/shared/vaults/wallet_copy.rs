//! A wallet's **Copy the key** (`docs/BACKUP-FLOW.md` §15.8): what a vault added to the plan after
//! the lock takes from the vaults that hold the wallet's keys, asked of the vault owner in one
//! change that carries public facts alone.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletId;
use faraday_plan::{Answers, Shape};
use faraday_text::Text;

use super::{Part, PutRefusal, Stays, Unread};
use crate::message::Public;

/// The copy of a wallet's backup into every vault the plan added after the lock, in one action or
/// not at all. A vault is named by its identifier, never by a record's place: the owner finds the
/// records itself, so a place that moved cannot name another key.
pub struct WalletCopy {
    /// The wallet's descriptor checksum: tells the wallet where the flow kept no other name of it.
    pub checksum: Text,
    /// The wallet's id: tells it with its keys in the order the answers number its seeds in.
    pub id: Option<WalletId>,
    /// The wallet in any order of its keys ([`super::wallet_same`]).
    pub same: Option<Text>,
    /// The wallet's name, for a description no vault holds.
    pub name: Text,
    /// Every vault the plan uses.
    pub vaults: Vec<CopyVault>,
    /// The plan's shape; each seed is named by its fingerprint as text.
    pub shape: Shape,
    /// The plan as it is now.
    pub answers: Answers,
    /// Each seed's fingerprint without its passphrase, as text.
    pub base: Vec<Text>,
    /// What each vault held before this flow first put anything in it, by the vault's identifier:
    /// never taken out. A vault not named here is read before the copy writes.
    pub before: Vec<([u8; 32], Vec<Text>)>,
    /// The seeds whose passphrase on paper was typed back and matched before the lock: such a paper
    /// is a place that holds it.
    pub phrased: Vec<usize>,
    /// The seeds the person was asked about, each with the fields they left out of its record
    /// (`KEY_CODEX32`, `KEY_CHILD`); one asked about and kept whole has none.
    pub asked: Vec<(Fingerprint, Vec<u8>)>,
    /// The wallet files Files keeps, as text: the first that is this wallet's is its description
    /// for a plan no vault of which holds it.
    pub descriptions: Vec<Text>,
}

/// A vault of a [`WalletCopy`]'s plan.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct CopyVault {
    /// Its number in the plan.
    pub number: usize,
    /// Its identifier, as the plan knows it.
    pub id: [u8; 32],
    /// It was added after the keys were made: it takes the copy. The others hold the keys.
    pub added: bool,
}

/// What a [`WalletCopy`] wrote, for the flow to keep.
#[derive(Public, PartialEq, Eq)]
pub struct WalletCopied {
    /// What each added vault held before the flow first put anything in it.
    pub before: Vec<([u8; 32], Vec<Text>)>,
    /// The keys, by fingerprint, another wallet's record in each added vault names.
    pub others: Vec<([u8; 32], Vec<Text>)>,
    /// The digest of each share of the description, by its number, where an added vault took one:
    /// the plan may split it another way than the handover told.
    pub shares: Vec<Option<Text>>,
}

/// Why a [`WalletCopy`] wrote nothing.
#[derive(Public, PartialEq, Eq)]
pub enum CopyStop {
    /// The added vault of this number is not open.
    Locked(usize),
    /// The vault of this name keeps the wallet's plan for the other key order, with shares the copy
    /// would drop.
    OtherOrder(Text),
    /// No open vault holds the seed of this number and it is not loaded: it is typed back from its
    /// copy first.
    OnPaper(usize),
    /// No vault of the plan holds the wallet's description, and Files has none.
    NoDescription,
    /// The added vault of this name keeps the plan, no open vault has it, and it cannot be written
    /// without the wallet's description, which nothing here has.
    NoPlan(Text),
    /// This, a passphrase kept alone or a codex32 string, is in no open vault of the plan and not
    /// with its key: it is typed back from its copy first.
    NotHere(Part),
    /// This codex32 string is in an open vault and cannot be told from an older set's of its name.
    Unread(Part, Unread),
    /// The vault of this name holds another codex32 string than the key loaded under the name of this
    /// one, which the plan puts in an added vault: which of them the plan means is the person's to say.
    Another(Text, Part),
    /// The added vault of this name holds this, which this backup put there and the plan no longer
    /// does, and nothing else here holds it.
    Stays(Text, Stays),
    /// The added vault of this number holds a key the plan took out, which another wallet's record
    /// there may need.
    OtherWallet(usize),
    /// The added vault of this name holds this, which only another vault of the plan is to hold and
    /// the copy does not take out.
    Taken(Text, Part),
    /// These seeds' records would hold a codex32 set or a BIP-85 origin the person was not asked
    /// about: ask, then send the copy again.
    Asks(Vec<CopyAsk>),
    /// The vault of this name does not take what the copy would leave in it.
    Vault(Text, PutRefusal),
}

/// A seed a [`WalletCopy`] asks about first.
#[derive(Public, PartialEq, Eq)]
pub struct CopyAsk {
    /// The fingerprint its record is written as.
    pub fingerprint: Fingerprint,
    /// Its label, else its fingerprint as text.
    pub label: Text,
    /// The fields asked about (`KEY_CODEX32`, `KEY_CHILD`).
    pub fields: Vec<u8>,
}

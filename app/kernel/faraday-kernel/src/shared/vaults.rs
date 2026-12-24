//! The vault composite's reads and changes (03 §7.2, §7.3).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use faraday_bip::policy::WalletPolicy;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_text::Text;
use faraday_vault::Record;

use super::change;
use crate::cx::Edits;
use crate::lock::{AtLock, Holds};
use crate::message::Public;

mod amounts;
mod contents;
mod held;
mod needs;
mod wallet_copy;

pub use amounts::{AMOUNTS_CAP, Amounts, SignedAmounts};
pub use contents::{KnownKey, KnownWallet, Remembered, VaultHolds};
pub use held::{
    Known, KnownRecord, Name, SetName, Unread, VaultRecord, fingerprint, read_vault, share_digest,
    vault_holds, vault_others, wallet_same,
};
pub use needs::{
    Barred, Bars, Gap, Need, Part, Planned, Stays, first_barred, first_missing, goes,
    is_as_planned, stays, vault_bars, vault_needs,
};
pub use wallet_copy::{CopyAsk, CopyStop, CopyVault, WalletCopied, WalletCopy};

/// How many times a document's length an open or a copy of it takes (`docs/VAULT.md` §2).
const DOCUMENT_TIMES: u64 = 16;

/// `bytes` in MiB, rounded up.
fn mib(bytes: u64) -> u32 {
    u32::try_from(bytes.div_ceil(1024 * 1024)).unwrap_or(u32::MAX)
}

/// The longest document a copy may be made of, in bytes, where `free` MiB is free (`main`'s
/// `copy_room_of`): what the store is told ([`OpenVaults::set_copy_room`]).
pub fn copy_room_of(free: u32) -> usize {
    usize::try_from(u64::from(free) * 1024 * 1024 / DOCUMENT_TIMES).unwrap_or(usize::MAX)
}

/// The memory a copy of a document of `document` bytes takes, MiB (`main`'s `copy_need_mib`).
pub fn copy_need_mib(document: usize) -> u32 {
    mib(DOCUMENT_TIMES.saturating_mul(document as u64))
}

/// The memory a seal takes, MiB, with Argon2id's `memory_kib`, a document of `document` bytes and
/// `attachments` bytes beside it (`main`'s `need_mib` of a seal): Argon2id's is freed before the
/// seal builds, so it is the larger of the two, and the app's own.
pub fn seal_need_mib(memory_kib: u32, (document, attachments): (usize, usize)) -> u32 {
    const ATTACHMENT_TIMES: u64 = 3;
    const APP_MIB: u32 = 100;
    (memory_kib / 1024)
        .max(mib(DOCUMENT_TIMES
            .saturating_mul(document as u64)
            .saturating_add(
                ATTACHMENT_TIMES.saturating_mul(attachments as u64),
            )))
        .saturating_add(APP_MIB)
}

/// What memory is short for: a copy of a document of `len` bytes, or the whole seal where that
/// needs more, MiB (`main`'s `short_text`).
pub fn short_need_mib(store: &OpenVaults, id: VaultId, len: usize) -> u32 {
    let seal = match (store.next_cost(id), store.held(id)) {
        (Some(cost), Some(held)) => seal_need_mib(cost.memory_kib, held),
        _ => 0,
    };
    seal.max(copy_need_mib(len))
}

/// The vault area's pages, the vault composite's and its children's (06 §4.2). The kernel's, so
/// that the online app's `Nav` names them without an edge to an owner (09 §4.5).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The vault list.
    Vaults,
    /// The page that creates a vault.
    CreateVault,
    /// The page that unlocks a vault.
    Unlock,
    /// A vault's contents.
    Contents,
    /// The codes of a vault.
    Codes,
}

/// What the session shows to a screen of the vault area, read-only.
pub trait Read {
    /// Each open vault, its records and their marks.
    fn open(&self) -> &OpenVaults;
    /// The vault a save goes to.
    fn current(&self) -> Option<VaultId>;
    /// Counts every change to what the vaults hold; a memo's key.
    fn edits(&self) -> Edits;
    /// Each open vault a sealing Lock cannot seal, as read when the vault last changed or the
    /// lock last stopped: the Lock sheet names it and offers Lock without sealing (05 §7.2).
    fn lock_blocks(&self) -> &[LockBlock] {
        &[]
    }
    /// How many of the session's random answers the seals of the changed vaults take, for the
    /// Lock sheet to say whether the pool holds them (`main`'s `seal_answers_needed`).
    fn seal_answers(&self) -> usize {
        0
    }
    /// Each open vault holding changes a seal would write, by the name it shows, as read when a
    /// vault changed: a power off, which does not seal, loses them (`main`'s `kept_wiped_now`).
    fn unsealed(&self) -> &[Text] {
        &[]
    }
    /// Each open vault by the name it shows, as read when a vault changed: the vaults a Lock
    /// seals or lets go, which the Power sheet's Kept list and the idle warning count (`main`'s
    /// `vaults.open`). Empty outside the vault owner.
    fn open_names(&self) -> &[Text] {
        &[]
    }
    /// The name open vault `vault` shows, as read when a vault changed: its label, else the
    /// file it was opened from. `None` outside the vault owner.
    fn name_of(&self, _vault: VaultId) -> Option<&Text> {
        None
    }
    /// The file of Files open vault `vault` was opened from. `None` outside the vault owner.
    fn source_of(&self, _vault: VaultId) -> Option<crate::FileId> {
        None
    }
    /// Each open vault's source file, in the order of `open_names`: a vault unlocked from a file
    /// in the Outbox has no other copy, and a power off wipes the Outbox.
    fn open_sources(&self) -> &[crate::FileId] {
        &[]
    }
    /// The place in `open_names` of the open vault the vault file `file` of Files is a copy of:
    /// the file it was opened from or another seen since power-on to hold the same vault,
    /// whatever its name (`main`'s `VaultFile::open`). A lookup.
    fn open_at(&self, file: crate::FileId) -> Option<usize> {
        self.open_sources().iter().position(|f| *f == file)
    }
    /// Whether two vault files of Files are known to be copies of one vault, by their SHA-256
    /// and what was seen since power-on (`main`'s `same_vault_files`): one row stands for both.
    /// A lookup.
    fn same_vault(&self, a: crate::FileId, b: crate::FileId) -> bool {
        a == b
    }
    /// What the lock before this build did to the vaults it held, for the Locked sheet (`main`'s
    /// `vaults().unsaved` and `step_dropped`). Nothing outside the vault owner.
    fn last_seal(&self) -> LastSeal {
        LastSeal::NONE
    }
    /// Each vault the lock before this build sealed, by the Outbox file it was written under,
    /// with the SHA-256 of that file, the vault it is a copy of and what it holds: what a later
    /// stick write checks a file against (`docs/BACKUP-FLOW.md` §15.8). Empty outside the
    /// vault owner.
    fn sealed_at_lock(&self) -> Vec<SealedCopy> {
        Vec::new()
    }
    /// The same of open vault `_id` as this build sealed and closed it (the vault card's Lock),
    /// told with `Changed::Closed`; none where its seal wrote nothing. None outside the vault
    /// owner.
    fn sealed_now(&self, _id: VaultId) -> Option<SealedCopy> {
        None
    }
    /// The names of the files chosen as a key file since the last lock, kept so that deleting one from
    /// a stick takes a hold (`main`'s `key_files_used`). Empty outside the vault owner.
    fn key_files_used(&self) -> &[Text] {
        &[]
    }
    /// The label of the stick that holds the vault file `file` of Files as it is, written there or
    /// read from it (`OnStick`); `None` for a file whose bytes no stick is known to hold, or not
    /// read yet. None outside the vault owner.
    fn file_on_stick(&self, _file: crate::FileId) -> Option<&Text> {
        None
    }
    /// The SHA-256 of the vault file `file` of Files, taken once when it came in (never worked
    /// out while drawing); `None` while its read is out, and outside the vault owner.
    fn file_sha(&self, _file: crate::FileId) -> Option<[u8; 32]> {
        None
    }
    /// Whether `file` is the `.keyx` of a key made for an open vault whose seal is under way and
    /// cannot take the key back: the file stays listed until the seal settles (`main`'s
    /// `outbox_may_remove`). False outside the vault owner.
    fn key_file_pending(&self, _file: crate::FileId) -> bool {
        false
    }
    /// Which open vault still holds each session wallet and key, read when a vault or the session
    /// changed (never worked out while drawing): the Lock card and the Power sheet say what a
    /// lock keeps from it (`main`'s `wallets_wiped` and `key_vault`). Empty outside the vault
    /// owner and with no vault open.
    fn kept_in(&self) -> &[KeptIn] {
        &[]
    }
    /// Which open vault's file, as it is on a stick, holds each session wallet and key: a vault
    /// whose bytes are known to be on one, and only what those bytes hold, never what was put in
    /// since. What a change of mode does not take away; one key may be here under another vault than
    /// in `kept_in`. Read with `kept_in`. Empty outside the vault owner: nothing is then said to
    /// stay.
    fn kept_on_stick(&self) -> &[KeptIn] {
        &[]
    }
    /// Whether session key `key` carries Save now: exactly one vault is open and can be written,
    /// the key is one a vault keeps and its words are not in it already (`main`'s `key_save`), read
    /// when a vault or the session changed. False outside the vault owner.
    fn saves(&self, _key: crate::KeyId) -> bool {
        false
    }
    /// Each open vault's name and the key records it keeps, with the fingerprint each loads
    /// as (a passphrase kept alone in an open vault applied), as read when a vault or the
    /// session changed (never worked out while drawing). Public values only. Empty outside the
    /// vault owner.
    fn vault_keys(&self) -> &[VaultKeys] {
        &[]
    }
    /// The nonce history (03 §7.5): an owned copy whose maps are shared, so a job takes it.
    /// `Off` outside the vault owner and with no vault open.
    fn nonces(&self) -> Nonces {
        Nonces::default()
    }
    /// The signed amounts (03 §7.7): an owned copy whose maps are shared. Empty outside the vault
    /// owner.
    fn amounts(&self) -> Amounts {
        Amounts::default()
    }
    /// Whether a vault file whose SHA-256 is `sha` is one this session unlocked or made: its
    /// hash was seen as a copy of a vault that is open now (when it was made, unlocked and at
    /// every seal, and kept across locks). A copy from Files goes over the same vault on a stick
    /// only then (`main`'s `vault_is_this_sessions`). False outside the vault owner.
    fn made_or_unlocked(&self, _sha: &[u8; 32]) -> bool {
        false
    }
    /// The SHA-256s a write of the vault file `sha` names to the stick's disk process: the files
    /// it descends from by seals this device made, itself first, and `sha` (`main`'s
    /// `vault_copies`), sorted. Only `sha` outside the vault owner, which then knows no line.
    fn vault_copies(&self, sha: &[u8; 32]) -> Vec<[u8; 32]> {
        vec![*sha]
    }
    /// The copies of each vault this session has seen on a stick or made, one list a vault (a
    /// vault that has seen none is left out), as a stick file's rename sends them: the disk
    /// process then answers the same vault, not a name taken, when a vault is renamed onto
    /// another copy of itself (`main`'s `vault_copy_lists`). Empty outside the vault owner.
    fn copy_lists(&self) -> Vec<Vec<[u8; 32]>> {
        Vec::new()
    }
    /// The vault a file of hash `sha` is a copy of, as this session has seen it: its identifier
    /// and the name it is shown by (its file's name where it has none), for the name-taken
    /// sheet to say which other vault a file on a stick is (`main`'s `summary_of_file`). `None`
    /// outside the vault owner and for a file never seen.
    fn vault_of_copy(&self, _sha: &[u8; 32]) -> Option<([u8; 32], Text)> {
        None
    }
    /// What the vault file `file` of Files is now: open where it is the file a vault open now was
    /// unlocked from or another copy of that vault (`open_at`), with how many of that vault's wallets chosen to load at unlock the session
    /// still lacks, as read when a vault or the session changed (never worked out while
    /// drawing); locked otherwise, and outside the vault owner.
    fn file_is(&self, _file: crate::FileId) -> FileIs {
        FileIs::Locked
    }
    /// The vault open now that was unlocked from that very file. `None` outside the vault owner.
    fn opened_from(&self, _file: crate::FileId) -> Option<VaultId> {
        None
    }
    /// Whether the vault open now that was unlocked from that very file keeps a wallet the session
    /// does not hold, chosen to load at unlock or not, as read with [`Read::file_is`]. `false`
    /// outside the vault owner.
    fn lends_wallet(&self, _file: crate::FileId) -> bool {
        false
    }
    /// Where each open vault stands, in the order of `open_names`, as read when a vault changed
    /// (never worked out while drawing): what a Lock or a power-off says of it (`docs/VAULT.md`
    /// §6). Empty outside the vault owner.
    fn standings(&self) -> &[Standing] {
        &[]
    }
    /// Each vault file of Files that no open vault came from, in the order Files lists them, with
    /// where its bytes stand, as read when Files, a vault or a stick changed (never worked out
    /// while drawing): what a Lock or a power-off says of a locked vault (`main`'s
    /// `kept_wiped_now`, which listed every vault file seen). Empty outside the vault owner.
    fn files_kept(&self) -> &[FileKept] {
        &[]
    }
    /// The plan an open vault keeps for session wallet `wallet` and what it notes
    /// (`docs/BACKUP-FLOW.md` §18.4), read when a vault or the session changed (never worked out
    /// while drawing). `None` where no open vault keeps one, and outside the vault owner.
    fn kept_plan(&self, _wallet: crate::handle::WalletId) -> Option<&KeptPlan> {
        None
    }
    /// What open vault `_vault` holds now, changes not sealed among it, as read when a vault or
    /// the session changed (never worked out while drawing). `None` outside the vault owner.
    fn contents_of(&self, _vault: VaultId) -> Option<&VaultHolds> {
        None
    }
    /// The vaults seen since power-on that are not open now, with what the file of each holds.
    /// Empty outside the vault owner.
    fn remembered(&self) -> Vec<Remembered<'_>> {
        Vec::new()
    }
}

/// A vault file of Files no open vault came from (`Read::files_kept`): the name it goes by and
/// where its bytes stand. Its currency line is "On {label} · current" where a stick is known to
/// hold its bytes, else "Never written" for a file in the Outbox (a power-off loses it), else
/// "Unchanged".
#[derive(Public, PartialEq, Eq)]
pub struct FileKept {
    /// The file's handle in Files, which its card on the vault list is pressed by.
    pub file: crate::FileId,
    /// The vault's name where the app remembers the vault of those bytes (`docs/VAULT.md` §11),
    /// else the file's.
    pub name: Text,
    /// The file is in the Outbox.
    pub outbox: bool,
    /// The label of the stick its bytes are known to be on (`OnStick`).
    pub on_stick: Option<Text>,
}

/// Where a vault file stands against what was written to a stick (`main`'s `Currency`): the one
/// rule is [`currency`], worked out from hashes already taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Currency {
    /// Written to the stick with this label (or read from it) and unchanged since.
    Current(Text),
    /// The file is in the Outbox and no write has taken it.
    NeverWritten,
    /// The vault changed since it was written, or the file is not what the write wrote.
    Changed,
    /// Nothing has changed since it came in, and no stick is known to hold it.
    Unchanged,
}

/// What the last write did with a vault file's name: the stick it was written to, and whether the
/// file as Files holds it is the bytes written.
#[derive(Clone, Copy)]
pub struct Wrote<'a> {
    /// The stick's label.
    pub label: &'a Text,
    /// The file's SHA-256 is the one the write matched.
    pub same: bool,
}

/// Where a vault file stands (`main`'s `Faraday::currency`). `changed`: the vault open from it
/// holds changes; `outbox`: the file is in the Outbox; `wrote`: the last write wrote a file of its
/// name; `on_stick`: the stick its bytes are known to be on. A file the last write wrote is
/// changed when its vault has changes or its bytes are not those written; one in the Outbox that
/// no write took was never written; any other is changed when its open vault has changes.
#[must_use]
pub fn currency(
    changed: bool,
    outbox: bool,
    wrote: Option<Wrote<'_>>,
    on_stick: Option<&Text>,
) -> Currency {
    match wrote {
        Some(w) if w.same && !changed => Currency::Current(w.label.clone()),
        Some(_) => Currency::Changed,
        None if outbox => Currency::NeverWritten,
        None if changed => Currency::Changed,
        None => on_stick.map_or(Currency::Unchanged, |l| Currency::Current(l.clone())),
    }
}

/// A plan an open vault keeps for a session wallet, as read (`vaults::Read::kept_plan`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptPlan {
    /// The date every coin of the wallet was last moved (`moved <date>`, `YYYY-MM-DD`): the
    /// latest where several plans note one; `None` where none does.
    pub moved: Option<Text>,
}

/// Where an open vault stands, for what a Lock or a power-off says of it (`docs/VAULT.md` §6):
/// the vault owner reads it from the store, its changes and the sticks its bytes were written to
/// or read from (`OnStick`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    /// The vault is read-only: a Lock closes it as it is.
    pub read_only: bool,
    /// It holds changes a seal would write (an edit, or a new passphrase, memory step or key).
    pub changed: bool,
    /// How many unsaved changes it holds, as its card says (`main`'s `v.changes`): the edits not
    /// taken back, and at least one where it only has a new passphrase, memory step or key.
    pub changes: u32,
    /// The label of the stick the bytes it was opened from were written to or read from
    /// (`main`'s receipt and `vault-from`): with no changes it reads "On {label} · current".
    pub on_stick: Option<Text>,
}

/// What a vault file of Files is to the vault owner (`Read::file_is`): what its line in Files
/// offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileIs {
    /// No vault open now came from the file: Unlock opens it.
    #[default]
    Locked,
    /// A vault open now came from the file: View contents shows it, and Load wallet with keys
    /// loads what it keeps while `unloaded` is not 0.
    Open {
        /// How many of the vault's wallets chosen to load at unlock the session does not hold.
        unloaded: u16,
    },
}

/// What the lock before this build did to the open vaults, as the Locked sheet says it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LastSeal {
    /// A vault's changes were not written (they did not fit, or the vault could not be written).
    pub lost: bool,
    /// A vault's changes were not written because no randomness had arrived to seal them with.
    pub no_seed: bool,
    /// A vault was sealed at its earlier memory step: the computer had not the memory for the new
    /// one.
    pub step_dropped: bool,
}

impl LastSeal {
    /// Nothing lost and no step dropped.
    pub const NONE: LastSeal = LastSeal {
        lost: false,
        no_seed: false,
        step_dropped: false,
    };
}

/// An open vault a sealing Lock names: its changes would be lost (it is past the ceiling, or
/// cannot be written as it is), or its last seal ran out of memory (`short`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockBlock {
    /// The name the vault shows: its label, else the file it was opened from.
    pub name: Text,
    /// The bytes its changes are over the most a vault holds; `None` where the vault cannot be
    /// written as it is.
    pub over: Option<usize>,
    /// The memory in MiB the vault's last seal needed, where it ran out: the vault is not lost
    /// and Lock tries again (`main`'s `Stuck::Short`). Kept until the vault changes.
    pub short: Option<u32>,
    /// The label of the vault an item moved out of this one is waiting in (as that vault's own
    /// block names it): this vault's last sealed file still holds the item, and is let go with
    /// that vault, so that a lock that lets it go unsealed lets this one go (`main`'s
    /// `vault_lock_moved`).
    pub moved: Option<Text>,
}

impl LockBlock {
    /// Whether a sealing Lock would lose this vault's changes (`main`'s `loses`), as against a
    /// vault short of memory only.
    #[must_use]
    pub fn loses(&self) -> bool {
        self.short.is_none() && self.moved.is_none()
    }
}

/// An open vault's shown name and the key records it keeps, as the vault owner read them at the
/// vault's `version`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultKeys {
    /// The vault the keys are in.
    pub vault: VaultId,
    /// The store's version of the vault the keys were read at.
    pub version: u64,
    /// The name the vault shows: its label, else the file it was opened from.
    pub name: Text,
    /// The key records of the vault.
    pub keys: Vec<VaultKey>,
    /// Which of them are a session wallet's key, by the record's place: the public key and the
    /// chain code it gives at the wallet's own path are the wallet's, not its fingerprint alone.
    pub wallet_keys: Vec<(usize, crate::handle::WalletId)>,
}

/// A key record of an open vault and the fingerprint it loads as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultKey {
    /// The record's place in the vault.
    pub record: usize,
    /// The fingerprint the record loads as.
    pub fingerprint: faraday_bip::keys::Fingerprint,
    /// Whether the record keeps words with no passphrase, and no wallet its vault keeps names its
    /// key: a seed a wallet short of a key may use with a passphrase (F62).
    pub no_passphrase: bool,
}

/// What an open vault holds a copy of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptOf {
    /// A session wallet, by a wallet record of the same descriptor.
    Wallet(crate::handle::WalletId),
    /// A session key, by a key record of the same words or master seed.
    Key(faraday_keys::KeyId),
}

/// One thing the session holds and an open vault holds a copy of, with the vault's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptIn {
    /// What is held in the vault.
    pub of: KeptOf,
    /// The vault's label, else the file it was opened from.
    pub vault: Text,
}

/// A record into an open vault, from a feature outside the vault area (`None`: the current one).
pub struct Put {
    /// The vault to put it in, or the current one.
    pub vault: Option<VaultId>,
    /// The record to save into the vault.
    pub record: Record,
    /// The person has said yes to saving a codex32 share where the vault already holds a share of
    /// the same set at the same index (the same threshold, identifier, share index and key) under
    /// another string.
    pub also: bool,
}

/// The only change no feature gives: only the runtime gives it, at a lock (05 §7.2). Given again
/// while the first still waits, a seal never returned: the owner lets every vault still open go
/// with its changes lost, and answers the second alone.
pub struct Close {
    /// Whether the vaults are sealed as they close.
    pub seal: bool,
    /// The lock is the idle timer's: no one is there to ask, so a vault that cannot be sealed is
    /// let go (`main`'s `idle_locked_after`).
    pub idle: bool,
}

/// A change to the plan an open vault keeps for a wallet (`docs/WALLETS.md` §5): written by the
/// vault owner, which holds the store and reads each record as untrusted.
pub struct Plan(pub Box<PlanChange>);

/// What a [`Plan`] asks the vault owner to do.
pub enum PlanChange {
    /// Save the plan into the vault that keeps it, else the current one.
    Save(Box<PlanSave>),
    /// A change to the notes the plan keeps, from the wallet's chart.
    Notes(Box<PlanNotes>),
}

/// A plan to save, in owned parts (the owner builds the record).
pub struct PlanSave {
    /// The wallet as the vault keeps it (its checksummed descriptor).
    pub wallet_text: String, // public text: the descriptor, public keys only
    /// The policy of the wallet.
    pub policy: faraday_bip::policy::WalletPolicy,
    /// Fingerprints of the keys made here with their backup pending.
    pub held: Vec<faraday_bip::keys::Fingerprint>,
    /// The plan's shape.
    pub shape: faraday_plan::Shape,
    /// The medium files move on, as the map names it.
    pub medium: String, // public text: the medium's name on the map
    /// The answers the plan was made with.
    pub answers: faraday_plan::Answers,
    /// The places' names.
    pub names: Vec<String>, // public text: the places' names, as the map shows them
    /// Notes to keep as the plan's, `None` where the record's own stay.
    pub notes: Option<Vec<faraday_plan::Note>>,
    /// The board's edits to the map since the plan was last saved: each vault's notes follow
    /// them (`main`'s `notes_after`).
    pub edits: Vec<faraday_plan::Edit>,
    /// The Seed XOR sets Make new parts replaced since the plan was last saved, by seed: a note
    /// on a part of the set it replaced is on that part kept as an old one (`main`'s
    /// `NoteFix::NewParts`), after the edits.
    pub replaced: Vec<(usize, faraday_plan::xor::Xor)>,
    /// The open vaults of the wallet's flow, which hold the plan too (`main`'s
    /// `plan_save_vaults`). None outside a flow.
    pub flow: Vec<VaultId>,
    /// The open vaults of the flow the answers leave out of keeping the plan (`main`'s
    /// `plan_left_out`): none is written, and the plan one kept for the wallet goes where the
    /// save writes another vault or the answers keep it in none. None outside a flow, which
    /// deletes nothing.
    pub left_out: Vec<VaultId>,
}

/// Back up's **Save into {vault}** (`docs/BACKUP-FLOW.md` §10.2): what the plan puts in one of
/// its vaults, saved into the open vault given in one press. Each thing the vault does not hold
/// yet, told by its [`Need`], is written in the order given, the plan last; then the vault is read
/// back, and where it lacks nothing, what this backup itself wrote there and the plan no longer
/// puts there is taken out, and each codex32 string the plan keeps in another vault or has rotated
/// away, each only while its secret is held elsewhere too.
/// A plan kept for the other key order refuses before anything is written; a put refused stops the
/// save there.
pub struct BackupSave {
    /// The open vault saved into.
    pub vault: VaultId,
    /// The wallet ([`wallet_same`]).
    pub wallet: Text,
    /// Everything the plan puts in the vault, each with where it is written from.
    pub parts: Vec<(Need, SaveFrom)>,
    /// What the plan keeps out of the vault.
    pub bars: Bars,
    /// The person said yes to replacing the strings the vault holds under the names of the plan's.
    pub replace: bool,
    /// What this backup wrote into the vault before, as the last answer said it.
    pub wrote: Vec<Name>,
    /// What the person left out of a seed's record (`KEY_CODEX32`, `KEY_CHILD`), by the key's
    /// fingerprint.
    pub without: Vec<(faraday_bip::keys::Fingerprint, u8)>,
    /// The plan, where the vault keeps a copy of it: saved into this vault besides those that
    /// keep it already.
    pub plan: Option<PlanSave>,
}

/// Where a [`BackupSave`] writes one thing of the plan from.
pub enum SaveFrom {
    /// Nowhere here: the key is not loaded, or the string or share cannot be made. A vault that
    /// lacks it is told so.
    Nowhere,
    /// This session key, offered at this fingerprint, with its passphrase where `true`.
    Key(crate::handle::KeyId, faraday_bip::keys::Fingerprint, bool),
    /// The passphrase of the session key of this fingerprint, without its words.
    Passphrase(faraday_bip::keys::Fingerprint),
    /// The session key's codex32 string at this share index.
    String(faraday_bip::keys::Fingerprint, u8), // public text: a string named by its key and its letter
    /// A share of the wallet's description: public text.
    Share(Box<ShareText>),
    /// This session wallet's description.
    Wallet(crate::handle::WalletId),
    /// The save's own plan.
    Plan,
}

/// A share of a wallet's description as its vault record keeps it.
pub struct ShareText {
    /// The share, as its `.txt` file holds it.
    pub text: Text,
    /// Which share, from 1.
    pub number: u8,
    /// How many shares.
    pub of: u8,
    /// The wallet's name.
    pub name: Text,
    /// The wallet's description.
    pub wallet: Text,
}

/// What a [`BackupSave`] left: read back from the vault, whether or not it was taken whole.
#[derive(Public, PartialEq, Eq)]
pub struct BackupSaved {
    /// Everything the vault holds now ([`vault_holds`]).
    pub holds: Vec<KnownRecord>,
    /// What this backup has written into it so far, of what it holds.
    pub wrote: Vec<Name>,
    /// Why the vault does not hold all the plan puts in it; `None` where it does.
    pub stopped: Option<BackupRefused>,
}

/// Back up's **Lock and write** (`docs/BACKUP-FLOW.md` §10.2), asked of the vaults before the
/// backup is handed over: every vault of the plan is open, can be sealed and holds what the plan
/// puts in it, the plan as it is now with it, and each is then sealed by the lock whether or not it changed since it was opened.
pub struct BackupLock {
    /// Each vault of the plan.
    pub vaults: Vec<LockVault>,
    /// The plan, saved first into each of them that keeps a copy of it, and taken out of each the
    /// answers leave out of keeping one.
    pub plan: PlanSave,
}

/// One vault of a [`BackupLock`].
pub struct LockVault {
    /// Its number in the plan.
    pub number: usize,
    /// Its identifier.
    pub id: [u8; 32],
    /// What the plan puts in it.
    pub needs: Vec<Need>,
    /// What the plan keeps out of it.
    pub bars: Bars,
    /// What this backup wrote into it.
    pub wrote: Vec<Name>,
}

/// Why a [`BackupLock`] was refused: nothing was marked.
#[derive(Public, PartialEq, Eq)]
pub enum LockRefused {
    /// The plan's vault of this number is not open.
    NotOpen(usize),
    /// The plan's vault of this number does not hold this, or it is not known whether it does.
    Lacks(usize, Gap),
    /// The plan's vault of this number holds what the plan keeps out of it.
    Holds(usize),
    /// The vault of this name cannot be sealed.
    Vault(Text, PutRefusal),
}

/// A backup flow's **Make** (`docs/BACKUP-FLOW.md` §4.4) and its **Copy the key** (§15.8): the
/// key written into every vault given in one action, or into none. Each vault is checked and
/// written in turn; a refusal in any takes back what was written in those before it.
pub struct PutEvery {
    /// The open vaults the key goes into, each once.
    pub vaults: Vec<VaultId>,
    /// The key: each vault takes a copy of it.
    pub key: EveryKey,
}

/// The key a [`PutEvery`] writes.
pub enum EveryKey {
    /// A key made here (Make): each vault takes a copy of it.
    Made(faraday_keys::vault::MadeKey),
    /// A GPG key's or Secure Boot keys' record already in an open vault (Copy the key): each
    /// vault takes a copy the vault owner makes, so the secrets never reach the caller.
    From {
        /// The open vault that holds the key.
        vault: VaultId,
        /// The record's place in that vault.
        record: usize,
    },
}

/// Vaults a backup flow's plan let go of after its key was made (`docs/BACKUP-FLOW.md` §4, "Removing
/// a place"): the key is taken out of each that is open, or the vault is closed where it was the
/// plan's own and holds nothing else. Answered `()` in every case; nothing is told the person.
pub struct LetGo {
    /// The vaults let go, each by its identifier.
    pub vaults: Vec<LetGoVault>,
    /// An open vault of the plan that holds the key: the key is never taken out of the last one.
    pub kept_in: VaultId,
    /// The key's record in `kept_in`: what the key is known by is read there.
    pub record: usize,
}

/// A vault a [`LetGo`] names.
pub struct LetGoVault {
    /// The vault's identifier, as the plan knows it.
    pub id: [u8; 32],
    /// The vault was not made for this plan: it stays open, without the key.
    pub existing: bool,
}

/// A backup flow's **Unlock {vault}** (`docs/BACKUP-FLOW.md` §4.3): the vault file the flow
/// names, unlocked with the passphrase typed on its Vaults card, as the Files area's import
/// unlocks one. Answered once: with the vault opened, or with why it stays locked; an ask made
/// while another is under way ends that one (`UnlockAnswer::Ended`).
pub struct FlowUnlock {
    /// The vault file, in the inbox or the outbox.
    pub file: crate::FileId,
    /// The file's name, for the words of a refusal.
    pub name: Text,
    /// The passphrase typed.
    pub passphrase: faraday_text::secret::SecretText,
    /// The identifier the plan knows the vault by, where it knows it: a file that opens as another
    /// vault is closed again, and it alone (`UnlockAnswer::Another`).
    pub known: Option<[u8; 32]>,
    /// The identifiers of the plan's other vaults: a file that opens as one of them is closed
    /// again too.
    pub others: Vec<[u8; 32]>,
}

/// A backup flow's **Make {vault}** (`docs/BACKUP-FLOW.md` §4.3, §15.8): Make a new vault's form
/// opens under this name for a vault of the plan that is not made yet; the app shows its page.
/// Answered once: with the vault, once it is made and waits locked in the Outbox, or `None` where
/// the form was left with none made or another ask took its place.
pub struct FlowCreate {
    /// The name the form starts with.
    pub name: Text,
}

/// The vault a [`FlowCreate`] made: locked, to be unlocked once with its passphrase (F301).
#[derive(Public, PartialEq, Eq)]
pub struct FlowCreated {
    /// Its identifier, as the plan knows a vault.
    pub id: [u8; 32],
    /// Its file in the Outbox.
    pub file: Text,
}

/// How far the backup of a GPG key a backup flow made is written (`docs/BACKUP-FLOW.md` §8).
#[derive(Public, Copy, PartialEq, Eq)]
pub struct GpgBackup {
    /// The key, by its fingerprint.
    pub fingerprint: [u8; 20],
    /// The places written.
    pub written: usize,
    /// The places the plan gives it.
    pub places: usize,
    /// Every place is written: the key no longer waits.
    pub all: bool,
}

/// Why a [`PutEvery`] wrote nothing, with the name the vault that refused shows: the flow names
/// it.
#[derive(Public, PartialEq, Eq)]
pub struct PutEveryRefused {
    /// The vault's label, else the file it was opened from; empty where it is not open.
    pub vault: Text,
    /// What that vault refused.
    pub why: PutRefusal,
}

/// A vault file the lock before this build sealed (`Read::sealed_at_lock`): public facts only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedCopy {
    /// The Outbox file it was written under.
    pub name: Text,
    /// The SHA-256 of the file written.
    pub sha: [u8; 32],
    /// The vault it is a copy of (its root group's UUID in hex); `None` where that is not known.
    pub vault: Option<[u8; 32]>,
    /// What it holds ([`vault_holds`]), with what was known of each secret as it was sealed: a
    /// string compared at Lock and write stays known after it. `None` where that was not read.
    pub holds: Option<Vec<KnownRecord>>,
}

/// Why a [`BackupSave`] stopped, with the name the vault shows: the toast names it.
#[derive(Public, PartialEq, Eq)]
pub struct BackupRefused {
    /// The vault's label, else the file it was opened from.
    pub vault: Text,
    /// What refused.
    pub why: BackupRefusal,
}

/// What stopped a [`BackupSave`]: a record's put, the plan's save, or a thing it had nowhere to
/// write from.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum BackupRefusal {
    /// A seed's or the wallet's record was refused.
    Put(PutRefusal),
    /// The plan was refused.
    Plan(PlanRefusal),
    /// The vault still lacks this.
    Lacks(Gap),
    /// The vault still holds what only another vault of the plan is to hold, and nothing else has.
    Holds,
}

/// A change of the chart to a wallet's notes.
pub struct PlanNotes {
    /// The policy of the wallet.
    pub policy: faraday_bip::policy::WalletPolicy,
    /// What the chart changes.
    pub edit: NoteEdit,
    /// The plan the chart shows, saved into the current vault with the note where no open vault
    /// keeps the wallet's plan (`main`'s `chart_notes_change`).
    pub plan: Option<Box<PlanSave>>,
}

/// What the chart changes in the notes.
pub enum NoteEdit {
    /// Things of the map checked on a date.
    Check {
        /// The things checked.
        things: Vec<(faraday_plan::At, faraday_plan::What)>,
        /// The date of the check.
        date: Text,
    },
    /// A key's holder said its backup was checked, on this date.
    KeyChecked([u8; 4], Text),
    /// Things of the map lost or exposed, over the mark each had.
    Marked {
        /// The things marked.
        things: Vec<(faraday_plan::At, faraday_plan::What)>,
        /// How.
        mark: faraday_plan::Mark,
    },
    /// The holder's name of a key; empty takes it away.
    Holder([u8; 4], Text),
    /// The plan's vault's name; empty takes it away.
    VaultName(usize, Text),
    /// Every coin of the wallet moved on this date (`YYYY-MM-DD`, from a checked clock): the
    /// one `moved` note a wallet's plan keeps, replacing an earlier one (`docs/BACKUP-FLOW.md`
    /// §18.4).
    Moved(Text),
}

/// The signatures a nonce check found valid in one transaction, to be noted in the history
/// (03 §7.5). Answered `()` in every case: what is not noted is not an error.
pub struct NoteNonces {
    /// The transaction's hash.
    pub tx: [u8; 32],
    /// The signatures found.
    pub entries: Vec<NonceEntry>,
}

/// What a transaction signed here stated for its inputs, to be noted (03 §7.7). Answered `()` in
/// every case: what is not noted is not an error.
pub struct NoteAmounts {
    /// The transaction's hash.
    pub tx: [u8; 32],
    /// The amounts of the inputs.
    pub amounts: Vec<u64>,
}

/// A vault file's bytes are on a stick: the stick visit wrote them there, or read them from it
/// into the Inbox. Answered `()` in every case. The vault owner keeps the newest label for each
/// SHA-256 until power-off, across locks, and an open vault opened from those bytes reads "On
/// {label} · current" (`docs/VAULT.md` §6; `main`'s receipt and `vault-from`).
pub struct OnStick {
    /// The SHA-256 of the file's bytes.
    pub sha: [u8; 32],
    /// The stick's label.
    pub label: Text,
}

/// A silent payments wallet has handed out `labels` labels: every open vault's record of the
/// same wallet is raised to that count, never lowered (03 §7.6).
pub struct RaiseLabels {
    /// The wallet's policy.
    pub policy: WalletPolicy,
    /// The number of labels handed out.
    pub labels: u32,
}

/// A register sheet's ticks were merged into a wallet's key checks (03 §7): every open vault's
/// record of the same wallet takes the keys ticked, each matched by the key itself, never by its
/// place (`main`'s `vault_keep_sheet_ticks`). None is cleared.
pub struct KeepTicks {
    /// The wallet as the session holds it.
    pub policy: WalletPolicy,
    /// The policy the sheet asked about.
    pub from: WalletPolicy,
    /// One flag per key of `from`.
    pub ticks: Vec<bool>,
}

/// A key's tick set or cleared by hand on a wallet's card (03 §7, `main`'s `vault_toggle_tick`):
/// every open vault's record of the same wallet sets or clears that key, matched by the key itself
/// and never by its place, so a vault never keeps vouching for a key the person unticked. The
/// answer is a [`KeepTicks`]'s, and the person is told none of it, as on `main`.
pub struct SetTick {
    /// The wallet as the session holds it.
    pub policy: WalletPolicy,
    /// The key's place in `policy`.
    pub key: usize,
    /// Whether the key is now ticked.
    pub on: bool,
}

/// An edit of one GPG key's record in an open vault (03 §7, `main`'s `gpg_renew`,
/// `gpg_mark_revoked` and `gpg_keep_revocation`): the vault owner reads the record as untrusted,
/// and writes only what is named here. The feature has worked the times out from its clock.
pub struct GpgEdit {
    /// The vault the record is in.
    pub vault: VaultId,
    /// The record's place in the vault.
    pub record: usize,
    /// The fingerprint of the key the person was shown: another key in that place, where the
    /// records moved since, is refused ([`GpgRefusal::NoRecord`]) and nothing is written.
    pub fingerprint: [u8; 20],
    /// What is changed in the record.
    pub edit: GpgChange,
}

/// What a [`GpgEdit`] changes in the record.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum GpgChange {
    /// New self-signatures made at `at` (Unix seconds) with the term `expiry` seconds after the
    /// key's creation, 0 for none: the record's expiry and certificate are written together.
    Renew {
        /// The time of the signatures, in Unix seconds.
        at: u32,
        /// The term after the key's creation, in seconds; 0 for none.
        expiry: u32,
    },
    /// The key is marked revoked at this time, unless it is marked already (then nothing is
    /// written and the answer is `Ok`).
    MarkRevoked(u32),
    /// The revocation certificate the record lacks is made, signed at this time, and kept; a
    /// record that keeps one is left as it is (`Ok`).
    KeepRevocation(u32),
}

/// What the vault owner is asked to change.
pub enum Change {
    /// Puts a record into a vault.
    Put(Put),
    /// Edits a GPG key's record.
    GpgEdit(GpgEdit),
    /// Closes the open vaults.
    Close(Close),
    /// Saves a plan.
    Plan(Plan),
    /// Notes the signatures a nonce check found valid.
    NoteNonces(NoteNonces),
    /// Notes the amounts a transaction signed here stated.
    NoteAmounts(NoteAmounts),
    /// Boxed: a wallet's policy is large.
    RaiseLabels(Box<RaiseLabels>),
    /// Boxed: two policies are large.
    KeepTicks(Box<KeepTicks>),
    /// Boxed: a wallet's policy is large.
    SetTick(Box<SetTick>),
    /// Notes the stick a vault file's bytes are on.
    OnStick(OnStick),
    /// Boxed: a plan is large.
    BackupSave(Box<BackupSave>),
    /// Back up's Lock and write, asked of the plan's vaults.
    BackupLock(Box<BackupLock>),
    /// Writes a key made into every vault given, or into none.
    PutEvery(PutEvery),
    /// Boxed: a plan is large.
    WalletCopy(Box<WalletCopy>),
    /// Takes a key out of the vaults its backup's plan let go of.
    LetGo(LetGo),
    /// Unlocks a vault file a backup flow names.
    FlowUnlock(FlowUnlock),
    /// Opens Make a new vault for a vault of a backup flow's plan.
    FlowCreate(FlowCreate),
}

/// Why a `Put` went nowhere: the vault owner's own, since `faraday_keys::Refusal` words what a key
/// or a wallet is refused and has no case for either (03 §7.3).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum PutRefusal {
    /// The vault asked for is not open, or none is open and none was named.
    NoVault,
    /// The vault is full: the record would pass its ceiling.
    NoRoom,
    /// The vault cannot be written (read-only, or being sealed), or the seal would refuse the
    /// record.
    Unwritable,
    /// The vault already holds this key.
    Holds,
    /// The record is a codex32 share where the vault already holds a share of the same set at the
    /// same index (the same threshold, identifier, share index and key) under another string, and
    /// the `Put` did not say the person agreed: nothing was written; ask, then send it again with
    /// `also` set.
    AsksFirst,
    /// Memory is short for the copy the count of room takes, or for the seal where that needs
    /// more: this many MiB are needed ([`short_need_mib`]).
    Short(u32),
}

impl PutRefusal {
    /// Whether the person is asked before the put goes on: the vault holds another secret under its
    /// name.
    #[must_use]
    pub fn asks(self) -> bool {
        matches!(self, Self::AsksFirst)
    }
}

/// How a `Close` ended.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Closed {
    /// Every open vault was met: the lock goes on.
    All,
    /// A vault could not be sealed in a lock that does not let changes go: it stays open with
    /// them, the vaults after it stay open, and the lock stops (05 §7.2 step 3).
    Stopped,
}

/// Why a [`Plan`] was not written.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum PlanRefusal {
    /// No vault is open to hold it.
    NoVault,
    /// The vault that would hold it is locked or read-only.
    Unwritable,
    /// A vault keeps the wallet's plan for the other key order: nothing is written over it.
    OtherOrder,
    /// A date asked of a copy of the vault that is not the current one: it would live only there,
    /// so nothing is written (`docs/BACKUP-FLOW.md` §18.3).
    NotCurrent,
    /// The record does not fit: the one kept stays.
    NoRoom,
    /// Memory is short for the count that says whether it fits, or for the seal where that needs
    /// more. The one kept stays.
    Short {
        /// The MiB needed ([`short_need_mib`]).
        need: u32,
        /// The MiB free that the count went by.
        free: Option<u32>,
    },
}

/// Why a [`RaiseLabels`] did not raise every record it found.
#[derive(Public, PartialEq, Eq)]
pub enum LabelsRefusal {
    /// No open vault holds the wallet's record.
    NoVault,
    /// The vaults not raised; every other one holding the wallet was.
    NotAll(Vec<NotRaised>),
}

/// A vault whose record of the wallet was not raised, and why.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct NotRaised {
    /// The vault that was left as it was.
    pub vault: VaultId,
    /// Why it was not raised.
    pub why: Unraised,
}

/// Why one vault's record was not raised.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Unraised {
    /// The vault cannot be written.
    ReadOnly,
    /// The record would pass the vault's ceiling, or the count is past the most the record
    /// holds: not sent again until the vault changes.
    NoRoom,
    /// Memory is short for the copy of the document that finding out takes: this many MiB are
    /// needed. Sent again, as `main` did, at every press, storage event and worker answer while it waits.
    Short(u32),
    /// The record is one the seal cannot write. Sent again as `Short` is.
    Unwritable,
    /// The vault is being sealed: sent again at its next `Changed::Edited`.
    Sealing,
}

/// Why a [`KeepTicks`] or a [`SetTick`] wrote nothing in a vault or in any. `main` told the person
/// none of it.
#[derive(Public, PartialEq, Eq)]
pub enum TicksRefusal {
    /// No open vault holds the wallet's record.
    NoVault,
    /// The vaults whose record was not written; every other one holding the wallet was.
    NotAll(Vec<NotKept>),
}

/// A vault whose record of the wallet took no tick, and why.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct NotKept {
    /// The vault that was left as it was.
    pub vault: VaultId,
    /// Why they were not kept.
    pub why: Unkept,
}

/// Why one vault's record took no tick.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Unkept {
    /// The vault cannot be written.
    ReadOnly,
    /// The vault is being sealed.
    Sealing,
}

/// Why a [`GpgEdit`] wrote nothing.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum GpgRefusal {
    /// The vault is not open.
    NoVault,
    /// The vault cannot be written.
    ReadOnly,
    /// The vault is being sealed: nothing is written in it now.
    Sealing,
    /// The record is not there, or is not a GPG key the owner reads.
    NoRecord,
    /// A revoked key is renewed no more.
    Revoked,
    /// The record would pass the vault's ceiling.
    NoRoom,
    /// The record is one the seal cannot write.
    Unwritable,
    /// Memory is short for the copy of the document the write takes: this many MiB are needed.
    Short(u32),
}

/// The answers to the vault owner's changes.
pub enum Done {
    /// A record was put or refused.
    Put(Result<(), PutRefusal>),
    /// A GPG record was edited or refused.
    GpgEdit(Result<(), GpgRefusal>),
    /// The vaults were closed.
    Close(Closed),
    /// A plan was saved or refused.
    Plan(Result<(), PlanRefusal>),
    /// The nonces were noted.
    NoteNonces(()),
    /// The amounts were noted.
    NoteAmounts(()),
    /// The labels were raised or refused.
    RaiseLabels(Result<(), LabelsRefusal>),
    /// The ticks were kept or refused.
    KeepTicks(Result<(), TicksRefusal>),
    /// A tick set by hand was kept or refused.
    SetTick(Result<(), TicksRefusal>),
    /// The stick was noted.
    OnStick(()),
    /// Back up's Save into was written or stopped.
    BackupSave(BackupSaved),
    /// A [`BackupLock`]'s.
    BackupLock(Result<(), LockRefused>),
    /// The key made was written into every vault given, or into none.
    PutEvery(Result<(), PutEveryRefused>),
    /// A wallet's copy was written into every added vault, or into none.
    WalletCopy(Result<WalletCopied, CopyStop>),
    /// The vaults a backup's plan let go of were seen to.
    LetGo(()),
    /// The vault a backup flow named was opened, or stays locked and why.
    FlowUnlock(Result<VaultId, crate::feature::UnlockAnswer>),
    /// The vault a backup flow asked for was made, or its form was left.
    FlowCreate(Option<FlowCreated>),
}

/// Whether `notice` says a vault was opened: what an app that keeps a page for a vault's Unlock
/// (`feature::VaultAsk::UnlockAndBack`) shows it again on.
#[must_use]
pub fn opened(notice: &crate::Notice<'_>) -> bool {
    matches!(
        notice,
        crate::Notice::Shared(super::Changed::Vaults(Changed::Opened(_)))
    )
}

/// What the vault owner reports changed.
pub enum Changed {
    /// A vault was opened.
    Opened(VaultId),
    /// A vault was closed.
    Closed(VaultId),
    /// A record was put in or taken out.
    Edited(VaultId),
    /// The nonce history's generation moved (03 §7.5).
    Nonces,
    /// The vault owner's read of the vault's key records landed (`Read::vault_keys`): nothing in
    /// the vault changed, so no owner that acts on `Edited` acts on it.
    Keys(VaultId),
    /// The Load sheet's load from the vault is done: what it brought is all in the session
    /// (each told as it came). Nothing in the vault changed.
    Loaded(VaultId),
    /// Vaults' Save put session wallet `WalletId`'s record into the vault (`Edited` is told with
    /// it): the feature that holds the person's key ticks of the wallet keeps them in the record
    /// (`KeepTicks`), as `main`'s `vault_save_wallet` wrote the wallet's `key_ticks`.
    WalletSaved(VaultId, crate::WalletId),
}

change!(Vaults, Put => Result<(), PutRefusal>, Err(PutRefusal::NoVault));
change!(Vaults, GpgEdit => Result<(), GpgRefusal>, Err(GpgRefusal::NoVault));
change!(Vaults, Close => Closed, Closed::All);
change!(Vaults, Plan => Result<(), PlanRefusal>, Err(PlanRefusal::NoVault));
change!(Vaults, NoteNonces => (), ());
change!(Vaults, NoteAmounts => (), ());
change!(Vaults, OnStick => (), ());
change!(Vaults, LetGo => (), ());
change!(Vaults, RaiseLabels => Result<(), LabelsRefusal>, Err(LabelsRefusal::NoVault));
change!(Vaults, KeepTicks => Result<(), TicksRefusal>, Err(TicksRefusal::NoVault));
change!(Vaults, SetTick => Result<(), TicksRefusal>, Err(TicksRefusal::NoVault));
change!(
    Vaults,
    BackupSave => BackupSaved,
    BackupSaved {
        holds: Vec::new(),
        wrote: Vec::new(),
        stopped: Some(BackupRefused {
            vault: Text::new(),
            why: BackupRefusal::Put(PutRefusal::NoVault),
        }),
    }
);
change!(
    Vaults,
    BackupLock => Result<(), LockRefused>,
    Err(LockRefused::Vault(Text::new(), PutRefusal::NoVault))
);
change!(
    Vaults,
    PutEvery => Result<(), PutEveryRefused>,
    Err(PutEveryRefused {
        vault: Text::new(),
        why: PutRefusal::NoVault,
    })
);
change!(
    Vaults,
    WalletCopy => Result<WalletCopied, CopyStop>,
    Err(CopyStop::Vault(Text::new(), PutRefusal::NoVault))
);
change!(
    Vaults,
    FlowUnlock => Result<VaultId, crate::feature::UnlockAnswer>,
    Err(crate::feature::UnlockAnswer::Ended)
);
change!(Vaults, FlowCreate => Option<FlowCreated>, None);

/// One signature that verified: the x of its key, the x of its nonce point (ECDSA's `r`,
/// BIP-340's `R.x`; a MuSig2 partial's first public nonce) and the message it verified against
/// (its sighash; for a MuSig2 partial, SHA-256 of the sighash and the aggregate nonce). Not
/// secret.
#[derive(Public, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NonceEntry {
    /// The signing key.
    pub key: [u8; 32],
    /// The nonce.
    pub r: [u8; 32],
    /// The message signed.
    pub msg: [u8; 32],
}

/// The most nonce entries one vault keeps, and the most the history holds waiting (F227).
pub const NONCE_CAP: usize = 10_000;

/// Where a nonce was used before.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Before {
    /// In an open vault's records.
    Vault(VaultId),
    /// Noted here and not yet sealed.
    Here,
}

/// What the history says under a check's headline.
#[derive(Public, Copy, PartialEq, Eq, Default)]
pub enum History {
    /// Not compared: no vault open, or the setting off.
    #[default]
    Off,
    /// Compared against `vaults` open vaults, nothing used before.
    Clean {
        /// The number of open vaults compared against.
        vaults: usize,
    },
    /// Compared, but `records` nonce records of the open vaults do not read.
    Unread {
        /// The number of open vaults compared against.
        vaults: usize,
        /// The number of nonce records that do not read.
        records: usize,
    },
}

/// Every message a key's nonce was used over, by key and nonce.
type Index = BTreeMap<([u8; 32], [u8; 32]), Vec<[u8; 32]>>;

fn add(index: &mut Index, e: &NonceEntry) {
    let msgs = index.entry((e.key, e.r)).or_default();
    if !msgs.contains(&e.msg) {
        msgs.push(e.msg);
    }
}

type Waiting = Vec<([u8; 32], Vec<NonceEntry>)>;

/// What a nonce check compares against: what each open vault held when it was read, and what was
/// noted here since (03 §7.5). Not secret. Its fields are private and the vault owner alone
/// changes it (A37); a clone shares its maps.
#[derive(Clone, Default)]
pub struct Nonces {
    /// The setting, as the owner last read it.
    on: bool,
    /// What each open vault holds.
    /// A vault's `None` is a test's (`of_entries`), which has no store to name it.
    held: Vec<(Option<VaultId>, Arc<Index>)>,
    /// Entries noted here and not yet in a vault, by transaction, the oldest first.
    pending: Arc<Waiting>,
    /// The entries of `pending`, by key and nonce.
    pending_index: Arc<Index>,
    /// How many nonce records of each open vault do not read.
    unread: Vec<(VaultId, usize)>,
    /// How many distinct entries `held` and `pending` hold, counted when they change.
    remembered: usize,
    /// Goes up when the history changes.
    generation: u64,
}

impl Nonces {
    /// Whether a vault is open and the setting is on.
    fn active(&self) -> bool {
        self.on && !self.held.is_empty()
    }

    /// How a check reads against it: `Off` with the setting off or no vault open.
    #[must_use]
    pub fn history(&self) -> History {
        let vaults = self.held.len();
        let records: usize = self.unread.iter().map(|(_, n)| n).sum();
        if !self.active() {
            History::Off
        } else if records > 0 {
            History::Unread { vaults, records }
        } else {
            History::Clean { vaults }
        }
    }

    /// Costs a map lookup per open vault. Where `e`'s key used `e`'s nonce over another message;
    /// one of `own` (the entries of the file `e` is from, whose own reuse is for the check's
    /// other rule) does not count. An open vault's record is named before one noted here.
    #[must_use]
    pub fn used_before(&self, e: &NonceEntry, own: &[NonceEntry]) -> Option<Before> {
        if !self.active() {
            return None;
        }
        let other = |i: &Index| {
            i.get(&(e.key, e.r)).is_some_and(|msgs| {
                msgs.iter().any(|m| {
                    *m != e.msg
                        && !own
                            .iter()
                            .any(|o| o.key == e.key && o.r == e.r && o.msg == *m)
                })
            })
        };
        self.held
            .iter()
            .find(|(_, h)| other(h))
            .map(|(v, _)| v.map_or(Before::Here, Before::Vault))
            .or_else(|| other(&self.pending_index).then_some(Before::Here))
    }

    /// How many signatures are remembered: what the open vaults held and what waits, each once,
    /// whatever the setting (`main`'s `remembered`: with it off, what was read and what waits).
    #[must_use]
    pub fn remembered(&self) -> usize {
        self.remembered
    }

    /// Goes up whenever the history changes: a check made at an older one is compared again.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The transactions noted here and not yet in a vault, for the seal.
    #[must_use]
    pub fn pending(&self) -> &[([u8; 32], Vec<NonceEntry>)] {
        &self.pending
    }

    /// Whether the history holds nothing at all.
    fn is_empty(&self) -> bool {
        self.held.is_empty() && self.pending.is_empty() && self.unread.is_empty()
    }

    /// Costs a walk of every held map and of the waiting one. Counts the distinct entries again.
    fn recount(&mut self) {
        let mut seen = BTreeSet::new();
        for index in self
            .held
            .iter()
            .map(|(_, h)| h)
            .chain([&self.pending_index])
        {
            for ((key, r), msgs) in index.iter() {
                for msg in msgs {
                    seen.insert((*key, *r, *msg));
                }
            }
        }
        self.remembered = seen.len();
    }

    /// Takes in what open vault `id` holds, in place of what it was read to hold before, and how
    /// many of its nonce records do not read. Nothing is read with the setting off (`main`'s
    /// `take_held`).
    pub fn read_vault(&mut self, id: VaultId, entries: &[NonceEntry], unreadable: usize) {
        if !self.on {
            return;
        }
        let mut index = Index::new();
        for e in entries {
            add(&mut index, e);
        }
        self.held.retain(|(v, _)| *v != Some(id));
        self.unread.retain(|(v, _)| *v != id);
        self.held.push((Some(id), Arc::new(index)));
        if unreadable > 0 {
            self.unread.push((id, unreadable));
        }
        self.generation += 1;
        self.recount();
    }

    /// Adds the entries of `tx` not yet noted, with the setting on and a vault open; whether any
    /// was added, which decides `Changed::Nonces`. `pending` holds at most [`NONCE_CAP`]
    /// entries: past it the oldest transaction goes first, the one just noted last, cut to the
    /// cap if it alone passes it (`main`'s `note`).
    pub fn note(&mut self, tx: [u8; 32], entries: &[NonceEntry]) -> bool {
        if !self.active() || entries.is_empty() {
            return false;
        }
        let pending = Arc::make_mut(&mut self.pending);
        let at = match pending.iter().position(|(t, _)| *t == tx) {
            Some(at) => at,
            None => {
                pending.push((tx, Vec::new()));
                pending.len() - 1
            }
        };
        let mut added = false;
        for e in entries {
            if !pending[at].1.contains(e) {
                pending[at].1.push(*e);
                add(Arc::make_mut(&mut self.pending_index), e);
                added = true;
            }
        }
        if !added {
            if pending[at].1.is_empty() {
                pending.remove(at);
            }
            return false;
        }
        self.trim(at);
        self.generation += 1;
        self.recount();
        true
    }

    /// Keeps `pending` to the cap; the transaction at `latest` is the last to go.
    fn trim(&mut self, mut latest: usize) {
        let total = |p: &Waiting| p.iter().map(|(_, e)| e.len()).sum::<usize>();
        if total(&self.pending) <= NONCE_CAP {
            return;
        }
        let pending = Arc::make_mut(&mut self.pending);
        while total(pending) > NONCE_CAP && pending.len() > 1 {
            let first = usize::from(latest == 0);
            pending.remove(first);
            if first < latest {
                latest -= 1;
            }
        }
        let over = total(pending).saturating_sub(NONCE_CAP);
        if over > 0 {
            let entries = &mut pending[0].1;
            entries.truncate(entries.len() - over);
        }
        let mut index = Index::new();
        for e in pending.iter().flat_map(|(_, es)| es) {
            add(&mut index, e);
        }
        self.pending_index = Arc::new(index);
    }

    /// `open` are the vaults open now: what the history holds of any other leaves, and with no
    /// vault open at all what waits goes too (`main`'s `sync_open`). Whether anything went.
    pub fn keep_open(&mut self, open: &[VaultId]) -> bool {
        let before = self.held.len() + self.unread.len();
        self.held
            .retain(|(v, _)| v.is_some_and(|v| open.contains(&v)));
        self.unread.retain(|(v, _)| open.contains(v));
        let mut changed = self.held.len() + self.unread.len() != before;
        if open.is_empty() && !self.pending.is_empty() {
            self.pending = Arc::default();
            self.pending_index = Arc::default();
            changed = true;
        }
        if changed {
            self.generation += 1;
            self.recount();
        }
        changed
    }

    /// The setting, as the owner reads it: off keeps what waits, unused; nothing is noted,
    /// compared or written until it is on again. Whether it changed.
    pub fn set_on(&mut self, on: bool) -> bool {
        if self.on == on {
            return false;
        }
        self.on = on;
        // What was read stays counted while it is off, as `main` kept it (`active` keeps it
        // from being compared); every open vault is read again when it is on.
        self.generation += 1;
        true
    }

    /// The setting as last set.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// One open vault holding `entries`, for a feature's tests: each one made at a generation of
    /// its own, as a vault read moves it, so a check made against another is compared again.
    #[cfg(any(test, feature = "testkit"))]
    #[must_use]
    pub fn of_entries(entries: &[NonceEntry]) -> Nonces {
        static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let mut index = Index::new();
        for e in entries {
            add(&mut index, e);
        }
        let mut n = Nonces {
            on: true,
            held: vec![(None, Arc::new(index))],
            generation: MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            ..Nonces::default()
        };
        n.recount();
        n
    }
}

impl AtLock for Nonces {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            session: !self.is_empty(),
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    /// Empty: not secret, and carried by no entry (03 §7.5).
    fn at_lock(&mut self) {
        *self = Nonces::default();
    }
}

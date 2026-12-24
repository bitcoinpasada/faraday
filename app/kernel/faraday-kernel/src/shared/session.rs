//! The session's reads and changes: the key store, wallets, what waits, Inbox and Outbox, the
//! session's randomness (03 §7.1 to §7.3).

use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::sha256_whole;
use faraday_crypto::work::Compute;
use faraday_keys::{Keys, Refusal};
use faraday_port::bytes::{Bytes, Entropy, EntropyBytes};
use faraday_port::storage::Sha256;
use faraday_psbt::MusigSession;
use faraday_strings::Strings;
use faraday_text::{Text, secret::SecretText};

use super::change;
use crate::cx::{Edits, HoldDone};
use crate::handle::{FileId, KeyId, WalletId};
use crate::message::Public;

/// The most random answers the session keeps waiting for a draw (`main`'s pool): a seal that
/// needs more waits for no more than this many (the pool refills as the seals draw).
pub const ANSWER_POOL: usize = 26;

/// What the session shows to a screen, read-only: keys, wallets, files and what waits.
pub trait Read {
    /// Reveals are `faraday-keys`' (K-1).
    fn keys(&self) -> &Keys;
    /// Fingerprint, name, held, sample, made online.
    fn key(&self, id: KeyId) -> Option<KeyView<'_>>;
    /// Whether key `id` is held for its backup and a copy of it in a vault should say so: not
    /// while a wallet's backup flow keeps the hold until its sticks are written, as the vaults
    /// that backup seals are its copy.
    fn hold_is_stored(&self, id: KeyId) -> bool {
        self.key(id).is_some_and(|k| k.held)
    }
    /// What the session knows of the backup of the key with this identity, whether the key is here
    /// or not.
    fn hold_of(&self, _key: faraday_keys::KeyId) -> HoldOf {
        HoldOf::default()
    }
    /// The handles of the keys held, in the order they came: handles only, so a part can pick a
    /// loaded key and name it in a change.
    fn key_ids(&self) -> Vec<KeyId> {
        Vec::new()
    }
    /// Public data only.
    fn wallets(&self) -> &[WalletView];
    /// The wallet with this handle, if the session holds it.
    fn wallet(&self, id: WalletId) -> Option<&WalletView>;
    /// PSBTs to sign, keys held for backup.
    fn waiting(&self) -> &[WaitingItem];
    /// The files in the Inbox, in the order they arrived.
    fn inbox(&self) -> &[FileView];
    /// The files in the Outbox, in the order they were put there.
    fn outbox(&self) -> &[FileView];
    /// Whether file `id` of the Inbox was read from a stick, which then holds it too: a file a scan
    /// or another feature made is on none. A change of mode empties Files, so what it says is safe
    /// rests on this. `false` for a file that is not known to be, and from a reader that holds none.
    fn read_from_stick(&self, _id: FileId) -> bool {
        false
    }
    /// The length of the bytes of file `id`, which the session holds and the view does not show
    /// (what Show as QR is offered by); `None` for a file that is not held. A reader that holds
    /// no files knows no length: the offer that needs it is not made.
    fn file_len(&self, _id: FileId) -> Option<usize> {
        None
    }
    /// The SHA-256 of the bytes of file `id`, worked out when it was put in the Outbox, and kept where
    /// it moved to Files since; `None` for a vault, for a file that holds a secret, whose hash is never
    /// kept, for any other file of Files, and for a reader that holds no files.
    fn file_sha(&self, _id: FileId) -> Option<[u8; 32]> {
        None
    }
    /// What the PSBT in file `id` says: how many signatures it carries and what its first input
    /// spends, read once by the session owner when the file came in and never while drawing
    /// (`main`'s `Item::psbt()`). Of several PSBTs the one with the fewest signatures is the
    /// transaction to sign first. `None` for any other file, and for a reader that holds no files.
    fn psbt_seen(&self, _id: FileId) -> Option<&faraday_psbt::verify::PsbtSeen> {
        None
    }
    /// How many keys the wallet a file describes has, in either list, as read when it came in or
    /// was put there; `None` for a file that describes none.
    fn file_keys(&self, _id: FileId) -> Option<usize> {
        None
    }
    /// What a file of the Inbox is to Check a timestamp, told from its bytes once, when it came
    /// in, and never while drawing: public facts only. Any other file, and a reader that holds no
    /// files, is nothing to it.
    fn timestamp_file(&self, _id: FileId) -> TimestampFile {
        TimestampFile::default()
    }
    /// What the Inbox's files give together, worked out by the session owner when files, wallets
    /// or keys change and never while drawing: public facts only, by file handle.
    fn found(&self) -> &Found {
        &NOTHING_FOUND
    }
    /// The vault files the Inbox and the Outbox hold, as the way to a vault reads them (`main`'s
    /// `vault_way`): worked out by the session owner when files change and never while drawing.
    /// A reader that holds no files has none.
    fn vault_files(&self) -> &VaultFiles {
        &NO_VAULT_FILES
    }
    /// `name`, or the first of `stem-2.ext`, `stem-3.ext`, ... that no file waiting in the
    /// Outbox is called in letters of either case (`main`'s `outbox_free_name`): the name a file
    /// takes to go beside one waiting rather than over it. A reader that holds no files has every
    /// name free.
    fn outbox_free_name(&self, name: &str) -> Text {
        Text::of(name)
    }
    /// The key the Published words caution waits on (`Keys::published_pending`), by its handle:
    /// a key whose words are published, on Mainnet with no demo, that was not kept. A reader that
    /// holds no keys has none.
    fn published_pending(&self) -> Option<KeyId> {
        None
    }
    /// Whether the session has been seeded with its random answers.
    fn seeded(&self) -> bool;
    /// Whether the system gives no randomness: the seed was still missing a minute after the
    /// session began, as of the last tick (F102, `main`'s `randomness_gives_none`). A reader
    /// that is never seeded by a system says it waits.
    fn gives_none(&self) -> bool {
        false
    }
    /// How many of the system's random answers wait unused (each is 32 bytes): what the seals of
    /// a lock draw from (`main`'s `seal_answers_ready`).
    fn answers(&self) -> usize {
        0
    }
    /// What the person added of their own in this session, counted as it was taken (not secret;
    /// the session owner wipes it at a lock).
    fn own_counts(&self) -> OwnCounts {
        OwnCounts::default()
    }
    /// What the key of `fp` carries where a codex32 string it was loaded from went in by a
    /// correction (`docs/CODEX32.md` §8.4), for as long as the session lasts.
    fn key_mark(&self, _fp: Fingerprint) -> Option<Mark> {
        None
    }
    /// Counts every change to what the session holds; a memo's key (04, V13).
    fn edits(&self) -> Edits;
}

/// What the session knows of a key's backup, by the key's identity.
#[derive(Public, Copy, Default, PartialEq, Eq)]
pub struct HoldOf {
    /// Made here and waiting for its backup, no backup flow keeping the hold.
    pub made_here: bool,
    /// A copy of it was written since the app started, and neither the session nor a flow holds it.
    pub copied: bool,
}

/// What a codex32 string, or the key it made, carries once it went in by a correction
/// (`docs/CODEX32.md` §8.4). It never goes: a fingerprint matched later beside it does not remove
/// it. The stronger is the greater.
#[derive(Public, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    /// The paper was right, the typing wrong: the changed boxes were typed again from the paper
    /// and matched ("Share entry corrected").
    Corrected,
    /// The paper itself was repaired, or its unreadable boxes filled from the checksum: nothing
    /// read them ("Share repairs unchecked").
    Repaired,
}

/// What the session shows of a key: public data only.
pub struct KeyView<'a> {
    /// The key's master fingerprint.
    pub fingerprint: Fingerprint,
    /// The key's name.
    pub name: &'a Text,
    /// Whether the key is held.
    pub held: bool,
    /// Whether the key is a sample key.
    pub sample: bool,
    /// Whether the key was made on an online computer.
    pub made_online: bool,
}

/// The marks of a session key's vault key record: its backup is pending while the hold is one a
/// copy says ([`Read::hold_is_stored`]), and
/// it was written on an online computer when the key was made online or the app runs online
/// (`main`'s `written_online`). Every way a session key is saved into a vault marks it so.
#[must_use]
pub fn key_record_flags(held: bool, made_online: bool, mode: crate::Mode) -> Option<u8> {
    use faraday_vault::records::{BACKUP_PENDING, MADE_ONLINE};
    let pending = held.then_some(BACKUP_PENDING);
    match (pending, made_online || mode.online) {
        (p, true) => Some(p.unwrap_or(0) | MADE_ONLINE),
        (p, false) => p,
    }
}

/// Public data only: `main`'s `Wallet` holds no secret.
pub struct WalletView {
    /// The wallet's handle.
    pub id: WalletId,
    /// The wallet's name.
    pub name: Text,
    /// The wallet's policy: its script type and keys.
    pub policy: WalletPolicy,
    /// Where the wallet came from.
    pub source: WalletSource,
    /// Whether the wallet has been checked against its backup.
    pub checked: bool,
    /// The network the wallet is on.
    pub network: Network,
    /// The person's ticks of its keys as compared with their own devices, one per key in the
    /// policy's order (`main`'s `KeyChecks::ticks`, kept on the wallet): what the Wallets feature
    /// merged from its card, a register sheet and the vaults that keep the wallet, set through
    /// [`TickKeys`]. Empty until a key is ticked. A lock loses them with the wallet.
    pub ticks: Vec<bool>,
}

impl WalletView {
    /// Whether the person ticked key `i` of the wallet as compared with its own device.
    #[must_use]
    pub fn ticked(&self, i: usize) -> bool {
        self.ticks.get(i).copied().unwrap_or(false)
    }
}

/// The seeds a wallet is made of, each once: the fingerprints of its keys, or of the one key a
/// silent payments wallet's two halves come from.
#[must_use]
pub fn seeds_of(policy: &WalletPolicy) -> Vec<Fingerprint> {
    let mut fps: Vec<Fingerprint> = Vec::new();
    let all = policy
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .chain(policy.silent().map(|r| r.fingerprint));
    for f in all {
        if !fps.contains(&f) {
            fps.push(f);
        }
    }
    fps
}

/// Whether the backup of `wallet` keeps the seed of `key`: the wallet uses the key and is no silent
/// payments wallet (its plan places no seed), and the key has words or a set of shares known, so
/// there is something to copy (`main`'s `backup_keys_of`).
#[must_use]
pub fn backs_up(wallet: &WalletView, key: &faraday_keys::KeyInfo) -> bool {
    let policy = &wallet.policy;
    policy.silent().is_none()
        && policy
            .keys()
            .iter()
            .any(|k| k.fingerprint() == Some(key.fingerprint))
        && (key.has_words()
            || key.electrum.is_some()
            || key.codex32.is_some()
            || key.xor.is_some()
            || key.slip39.is_some())
}

/// The wallet whose account key is key `fp`'s, for a key's details' Show xpub QR and Xpub file
/// (`main`'s `account_key`): the first wallet that is no silent payments wallet and has the key,
/// none where no wallet has it or where the wallets that do write different account keys of it
/// (one press cannot say which).
#[must_use]
pub fn account_key(wallets: &[WalletView], fp: [u8; 4]) -> Option<WalletId> {
    let mut found: Option<(WalletId, _)> = None;
    for w in wallets.iter().filter(|w| w.policy.silent().is_none()) {
        for key in w
            .policy
            .keys()
            .iter()
            .filter(|k| k.fingerprint().is_some_and(|f| f.0 == fp))
        {
            let text = key.key_text();
            match &found {
                None => found = Some((w.id, text)),
                Some((_, first)) if *first != text => return None,
                Some(_) => {}
            }
        }
    }
    found.map(|(id, _)| id)
}

/// What a wallet needs now that the session holds (`docs/HOME.md` section 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// A PSBT waits for it to be signed.
    Psbt,
    /// One of its keys, made here, is held until its backup is written.
    NotBackedUp,
}

/// The fingerprints of the keys held for their backup (a key made here whose backup is not
/// written).
#[must_use]
pub fn held_fingerprints(read: &dyn Read) -> Vec<Fingerprint> {
    read.waiting()
        .iter()
        .filter_map(|item| match item {
            WaitingItem::Held(id) => read.key(*id).map(|k| k.fingerprint),
            WaitingItem::Psbt(_) => None,
        })
        .collect()
}

/// What `w` needs now: a PSBT waiting for it, else one of its keys held until its backup is
/// written (`main`'s `wallet_card`); none for a wallet that needs nothing. `waiting` and `held`
/// are the session's (`Read::waiting`, `held_fingerprints`).
#[must_use]
pub fn wallet_need(w: &WalletView, waiting: &[WaitingItem], held: &[Fingerprint]) -> Option<Need> {
    let psbt = waiting
        .iter()
        .any(|item| matches!(item, WaitingItem::Psbt(id) if *id == w.id));
    if psbt {
        Some(Need::Psbt)
    } else if held.iter().any(|f| seeds_of(&w.policy).contains(f)) {
        Some(Need::NotBackedUp)
    } else {
        None
    }
}

/// A spend under way: the transaction read in Spend, the wallet it spends from where one is
/// loaded, and how many signatures it has of those it needs (`docs/HOME.md` section 3,
/// "Signatures {n} of {m}"). Public data only; the spend's owner works it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpendUnder {
    /// The loaded wallet the transaction was read as spending from.
    pub wallet: Option<WalletId>,
    /// The signatures it has.
    pub signed: usize,
    /// The signatures it needs.
    pub of: usize,
}

/// A row of the session pane whose details stand open in the page's second pane: a key's or a held
/// file's, by its handle.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Opened {
    /// A key's row.
    Key(KeyId),
    /// A held file's row.
    File(FileId),
}

/// What waits for the person that the session does not hold, which the frame works out from the
/// owners that do and hands to Home's lead and the session pane's Waiting band (`main`'s
/// `home_jobs`, `docs/SESSION-PANE.md` §1): a spend under way, an import put off, the last write,
/// each locked vault file, a vault changed since it was written, a stick waiting and the flows in
/// progress. Public data only: names, labels and handles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Jobs {
    /// A spend under way, with the name of the file or scan it was read from.
    pub spend: Option<(SpendUnder, Text)>,
    /// The boot stick's import, put off or begun: the stick's label.
    pub import: Option<Text>,
    /// The last write of this power-on: the stick it went to and the files it wrote.
    pub written: Option<Written>,
    /// Each vault file no open vault came from, by the name Files shows it under.
    pub locked: Vec<(FileId, Text)>,
    /// The first open vault changed since it was written to a stick: the name it shows.
    pub changed: Option<Text>,
    /// A stick waiting unvisited: its label.
    pub stick: Option<Text>,
    /// The flows in progress, in the order they were left.
    pub progress: Vec<Resuming>,
    /// The words of each held file's row button (Load wallet, Decode, Restore...), by file: the
    /// first of its menu in Files, for a kind with one obvious next step. A file not here has none.
    pub buttons: Vec<(FileId, Text)>,
    /// What each held file's details offer: its kind and the words of the offers of its menu in
    /// Files, in the menu's order.
    pub menus: Vec<FileMenu>,
}

/// A held file's details: what the file is called by kind and what its menu offers, as the words
/// each offer has in Files (`docs/SESSION-PANE.md` §2). A press names an offer by its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMenu {
    /// The file.
    pub id: FileId,
    /// What kind of file it is, as Files names it.
    pub kind: Text,
    /// The words of each offer of its menu, in order.
    pub offers: Vec<Text>,
}

/// The last write, as a job: "Written to {stick}" and the names of its files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// The stick's label.
    pub label: Text,
    /// The files it wrote, by name.
    pub names: Vec<Text>,
}

impl Written {
    /// The names of the files, joined, as the job's second line.
    #[must_use]
    pub fn names_line(&self) -> Text {
        Text::joined(&self.names, ", ")
    }
}

/// Which flow a row of the In progress group resumes.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Going {
    /// Make a new wallet, with the vaults and the backup it ends in.
    Create,
    /// Restore a wallet.
    Restore,
    /// A wallet's Back up on its own.
    Backup,
    /// A spend, and Spend from a backup.
    Spend,
    /// Sign a message.
    Message,
    /// A GPG key's or Secure Boot keys' backup, begun from Tools.
    Keys,
}

/// A flow in progress that the person left: its row of the In progress group, with Resume.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resuming {
    /// Which flow.
    pub going: Going,
    /// The destination it stands under.
    pub tab: Tab,
    /// Its row's own name, where it is a backup left on its own: whose it is ("Backup of Savings",
    /// "GPG key"). None for a flow its kind names.
    pub name: Option<Text>,
}

/// The destination a flow in progress stands under.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Tab {
    /// Wallets.
    Wallets,
    /// Tools.
    Tools,
    /// Vaults.
    Vaults,
}

/// The spend open on Spend's page, finished or not, as Spend from a backup follows it: what it
/// spends, and whether giving it up loses anything. Public data only; the spend's owner works it
/// out.
#[derive(Public, PartialEq, Eq)]
pub struct SpendOpen {
    /// The loaded wallet the transaction was read as spending from.
    pub wallet: Option<WalletId>,
    /// The name of the file or scan the transaction came from.
    pub source: Text,
    /// The transaction's id.
    pub txid: [u8; 32],
    /// A step of it is done, so giving it up loses something.
    pub begun: bool,
    /// Every signature is in and the transaction is made.
    pub finished: bool,
}

/// What came into the session and the person landed on: the row the session pane marks
/// "Just scanned" (`docs/SESSION-PANE.md` §1). It names the row by a fingerprint or a handle,
/// never by what was read.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Landed {
    /// A key, by its fingerprint.
    Key(Fingerprint),
    /// A wallet.
    Wallet(WalletId),
    /// A file Faraday holds, a PSBT waiting among them.
    File(FileId),
}

/// A landing: what came in and the number of the landing, which the pane scrolls to the marked
/// row once for each.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Landing {
    /// The row the landing names.
    pub what: Landed,
    /// The landing's number: a later landing has a greater one.
    pub serial: u32,
}

/// Whether `w` needs something now, by the one rule: a PSBT waiting for it, one of its keys held
/// until its backup is written ([`wallet_need`]), or a spend of it under way (`spend`).
#[must_use]
pub fn needs_something(
    w: &WalletView,
    waiting: &[WaitingItem],
    held: &[Fingerprint],
    spend: Option<&SpendUnder>,
) -> bool {
    spend.is_some_and(|s| s.wallet == Some(w.id)) || wallet_need(w, waiting, held).is_some()
}

/// How many of the session's wallets need something now: the Wallets destination's badge. Every
/// need rests on what waits or on the spend under way, so neither is no wallet, with no walk over
/// the wallets.
#[must_use]
pub fn wallets_needing(read: &dyn Read, spend: Option<&SpendUnder>) -> usize {
    let waiting = read.waiting();
    if waiting.is_empty() && spend.and_then(|s| s.wallet).is_none() {
        return 0;
    }
    let held = held_fingerprints(read);
    read.wallets()
        .iter()
        .filter(|w| needs_something(w, waiting, &held, spend))
        .count()
}

/// `(seeds a spend needs, seeds or keys)` as `main`'s `quorum`: the script's own where it states
/// one; where it states none (MuSig2, miniscript, a tree) every seed, never one: the shape a
/// wallet's row shows. The fewest seeds of any way to spend is [`spend_ways`]'.
#[must_use]
pub fn quorum(policy: &WalletPolicy) -> (usize, usize) {
    if let Some(stated) = policy.quorum() {
        return stated;
    }
    let n = seeds_of(policy).len().max(1);
    (n, n)
}

/// What the seeds `fps` of the wallet must do to spend (`main`'s `Session::spend_ways`): the
/// fewest seeds of any way to spend, and the ways as masks of seed places. Where the script
/// states a quorum, that quorum (a Taproot multisig's, and a tree's leaf where another key holds
/// the key path) and no ways. A MuSig2 wallet needs every seed. A wallet whose ways cannot be
/// worked out needs every seed, never one. Spend's signatures needed, Back up's plan and Check a
/// multisig setup's Quorum all read it.
#[must_use]
pub fn spend_ways(policy: &WalletPolicy, fps: &[Fingerprint]) -> (usize, Vec<u64>) {
    use faraday_bip::policy::Template;
    use faraday_bip::spend::Lock;
    if let Some((m, _)) = stated_quorum(policy) {
        return (m, Vec::new());
    }
    let all = fps.len().max(1);
    if fps.len() <= 1 {
        return (1, Vec::new());
    }
    let keys = policy.keys();
    // Each way as the seeds it needs; a way through a key with no seed of its own, or past 64
    // seeds, cannot be met by seeds.
    let paths: Vec<u64> = policy
        .spend_paths()
        .iter()
        // No seed can supply a hash's preimage, nor a way that needs no key.
        .filter(|p| !p.keys.is_empty() && !p.locks.contains(&Lock::Preimage))
        .filter_map(|p| {
            p.keys.iter().try_fold(0u64, |mask, &k| {
                let fp = keys.get(k)?.fingerprint()?;
                let i = fps.iter().position(|&f| f == fp)?;
                (i < 64).then_some(mask | 1 << i)
            })
        })
        .collect();
    if matches!(policy.template(), Template::MuSig) || paths.is_empty() {
        return (all, Vec::new());
    }
    let fewest = paths
        .iter()
        .map(|p| p.count_ones() as usize)
        .min()
        .unwrap_or(1);
    (fewest, paths)
}

/// The quorum the script itself states, if it states one (a tree's leaf only where another key
/// holds the key path).
#[must_use]
pub fn stated_quorum(policy: &WalletPolicy) -> Option<(usize, usize)> {
    use faraday_bip::policy::KeyPath;
    policy
        .quorum()
        .or_else(|| policy.tapscript_quorum())
        .or_else(|| {
            matches!(policy.key_path(), Some(KeyPath::Other(_)))
                .then(|| policy.leaf_quorum())
                .flatten()
        })
}

/// Which key of the wallet `fp` is, from 0, and how many more seeds a spend from it still needs
/// with the keys `held` here (`main`'s `wallet_key_found` and `keys_short`): what loading a
/// wallet's missing key says. None for a key the wallet does not have.
#[must_use]
pub fn wallet_key(
    policy: &WalletPolicy,
    fp: Fingerprint,
    held: impl Fn(Fingerprint) -> bool,
) -> Option<(usize, usize)> {
    // A silent payments wallet's one key is the seed its two halves were derived from.
    if let Some(silent) = policy.silent() {
        return (silent.fingerprint == fp).then(|| (0, usize::from(!held(fp))));
    }
    let slots: Vec<Option<Fingerprint>> = policy.keys().iter().map(|k| k.fingerprint()).collect();
    let n = slots.iter().position(|s| *s == Some(fp))?;
    let mut here: Vec<Fingerprint> = slots.into_iter().flatten().filter(|f| held(*f)).collect();
    // Where the script states a quorum its key slots count, else the seeds, each once.
    if stated_quorum(policy).is_none() {
        here.sort_by_key(|f| f.0);
        here.dedup();
    }
    Some((n, seeds_needed(policy).saturating_sub(here.len())))
}

/// The key of the wallet's one empty slot, as the wallet states it (its fingerprint, its path and
/// the extended public key there): what Add a key on the wallet's row asks for (`main`'s
/// `add_key_buttons`). None with several key slots empty, with none, or where the one empty slot
/// states no origin, so no seed can be told to be its.
#[must_use]
pub fn one_empty_slot(
    policy: &WalletPolicy,
    held: impl Fn(Fingerprint) -> bool,
) -> Option<(Fingerprint, Text, Text)> {
    let keys = policy.keys();
    let mut empty = keys.iter().filter(|k| !k.fingerprint().is_some_and(&held));
    match (empty.next(), empty.next()) {
        (Some(slot), None) => slot.stated(),
        _ => None,
    }
}

/// How many seeds a spend from `policy` needs: [`spend_ways`]' fewest, over the wallet's keys'
/// own seeds.
#[must_use]
pub fn seeds_needed(policy: &WalletPolicy) -> usize {
    let mut fps: Vec<Fingerprint> = Vec::new();
    for f in policy.keys().iter().filter_map(|k| k.fingerprint()) {
        if !fps.contains(&f) {
            fps.push(f);
        }
    }
    spend_ways(policy, &fps).0
}

/// A wallet's shape, as its card and its row in the session pane list it: "2 of 3" or "single key" (a wallet of one seed and
/// one key).
#[must_use]
pub fn shape(policy: &WalletPolicy, s: &Strings) -> Text {
    let (m, n) = quorum(policy);
    if n > 1 || policy.keys().len() > 1 {
        Text::fill(
            s.sidebar_count,
            &[&faraday_text::text!("{}", m), &faraday_text::text!("{}", n)],
        )
    } else {
        Text::of(s.sidebar_single_key)
    }
}

/// A wallet's shape in a few words, its script with it: "2 of 3 · native SegWit multisig",
/// "Single key · Taproot" (`main`'s `Session::shape`).
#[must_use]
pub fn kind_line(policy: &WalletPolicy, s: &Strings) -> Text {
    use faraday_bip::keys::ScriptType;
    use faraday_bip::policy::{Template, Wrapper};
    let script = |t: ScriptType| match t {
        ScriptType::Legacy => s.wallet_legacy,
        ScriptType::NestedSegwit => s.wallet_nested_segwit,
        ScriptType::NativeSegwit => s.wallet_native_segwit,
        ScriptType::Taproot => s.wallet_taproot,
    };
    let n = |k: usize| Text::num(k as u64);
    let keys = policy.keys().len();
    if policy.silent().is_some() {
        return Text::of(s.wallet_1_key_silent);
    }
    if let Some((m, k)) = policy.tapscript_quorum() {
        return Text::fill(s.wallet_of_taproot_multisig, &[&n(m), &n(k)]);
    }
    match policy.template() {
        Template::Single { script: t } => Text::fill(s.wallet_single_key, &[script(t)]),
        Template::Multi { wrapper, .. } => {
            let (m, k) = quorum(policy);
            let template = match wrapper {
                Wrapper::Sh => s.wallet_of_legacy_multisig,
                Wrapper::ShWsh => s.wallet_of_nested_segwit,
                Wrapper::Wsh => s.wallet_of_native_segwit,
            };
            Text::fill(template, &[&n(m), &n(k)])
        }
        Template::Miniscript { .. } => Text::fill(s.wallet_keys_miniscript, &[&n(keys)]),
        Template::Tree => Text::fill(s.wallet_keys_taproot, &[&n(keys)]),
        Template::MuSig => Text::fill(s.wallet_of_musig2, &[&n(keys), &n(keys)]),
        Template::Silent => Text::of(s.wallet_1_key_silent),
    }
}

/// A wallet's descriptor as its summary row says it (`docs/DESIGN.md` §4.5): its shape, its keys'
/// fingerprints, and " · #" and the checksum where the wallet did not come from a record.
#[must_use]
pub fn descriptor_summary(w: &WalletView, s: &Strings) -> Text {
    let fps: Vec<String> = w // public text: fingerprints and kind lines
        .policy
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .map(|fp| faraday_keys::identity::fp_text(fp).as_str().to_owned()) // public text: fingerprints and kind lines
        .collect();
    let mut line = kind_line(&w.policy, s).as_str().to_owned(); // public text: fingerprints and kind lines
    if !fps.is_empty() {
        line.push_str(" · ");
        line.push_str(&fps.join(", ")); // public text: fingerprints and kind lines
    }
    if !matches!(w.source, WalletSource::Vault(_)) {
        line.push_str(" · #");
        line.push_str(w.policy.checksum());
    }
    Text::of(&line)
}

/// Where a wallet came from, as `present` words it: `main`'s `source` text and `Origin` in one.
#[derive(Public, PartialEq, Eq)]
pub enum WalletSource {
    /// Make a new wallet: "Made here", worded on its own.
    Made,
    /// Spend from a backup's own Typed words step.
    TypedWords,
    /// Seeds' own Typed seeds step.
    TypedSeeds,
    /// A vault's own wallet: the vault's name.
    Vault(Text),
    /// Anything else, as read: a file's name, a search.
    Named(Text),
}

/// A file held: its name, kind and whether it holds a secret; never its bytes or any text read
/// from them.
pub struct FileView {
    /// The file's handle.
    pub id: FileId,
    /// The file's name.
    pub name: Text,
    /// The kind of file it was read as.
    pub kind: FileKind,
    /// Whether the file holds a secret.
    pub secret: bool,
}

/// The fingerprint a passphrase file's name carries: `passphrase-` and eight hex digits, `.txt`,
/// the key its passphrase makes with the words kept beside it. `None` for any other name.
#[must_use]
pub fn passphrase_file(name: &str) -> Option<&str> {
    let fp = name.strip_prefix("passphrase-")?.strip_suffix(".txt")?;
    (fp.len() == 8 && fp.bytes().all(|b| b.is_ascii_hexdigit())).then_some(fp)
}

/// What the Inbox's files give together (`main`'s `Found`), with each file by its handle and no
/// byte of any: the fingerprint of a seed is public, the seed is not here.
#[derive(Default)]
pub struct Found {
    /// Wallets the files describe, once each by descriptor, and the session's own.
    pub wallets: Vec<FoundWallet>,
    /// Seeds the files give or the session holds, once each by fingerprint.
    pub seeds: Vec<FoundSeed>,
    /// Account keys no wallet here uses and no seed here gives: each a potential watch-only wallet.
    pub xpubs: Vec<FoundXpub>,
    /// Backups short of their parts, one line each (a count, a threshold).
    pub waiting: Vec<Text>,
    /// The PSBTs a key of the session is left to sign: each spends from a loaded wallet, and is not
    /// one signed already that no key here is left to sign (`main`'s `spends_from` and
    /// `checked_not_signed`, which its Files offers Sign by).
    pub to_sign: Vec<FileId>,
    /// Each PSBT of the Inbox with the id of its transaction, by which Files knows another
    /// signer's copy of the open spend ([`SpendOpen::txid`]).
    pub psbts: Vec<(FileId, [u8; 32])>,
}

static NOTHING_FOUND: Found = Found {
    wallets: Vec::new(),
    seeds: Vec::new(),
    xpubs: Vec::new(),
    waiting: Vec::new(),
    to_sign: Vec::new(),
    psbts: Vec::new(),
};

/// The vault files the Inbox and the Outbox hold, by what the way to a vault needs of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum VaultFiles {
    /// No vault file: the way is to make one.
    #[default]
    None,
    /// One vault file, by its name: the way is to unlock it.
    One(Text),
    /// Several: the way is to unlock one.
    Several,
}

static NO_VAULT_FILES: VaultFiles = VaultFiles::None;

/// A wallet the Inbox describes, or one the session holds.
pub struct FoundWallet {
    /// The wallet's name.
    pub name: Text,
    /// The descriptor as the same wallet reads from any file: one wallet however many files say it.
    pub descriptor: Text,
    /// The files that describe it.
    pub files: Vec<FileId>,
    /// Its keys' fingerprints.
    pub keys: Vec<Fingerprint>,
    /// Its shape in a few words: "Single key · native SegWit", "2 of 3 · native SegWit".
    pub shape: Text,
    /// Signatures it needs, as the policy says (one when it has no quorum).
    pub needed: usize,
    /// Of its keys, how many a seed here or loaded gives.
    pub seeds_here: usize,
    /// The session's wallet that is this one, when it is loaded.
    pub loaded: Option<WalletId>,
}

/// A seed the Inbox gives, or one already loaded.
pub struct FoundSeed {
    /// Its master fingerprint, with no passphrase.
    pub fingerprint: Fingerprint,
    /// The file's name without its extension, or the loaded key's name.
    pub label: Text,
    /// The ways to it, the first the one used: each the files that make it by themselves (a words
    /// file, one with its passphrase file, as many shares of one set as it needs). None for a key
    /// the session holds.
    pub sets: Vec<Vec<FileId>>,
    /// The copies and the spare shares of those sets, which nothing loads.
    pub beside: Vec<FileId>,
    /// The session has it already.
    pub loaded: bool,
}

impl FoundSeed {
    /// Every file it comes from, the copies and spare shares last.
    pub fn files(&self) -> impl Iterator<Item = FileId> + '_ {
        self.sets.iter().flatten().chain(&self.beside).copied()
    }
}

/// An account key in the Inbox that no wallet here uses.
pub struct FoundXpub {
    /// The key expression, `[fingerprint/path]xpub`.
    pub key: Text,
    /// The key's master fingerprint.
    pub fingerprint: Fingerprint,
    /// Its path from the master, as text.
    pub path: Text,
    /// The files it comes from.
    pub files: Vec<FileId>,
}

impl Found {
    /// The wallet file `id` describes, when the session holds it.
    #[must_use]
    pub fn loaded_for(&self, id: FileId) -> Option<WalletId> {
        self.wallets
            .iter()
            .find(|w| w.files.contains(&id))
            .and_then(|w| w.loaded)
    }

    /// Whether the share file `id` is of a set whose held shares make its seed, a copy and a
    /// spare share included.
    #[must_use]
    pub fn shares_enough(&self, id: FileId) -> bool {
        self.seeds.iter().any(|s| s.files().any(|f| f == id))
    }

    /// Seeds no wallet here names: potential wallets.
    #[must_use]
    pub fn potential(&self) -> Vec<&FoundSeed> {
        self.seeds
            .iter()
            .filter(|s| !self.wallets.iter().any(|w| w.keys.contains(&s.fingerprint)))
            .collect()
    }
}

/// What a held file is, as the file classification reads it: `main`'s `wallet::FileKind`.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// A partially signed transaction.
    Psbt,
    /// A wallet descriptor or export file.
    Wallet,
    /// A wallet file that holds a secret.
    SecretWallet,
    /// A key file that holds a secret.
    KeyWithSecret,
    /// A signed transaction.
    Transaction,
    /// A sheet of paper, read as text.
    Sheet,
    /// A message to sign or one that was signed.
    Message,
    /// A key file.
    Key,
    /// A file of words.
    Words,
    /// A share of a split key.
    Share,
    /// A vault file.
    Vault,
    /// A file of vault entries.
    Entries,
    /// A bootable EFI image.
    EfiImage,
    /// A KeePass database.
    Kdbx,
    /// A KeePass database of another kind.
    KdbxOther,
    /// A PDF document.
    Pdf,
    /// A part of a seed that is split over several files.
    SeedPart,
    /// A line that holds a key.
    KeyLine,
    /// A plain text file.
    Text,
    /// A GPG file.
    Gpg,
    /// A Core wallet file.
    CoreWallet,
    /// A Krux encrypted code.
    KruxCode,
    /// A file of another kind.
    Other,
}

impl FileKind {
    /// Whether a file of this kind may hold a Krux code (`docs/KEF.md` §15.2): what **From
    /// Files** offers. Whether it does is told when it is pressed.
    #[must_use]
    pub fn may_be_krux(self) -> bool {
        matches!(self, FileKind::KruxCode | FileKind::Text | FileKind::Other)
    }
}

/// One thing the session holds until it is dealt with.
pub enum WaitingItem {
    /// A PSBT waiting to be signed.
    Psbt(WalletId),
    /// A key held until its backup is written.
    Held(KeyId),
}

/// What the session reports changed.
pub enum Changed {
    /// A key came into the session.
    KeyCame(KeyId),
    /// A key left the session.
    KeyGone(KeyId),
    /// A wallet came into the session.
    WalletCame(WalletId),
    /// A wallet left the session.
    WalletGone(WalletId),
    /// A file came into the Inbox or Outbox.
    FileCame(FileId),
    /// A file left the Inbox or Outbox.
    FileGone(FileId),
    /// A file or a wallet was given another name.
    Renamed,
    /// A key began to be held for its backup.
    Held(KeyId),
    /// A held key was released.
    HeldReleased(KeyId),
    /// A held key's hold is a backup flow's from now, or its copy is written and the flow locks
    /// again: the copies in the vaults do not say it waits.
    HeldByFlow(KeyId),
    /// The network changed.
    Network(Network),
}

/// A wallet of several keys comes in only through the sheet that shows its keys (F254): the
/// wallet the person is shown. The session checks it again at `ConfirmWallet`.
#[derive(Public)]
pub struct Confirm {
    /// The policy of the wallet shown.
    pub policy: WalletPolicy,
    /// The name chosen for it, if any.
    pub name: Option<Text>,
    /// Where it came from.
    pub source: WalletSource,
}

/// Why a wallet was not added.
#[derive(Public)]
#[expect(
    clippy::large_enum_variant,
    reason = "the kernel's enums carry the domain's real types, which differ in size; a value is moved once"
)]
pub enum AddRefusal {
    /// The wallet needs the person's confirmation first.
    Unconfirmed(Confirm),
    /// The wallet was refused.
    Refused(Refusal),
}

/// A key as it comes in: each variant a wiping type, moved in.
pub enum KeyInput {
    /// A key given as recovery words.
    Words(SecretText),
    /// A key given as seed bytes.
    Seed(Bytes),
    /// A key given as an extended private key.
    Xprv(SecretText),
    /// A key given as Electrum's seed words, English words one space between; its extension is
    /// the passphrase that goes with it (`docs/KEY-FORMS.md` §8).
    Electrum(SecretText),
    /// A key given as shares of a split secret.
    Shares(Vec<SecretText>),
    /// The key of a codex32 set made here, taken from its finished work set: a wiping type,
    /// moved in.
    Codex32(faraday_keys::CodexKey),
    /// Such a key, of codex32 strings one of which went in by a correction: what the key carries
    /// from then on, taken in with it so that it is never in the session without it.
    Corrected(Box<KeyInput>, Mark),
}

impl KeyInput {
    /// What the key carries where a string of it was corrected.
    #[must_use]
    pub fn mark(&self) -> Option<Mark> {
        match self {
            KeyInput::Corrected(_, mark) => Some(*mark),
            _ => None,
        }
    }

    /// The key with what its strings carry, if anything.
    #[must_use]
    pub fn marked(self, mark: Option<Mark>) -> KeyInput {
        match mark {
            Some(mark) => KeyInput::Corrected(Box::new(self), mark),
            None => self,
        }
    }
}

/// Why a `Draw` gives no bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoRandomness {
    /// The system gave no seed or no answers in the time it is given (F102).
    System,
    /// More bytes than one draw gives: the most is 26 answers of 32 bytes.
    TooLong,
}

/// `Sign`'s answer. `MusigSession` is `faraday-psbt`'s: never `Clone`, its secret nonces wiped
/// when it drops, each taken out by value when it signs. `signing` is public: each signature
/// written with the input and the fingerprint that made it (`signed_inputs`, what Spend shows as
/// signed here), the public nonces written for this device's keys (`nonces_written`, what a
/// version 2 file's older nonce is replaced by), `nonces_shared` and `complete`.
pub struct Signed {
    /// The PSBT with the signatures added.
    pub psbt: Bytes,
    /// The state of a multisignature round that goes on, if any.
    pub round: Option<MusigSession>,
    /// What was signed and what was left.
    pub signing: faraday_psbt::SignResult,
}

/// `Sign`'s refusal: why, and the round moved in, moved back whole (`main` put the round back
/// from every answer and took it only once no refusal was left).
pub struct NotSigned {
    /// Why nothing was signed.
    pub why: SignRefusal,
    /// The state of the multisignature round, if any.
    pub round: Option<MusigSession>,
}

/// Why `Sign` signed nothing: `main`'s refusals of the Sign press and of `Session::sign_job`,
/// typed. Public data only.
#[derive(Clone, PartialEq, Eq)]
pub enum SignRefusal {
    /// The signing keys held for their backup (`sign_here_backup_first`).
    BackupFirst(Vec<Fingerprint>),
    /// No key the session holds signs this PSBT (`wallet_no_signing_key`).
    NoSigningKey,
    /// The PSBT has a MuSig2 input and the session is not seeded (`no_randomness`).
    NoRandomness,
    /// The same transaction was signed before and now states other amounts for its inputs, with
    /// no override (`sign_here_this_transaction`, `main`'s `amounts_refused`; 03 §7.4, §7.7).
    OtherAmounts,
    /// `Network`; `SigningUnavailable` is the `fault`.
    Keys(Refusal),
    /// The signing's own refusal (`main`'s `sign_error_text`).
    Psbt(faraday_psbt::Error),
    /// A lock dropped the signing and then stopped: nothing was signed, and the round given with
    /// it does not come back.
    Stopped,
}

/// `SignMessage`: where it signs, the message and the format.
pub struct SignMessage {
    /// Where the signing key is.
    pub at: MessageAt,
    /// The message to sign.
    pub text: Text,
    /// The format the message is signed in.
    pub format: faraday_psbt::message::Format,
}

/// Where a message is signed: `main`'s two ways in.
#[derive(Clone, PartialEq, Eq)]
pub enum MessageAt {
    /// Receive address `index` of a single-key wallet (`main`'s `Session::sign_message`). The
    /// receive chain only, held by this type: a wallet's change address is signed as `Key`.
    Wallet {
        /// The wallet whose address signs.
        wallet: WalletId,
        /// The index of the receive address.
        index: u32,
    },
    /// A loaded key's address at its full path, found by Check an address (`main`'s
    /// `Session::sign_message_at`): a single-key wallet's change address, or an address of a
    /// key's standard account outside any wallet. `address` is the address found.
    Key {
        /// The fingerprint of the key.
        fingerprint: Fingerprint,
        /// The derivation path of the address.
        path: faraday_bip::bitcoin::bip32::DerivationPath,
        /// The script type of the address.
        script: faraday_bip::keys::ScriptType,
        /// The address found.
        address: Text,
    },
}

/// Why `SignMessage` signed nothing: `main`'s refusals of its two signing calls and of the
/// press, typed. Public data only.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MessageRefusal {
    /// The key is held for its backup (`message_waits_backup`).
    Held(Fingerprint),
    /// No wallet under the handle (`wallet_no_such_wallet`); also the `fault`.
    Gone,
    /// Not a single-key wallet, or its policy names no key.
    NotSingle,
    /// The wallet's key has no master fingerprint.
    NoFingerprint,
    /// The wallet's key has no origin path.
    NoOrigin,
    /// No key of that fingerprint in the session.
    NotLoaded(Fingerprint),
    /// An index of 2^31 or more (no normal child).
    Index,
    /// `Wallet`: the key signs for another address than the wallet's.
    NotYourKey(Fingerprint),
    /// `Key`: the key gives no public key at the path.
    CannotDerive(Fingerprint),
    /// `Key`: the key gives another address at the path.
    NotThisAddress(Fingerprint),
    /// The signing's own refusal (a format the script cannot sign).
    Format(faraday_psbt::message::Error),
    /// A lock dropped the signing and then stopped: nothing was signed.
    Stopped,
}

/// Takes a key into the session.
pub struct AddKey {
    /// The key to add.
    pub key: KeyInput,
    /// The passphrase to apply to it, if any.
    pub passphrase: Option<SecretText>,
}

/// Add the held key's words again under its own passphrase followed by a found suffix (what a
/// passphrase search found, `SearchFound.suffix`), as `main`'s `Keys::add_with_suffix`. The suffix
/// is moved in and wipes as it drops; the new key is answered by its handle. Refused as `AddKey`
/// is (a stick attached, Practice, a key already held) and for a key not loaded or with no words.
pub struct AddFound {
    /// The loaded key the new one is made from.
    pub key: KeyId,
    /// The suffix added to its words.
    pub suffix: SecretText,
    /// The name of the new key.
    pub label: Text,
}

/// Add the BIP-85 child of a held key as a key of the session, as `main`'s Load as a key did: the
/// English words child of `words` words at `index` below the held key with this fingerprint. The
/// child is worked out inside `faraday-keys` and no words leave it. The child carries the mark of
/// its parent (a published or online-made parent makes it so, as `main`'s `note_child`), and is
/// recorded as a child seed of it only when `record`. The new key is answered by its handle.
/// Refused as `AddKey` is (a stick attached, a key already held, not a sample in Practice, a
/// moving session) and as `Words` for a key not loaded or a length or index BIP-85 does not take.
pub struct AddChild {
    /// The key it is made from, by master fingerprint.
    pub parent: Fingerprint,
    /// The number of words of the new key.
    pub words: u8,
    /// The index the new key is made at.
    pub index: u32,
    /// Whether the child is recorded with the session.
    pub record: bool,
}

/// Keep this key for a check: the check a flow's store gave up, moved in whole (the key and what
/// it was read from; never `Clone`, not `Debug`, wiped as it drops). `main`'s `Keys::check_keep`
/// and `check_keep_codex32`.
pub struct KeepCheck {
    /// The check taken of the key.
    pub taken: faraday_keys::TakenCheck,
    /// What the key carries where a string of it came by a correction (`docs/CODEX32.md` §8.4).
    pub mark: Option<Mark>,
}

/// `KeepCheck`'s refusal: `main`'s refusal, and the check moved back whole where it was not kept,
/// for the flow to hold again. A session that is moving (the lock that follows wipes all) and a
/// change that faults drop the check, wiped, and give `None`.
pub struct NotKept {
    /// Why the key was not kept.
    pub why: Refusal,
    /// The check taken of the key, if any.
    pub check: Option<faraday_keys::TakenCheck>,
}

/// Takes a key out of the session.
pub struct RemoveKey(pub KeyId);

/// Keep the published key for testing: the caution does not come again for it this session.
pub struct KeepPublished(pub KeyId);

/// Takes every key out of the session.
pub struct RemoveAll;

/// Adds a wallet to the session.
pub struct AddWallet {
    /// The policy of the wallet.
    pub policy: WalletPolicy,
    /// The name to give it, if any.
    pub name: Option<Text>,
    /// Where it came from.
    pub source: WalletSource,
}

/// Confirms a wallet the person was shown.
pub struct ConfirmWallet(pub Confirm);

/// The named way a wallet comes in with no sheet (F254, `main`'s `add_kept`): the person's own
/// records, a vault's wallets and the public samples. The session's other refusals stand.
pub struct AddKept {
    /// The policy of the wallet.
    pub policy: WalletPolicy,
    /// The name of the wallet, if any.
    pub name: Option<Text>,
    /// Where it came from.
    pub source: WalletSource,
}

/// The keys a vault's load job worked out, moved in whole with what their records say of them
/// (a codex32 set, a parent, Seed XOR, SLIP-39, made online): the one way a vault's keys come in,
/// since a key's words do not leave `faraday-keys` (F70). The session adds each key the store
/// takes, and refuses the whole set worked out on another network.
pub struct AddLoaded(pub faraday_keys::job::KeysLoaded);

/// What `AddLoaded` added: the handles of the keys that joined, in the order they came, and why
/// each key of the load was left out.
pub struct Loaded {
    /// The keys the wallet loaded.
    pub keys: Vec<KeyId>,
    /// The refusals of the keys that were not loaded.
    pub refused: Vec<Refusal>,
}

/// Takes a wallet out of the session.
pub struct RemoveWallet(pub WalletId);

/// Takes a wallet out of the session.
pub struct RenameWallet {
    /// The wallet to rename.
    pub wallet: WalletId,
    /// Its new name.
    pub name: Text,
}

/// Marks a wallet as checked.
pub struct MarkChecked(pub WalletId);

/// Sets the person's ticks of a wallet's keys (`WalletView::ticks`): one per key of the wallet,
/// as the Wallets feature merged them. Ticks of another count, or of a wallet not held, change
/// nothing.
pub struct TickKeys {
    /// The wallet whose keys were ticked.
    pub wallet: WalletId,
    /// One tick per key, in the wallet's order.
    pub ticks: Vec<bool>,
}

/// Whether the passphrase makes the fingerprint `key` from the words of the loaded key with that
/// fingerprint: the session works it out in a job of its own (a key's words never leave it), and
/// answers [`PassCheck`]. The passphrase is moved in and wiped when the job ends.
pub struct CheckPassphrase {
    /// The master fingerprint of the key.
    pub key: [u8; 4],
    /// The passphrase to check.
    pub passphrase: SecretText,
}

/// What a [`CheckPassphrase`] found.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum PassCheck {
    /// The passphrase makes the key's fingerprint.
    Matches,
    /// It makes another, or the key is not loaded or has no words.
    Differs,
    /// A lock dropped the check and then stopped: nothing was checked.
    Stopped,
}

/// The seed a `Compare` reads (My seed makes my wallet's Compare with the wallet app's).
pub enum CompareSeed {
    /// A loaded key, named by its handle: the session's own job reads it.
    Loaded(KeyId),
    /// The key a check holds, which the flow holds in a store of its own: its words and
    /// passphrase moved in, worked out again in the job (a PBKDF2, twice with a passphrase) and
    /// wiped as it ends.
    Words {
        /// The words of the key.
        words: SecretText,
        /// The passphrase of the key, if any.
        passphrase: Option<SecretText>,
    },
    /// The same for a key made of a master seed with no words (a SLIP-39 or codex32 backup, a
    /// scanned seed): the bytes moved in and wiped as the job ends.
    Seed(Bytes),
    /// The key a check holds, taken out of the flow's store whole: the job works the compare out
    /// of it inside `faraday-keys` and the answer gives it back ([`Comparison::check`]). A
    /// moving session, a fault, a stop, a newer compare or a lock drops it, wiped.
    Check(faraday_keys::TakenCheck),
}

/// What a `Compare` answers: what it found, and the check a [`CompareSeed::Check`] moved in, whole,
/// for the flow to hold again (`None` for another seed, and for an answer that drops it: a moving
/// session, a newer compare, a stop, a lock or a fault).
pub struct Comparison {
    /// The result of the comparison.
    pub result: Result<Compared, Refusal>,
    /// The check taken of the key, if any.
    pub check: Option<faraday_keys::TakenCheck>,
}

impl Comparison {
    /// An answer that holds no check.
    pub fn of(result: Result<Compared, Refusal>) -> Comparison {
        Comparison {
            result,
            check: None,
        }
    }
}

/// What a key, an address or a wallet the person gives is held against: the seed and the account
/// picked of it (public values, as the Result shows them). `main`'s `Job::SeedCompare`.
pub struct Compare {
    /// The seed to compare with.
    pub seed: CompareSeed,
    /// The seed's fingerprint, the passphrase applied.
    pub fingerprint: Fingerprint,
    /// The same words' fingerprint with no passphrase, where one was given.
    pub without: Option<Fingerprint>,
    /// The account's path.
    pub derivation: faraday_bip::bitcoin::bip32::DerivationPath,
    /// The account's path as the Result writes it, `m/84h/0h/0h`.
    pub path: Text,
    /// The account's extended public key.
    pub xpub: faraday_bip::bitcoin::bip32::Xpub,
    /// The script the account's addresses are of.
    pub kind: faraday_bip::keys::ScriptType,
    /// The account is a multisig cosigner's (BIP-48).
    pub cosigner: bool,
    /// The value typed, scanned or taken from a file.
    pub text: Text,
}

/// What a `Compare` answers: public values only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compared {
    /// The value is this seed's, with the line saying more where there is one.
    Matches(Option<Text>),
    /// It is not, with the line saying more where there is one, and whether the line is a
    /// warning (an origin names this seed and its key is not).
    Differs(Option<Text>, bool),
    /// The value is none the comparison takes.
    Refused(Text),
    /// The value is a secret or too long a value: refused, and the field it came from is to be
    /// emptied.
    Secret(Text),
    /// A newer compare was asked before this one ended: its result is dropped.
    Replaced,
}

/// Why a Krux code's open, seal or timed run was not done: the session's own refusals, before any
/// work (`main`'s `may_load_keys`, `kef_seed_plaintext`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KefRefusal {
    /// The session is moving: nothing more comes in before the lock.
    Moving,
    /// The self-test has not passed: no key or code is taken.
    SelfTest,
    /// A stick or card is in the way: no secret is taken while one is attached.
    Stick,
    /// The key is not loaded.
    NoKey,
    /// The key has nothing a code is made of: a seed of 15, 18 or 21 words, another list's, or
    /// none (`Keys::kef_entropy`).
    NotOffered,
}

/// Opens a Krux encrypted code (`docs/KEF.md` §7): the session builds the job, tries each form
/// of the passphrase in order and answers the first that opens. Nothing runs before the change.
/// The forms are moved in and wipe as the job ends; a newer open, a [`StopKef`], a stick arriving
/// or a lock stops the job and answers [`OpenFailure::Stopped`].
pub struct OpenKef {
    /// The envelope to open.
    pub envelope: faraday_keys::kef::Envelope,
    /// The passphrase forms to try, the typed form first (`faraday_keys::kef::reading_passphrases`,
    /// or the hex bytes).
    pub forms: Vec<Bytes>,
}

/// Opens a Krux code made from a loaded key and says whether it holds that key's seed
/// (`docs/KEF.md` §15.2, Check my code): the open is [`OpenKef`]'s, under the same job and its
/// stops, and what opened is compared inside `faraday-keys` with the key's entropy
/// (`faraday_keys::kef::seed_matches`, `Reveal::KefCode`). The answer is a yes or a no: nothing
/// that opened, and nothing of the key, reaches the part that asked.
pub struct CheckKef {
    /// The envelope to open.
    pub envelope: faraday_keys::kef::Envelope,
    /// The passphrase forms to try, the typed form first.
    pub forms: Vec<Bytes>,
    /// The loaded key the code was made from.
    pub key: KeyId,
}

/// What an open gave: the contents, which wipe, and whether the check passed only after putting
/// NULs back (`docs/KEF.md` §4.2).
pub struct KefOpened {
    /// The opened plaintext.
    pub plaintext: Bytes,
    /// Whether the passphrase had to be retried.
    pub retried: bool,
}

/// Why a code did not open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenFailure {
    /// No form opened it: every failure after the passphrase reads the same (`docs/KEF.md` §7.4).
    Failed,
    /// Stopped: by a stop, a newer open, a stick arriving or a lock. The part that asked ends its
    /// wait and keeps what it had.
    Stopped,
    /// Refused before any work.
    Refused(KefRefusal),
}

/// What a code is made of.
pub enum SealFrom {
    /// These bytes (a passphrase, a note, a codex32 share, a wallet's text), moved in.
    Plaintext(Bytes),
    /// The loaded key's seed entropy, 16 or 32 bytes (`Keys::kef_entropy`): read in the session
    /// and never given out.
    Key(KeyId),
}

/// A code's id.
pub enum KefId {
    /// These bytes: random ones the part drew, or public ones the person chose.
    Bytes(Vec<u8>),
    /// The fingerprint of the loaded key's words with no passphrase, public (`Keys::words_fingerprint`);
    /// only for [`SealFrom::Key`].
    WordsFingerprint,
}

/// Seals a Krux encrypted code (`docs/KEF.md` §6, §7): the session builds the job and answers the
/// code, which is public. The part draws the IV (`Draw`, 12 or 16 bytes, none for ECB) and any
/// random id; the count already holds Krux's change for a public id. Refused as `main` refused: a
/// passphrase Faraday does not write, a version it does not write, an id or count out of range, an
/// empty plaintext, an IV of the wrong length (all `SealError`, before any work), no key, a key
/// with no entropy to give, a session moving, a self-test not passed or a stick in the way.
pub struct SealKef {
    /// The passphrase to seal with.
    pub passphrase: SecretText,
    /// What to seal.
    pub from: SealFrom,
    /// The version of the format.
    pub version: u8,
    /// The identifier of the envelope.
    pub id: KefId,
    /// The iteration count.
    pub count: u32,
    /// The initialisation vector.
    pub iv: Vec<u8>,
}

/// Why a code was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SealFailure {
    /// The seal refused what it was given, before the work.
    Sealing(faraday_keys::kef::SealError),
    /// Refused by the session.
    Refused(KefRefusal),
    /// Stopped: by a stop, a newer seal, a stick arriving or a lock.
    Stopped,
}

/// Which of the session's Krux jobs a [`StopKef`] stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KefJob {
    /// Opening an envelope.
    Open,
    /// Sealing an envelope.
    Seal,
    /// Timing the work.
    Timing,
}

/// Stops the open, the seal or the timed run out, if any: its job stops at its next step and its
/// ask is answered `Stopped` (a timed run, `None`) at once, so a late result is dropped.
pub struct StopKef(pub KefJob);

/// A short timed run of PBKDF2 (50,000 rounds), to size the estimate of a code's time. It answers
/// the milliseconds it took, as the session's clock saw them from the change to the job's end
/// (a job has no clock of its own), or `None` for a run that was stopped, replaced, or not
/// started because an open or a seal is out; an open or a seal stops it as it starts.
pub struct KefTime;

/// Which dial a [`Search`] turns (`main`'s `faraday_keys::Dial`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchDial {
    /// The account index below the key's own master.
    Account,
    /// A suffix on the key's passphrase, over its words.
    Passphrase,
}

/// A vanity search over a loaded key (03 §7.3): the first address of the key made to begin with
/// `prefix`, tried from `from` in the dial's own order, a slice of rounds at a time, until a find, the end of the
/// counters, a [`StopSearch`], a newer search, a moving session, the key's removal or a lock. `main`'s vanity grind.
/// The prefix is as the feature checked it; a prefix no address can begin with ends as
/// [`Searched::Exhausted`], as `main`'s did.
pub struct Search {
    /// The key to search with.
    pub key: KeyId,
    /// How hard to search.
    pub dial: SearchDial,
    /// The kind of address to find.
    pub kind: faraday_bip::vanity::Kind,
    /// The prefix to look for.
    pub prefix: Text,
    /// The first counter to try: 0, or just past the last find.
    pub from: u64,
}

/// Stops the search out, if any: its slice stops at the end of its round and its ask is answered
/// [`Searched::Stopped`] at once, so a late find is dropped.
pub struct StopSearch;

/// What a search found. The suffix is a secret (the passphrase dial's) and wipes as it drops; it
/// is moved to the asker and the owner keeps none.
pub struct SearchFound {
    /// Where the candidate sat in the dial's own order.
    pub counter: u64,
    /// The account the address was made at; 0 on the passphrase dial.
    pub account: u32,
    /// The address found.
    pub address: Text,
    /// The characters appended to the key's passphrase; empty on the account dial.
    pub suffix: SecretText,
}

/// What a [`Search`] answers.
pub enum Searched {
    /// A match was found.
    Found(SearchFound),
    /// Every counter was tried with no find (or the prefix cannot begin an address).
    Exhausted,
    /// The key is not loaded, or its words are not held (the passphrase dial turns them).
    NoKey,
    /// The passphrase dial in Practice: refused, as `main` refused it.
    Practice,
    /// A moving session takes no search.
    Moving,
    /// Stopped by a stop, a newer search or a lock; a search stopped for a lock is answered so.
    Stopped,
}

/// What `WithPassphrase` does with the key the words and the passphrase make.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum PassphraseThen {
    /// Answer its fingerprint and add nothing.
    Fingerprint,
    /// Answer its fingerprint and add the key beside the loaded one.
    Add,
}

/// Works out the key a loaded key's words and a typed passphrase make (03 §7.3). The key is
/// named by its fingerprint, as `CheckPassphrase` names it; the key made is labelled "<the loaded
/// key's label> · passphrase" by the session.
pub struct WithPassphrase {
    /// The master fingerprint of the key.
    pub key: [u8; 4],
    /// The passphrase to apply.
    pub passphrase: SecretText,
    /// What to do with the passphrased key.
    pub then: PassphraseThen,
}

/// The key a passphrase made: its fingerprint, and its handle once it is added (`Add`, also for
/// a key already held).
#[derive(Public, Copy, PartialEq, Eq)]
pub struct PassphrasedKey {
    /// The master fingerprint of the passphrased key.
    pub fingerprint: Fingerprint,
    /// Its handle, if it was kept.
    pub key: Option<KeyId>,
    /// The session did not hold it before: this change added it.
    pub new: bool,
}

/// Follows another network. The losses are the asker's own, which it carries across a move (03
/// §7.4, A36): they do not stop the move, as another part's would.
pub struct Follow(pub Network, pub crate::lock::Losses);

/// `Follow`'s answer (03 §7.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followed {
    /// The network is of the session's kind: go on and send the change that takes it.
    Same,
    /// The session moves: the scope restarts in this network's mode (05 §1.1).
    Moves(Network),
}

/// Signs a PSBT with the keys held.
pub struct Sign {
    /// The PSBT to sign.
    pub psbt: Bytes,
    /// The state of a multisignature round, if any.
    pub round: Option<MusigSession>,
    /// The holdable dangers the person held past on Review (F136).
    pub accepted: Vec<faraday_psbt::WarningKind>,
}

/// Draws random bytes from the session's answers.
pub struct Draw {
    /// What the bytes are for.
    pub what: &'static str,
    /// The number of bytes to draw.
    pub n: usize,
}

/// New key's This device: 32 bytes, one answer from the session's pool, as it is, or with the
/// person's own randomness SHA-256("faraday device own" ‖ answer ‖ acc) (`docs/OWN-RANDOMNESS.md`
/// §2.3); never hashed as a `Draw` is. Answered as a `Draw` is.
pub struct DrawDevice;

impl From<DrawDevice> for crate::shared::AnyChange {
    fn from(change: DrawDevice) -> crate::shared::AnyChange {
        crate::shared::AnyChange::Session(Change::DrawDevice(change))
    }
}

impl crate::shared::Change for DrawDevice {
    type Done = Result<Bytes, NoRandomness>;

    fn take(done: crate::shared::Done) -> Result<Self::Done, crate::shared::Done> {
        match done {
            crate::shared::Done::Session(Done::Draw(done)) => Ok(done),
            other => Err(other),
        }
    }

    fn fault() -> Self::Done {
        Err(NoRandomness::System)
    }
}

/// The adapter's entropy.
pub struct Seed(pub Entropy);

/// A source a person adds randomness from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnSource {
    /// Camera frames; the count is frames.
    Camera,
    /// Dice rolls; the count is rolls.
    Dice,
    /// Coin flips; the count is flips.
    Coins,
    /// Cards drawn; the count is cards.
    Cards,
    /// Pointer moves and keys typed; the count is events.
    PointerKeys,
}

/// A lock puts the source back on the first one listed.
impl crate::AtLock for OwnSource {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> crate::Holds {
        crate::Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = OwnSource::Camera;
    }
}

/// What a person added in this session, counted as it was taken: a count says what was taken, not
/// how strong it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnCounts {
    /// The camera frames collected.
    pub camera_frames: u32,
    /// The dice rolls collected.
    pub dice_rolls: u32,
    /// The coin flips collected.
    pub coin_flips: u32,
    /// The cards drawn.
    pub cards: u32,
    /// The pointer keys collected.
    pub pointer_keys: u32,
    /// Batches taken in all.
    pub times: u32,
    /// The last batch taken: its source and its count.
    pub last: Option<(OwnSource, u32)>,
}

impl OwnCounts {
    /// Whether anything was added.
    pub fn any(&self) -> bool {
        self.times > 0
    }
}

/// A batch of the person's own randomness: what it came from, how many entries it holds and its
/// commitment, which goes into the person's accumulator. A batch of nothing adds no randomness
/// and is neither counted nor mixed.
pub struct AddOwn {
    /// Where the randomness came from.
    pub source: OwnSource,
    /// How many units of it were added.
    pub n: u32,
    /// The commitment to what was added.
    pub commitment: EntropyBytes,
}

/// What a completed hold consents to: the SHA-256 of a file the person held to save as it is
/// (F129, "Hold to save without encryption"). Made only from a [`HoldDone`], which the runtime gives
/// a feature only while it handles the press of a hold held to its end (`Ctx::hold`): no code path
/// has one without that press. A file that is not a public file ([`PublicFile`]) enters the
/// Outbox only with a consent that holds its digest, and the mark that keeps it across a lock
/// follows the digest, never the name. Holds only digests; neither cloned nor kept in a reply.
#[derive(Debug, PartialEq, Eq)]
pub struct Consent {
    digests: Vec<[u8; 32]>,
}

impl Consent {
    /// Costs a SHA-256 of the file. The person completed `hold` for these very bytes: one hold
    /// consents to each file of the act it completes, one consent a file.
    pub fn held(c: &Compute, hold: &HoldDone, file: &[u8]) -> Consent {
        let _ = hold;
        Consent {
            digests: vec![sha256_whole(c, file)],
        }
    }

    /// Whether a hold was completed for the file of this digest.
    #[must_use]
    pub fn covers(&self, digest: &[u8; 32]) -> bool {
        self.digests.contains(digest)
    }
}

/// A public file put in the Outbox, said by what it is (05 R21a): it crosses a lock with no hold.
/// The session admits it only when its bytes are what it says (a PSBT reads as a PSBT, a sealed
/// file as a sealed one) and never read as a secret; text or a file Faraday does not read is no
/// public file, so a file of a format the session cannot tell is refused without a hold.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum PublicFile {
    /// A PSBT, signed or not.
    Psbt,
    /// A finished transaction, as hex.
    Transaction,
    /// A signed message: the message, its address and its signature.
    SignedMessage,
    /// A wallet's public files: its descriptor, its record, its wallet file for another app, its
    /// share: a file the reader reads as a wallet or a share and nothing else, or Bitcoin Core's
    /// import file byte for byte as Faraday writes it.
    Wallet,
    /// An account key of a wallet (`[fingerprint/path]xpub`), or its signed BIP 129 key record: a
    /// file the reader reads as a public key and nothing else.
    AccountKey,
    /// The text of a wallet's printed sheet (`faraday-sheet 1`: its backup sheet or a share's);
    /// the session checks the text for a secret and puts the sheet's PDF it makes from it, so a
    /// PDF goes out only as one made from text found clean.
    Sheet,
    /// A PGP public key or a detached signature, armored.
    Gpg,
    /// Secure Boot's enrolment files: a certificate, signature lists of certificates, or a
    /// signed update of them, each read whole.
    Enrolment,
    /// An EFI image, signed over all its bytes by a certificate it carries.
    EfiImage,
    /// A file sealed by a passphrase: a vault, a KeePass database, a Krux code's `.kef` file.
    Sealed,
    /// The picture of a public code (a descriptor's, a node id's, a silent payments address's or
    /// an encrypted code's), as PNG: every code read from it is a public one.
    Picture,
}

/// What lets a file into the Outbox (05 R21a): the person's hold for these very bytes, or what
/// the file is when it is public. There is no third way: a put says one or is not made.
#[derive(Debug, PartialEq, Eq)]
pub enum Admit {
    /// The person held the button for this file (F129); it is kept marked as a secret and crosses
    /// every lock until it is written.
    Held(Consent),
    /// A public file of this kind.
    Public(PublicFile),
}

/// The session owner's hold on the files a lock carries (05 §7.3, R21). The runtime calls these on
/// the root's session owner alone, in place of `Feature::start` and `Feature::carry`; no other
/// part is ever given the [`CarriedFiles`]. The defaults carry no file.
pub trait FilesOwner: crate::feature::Feature {
    /// `start`, with the files the last build carried.
    fn start_with_files(
        carried: &mut crate::lock::Carried,
        files: crate::lock::CarriedFiles,
        cx: &crate::cx::Ctx<'_>,
    ) -> (Self::State, crate::effects::Effects<Self::Msg, Self::Out>) {
        drop(files);
        Self::start(carried, cx)
    }

    /// `carry`, with the files this build leaves the next.
    fn carry_with_files(
        state: &mut Self::State,
        into: &mut crate::lock::Carried,
        files: &mut crate::lock::CarriedFiles,
    ) {
        let _ = files;
        Self::carry(state, into);
    }
}

/// A file put in the Outbox. `admit` is the person's hold ([`Consent`]) or what the public file is
/// ([`PublicFile`]); a put whose bytes are neither is refused (`Refusal::SecretNotHeld`). A held
/// one is kept in `FileView::secret`.
pub struct PutOutbox {
    /// The name of the file.
    pub name: Text,
    /// The bytes of the file.
    pub bytes: Bytes,
    /// What lets it in.
    pub admit: Admit,
}

/// A file put in the Outbox beside one of its name and never over it: the owner picks the first
/// free name (`name`, `stem-2.ext`, `stem-3.ext`, letters of either case alike) in the same
/// change that puts the file. The same file already waiting under `name` is left as it is. For
/// the file's own earlier pass, which should be replaced, `PutOutbox` is the call. `admit` is
/// as in [`PutOutbox`].
pub struct PutOutboxBeside {
    /// The name of the file.
    pub name: Text,
    /// The bytes of the file.
    pub bytes: Bytes,
    /// What lets it in.
    pub admit: Admit,
}

/// A file put in the Outbox over its own earlier copy and over nothing else (`main`'s seal over
/// an earlier copy of the same vault, ca8d2fddb): the file of its name (in letters of either case)
/// is replaced only when its whole SHA-256 is one of `copies`; otherwise the file goes under the
/// first name free in the Outbox and in the Inbox (`name`, `stem-2.ext`, `stem-3.ext`, letters of
/// either case alike), or held by one of `copies` there, found and taken in the same change. The
/// replaced file goes in the same change as the new one comes, so a refused put leaves it as it
/// was. `admit` is as in [`PutOutbox`].
pub struct PutOutboxOver {
    /// The name of the file.
    pub name: Text,
    /// The bytes of the file.
    pub bytes: Bytes,
    /// What lets it in.
    pub admit: Admit,
    /// The SHA-256 of each earlier copy of this file the put may replace.
    pub copies: Vec<[u8; 32]>,
}

/// A pair of files that share a stem (a code's picture and its `.kef` file, a PSBT and its signed
/// copy) put in the Outbox beside any other and never over it, under one suffix: the first of
/// none, `-2`, `-3`, ... at which each name is free in the Outbox and in Files, or held by a file of
/// the same bytes (`main`'s `put_outbox_pair_beside_files`). Both files are put or neither is.
/// The picture is a public code's ([`PublicFile::Picture`]); `admit` is the file's, as in
/// [`PutOutbox`].
pub struct PutOutboxPairBeside {
    /// The picture file, if one is placed.
    pub png: Option<(Text, Bytes)>,
    /// The file and its name.
    pub file: (Text, Bytes),
    /// What lets the file in.
    pub admit: Admit,
}

/// The pictures of one public text too long for one code, a part of the text on each (`main`'s
/// labelled parts of a wallet's descriptor), put in the Outbox together, a namesake of each
/// replaced as [`PutOutbox`] does. One part says nothing of the text, so the parts are read
/// together: the joined text is let in as a single picture's code is ([`PublicFile::Picture`]),
/// and every picture is put or none is.
pub struct PutOutboxParts {
    /// Each picture's name and bytes, in the order of the parts.
    pub files: Vec<(Text, Bytes)>,
}

/// Where a pair put beside placed its files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedPair {
    /// The picture's placement, if any.
    pub png: Option<Placed>,
    /// The file's placement.
    pub file: Placed,
}

/// Where a put beside placed its file: the handle and the name it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// The handle of the file placed.
    pub file: FileId,
    /// The name it was placed under.
    pub name: Text,
}

/// A file that came from a stick or a scan, put in the Inbox. The owner reads what it is
/// (`main`'s `put_item`): a vault its own header does not read is an ordinary file, and a file
/// that reads as a secret is held as one and dropped at a lock. The same file read again (a
/// name of either case and the same bytes) is not listed twice; a different file under a name
/// the Inbox has is kept under the first free `stem-2.ext`, and the answer says so (`main`'s fix
/// of a differing same-named file).
pub struct PutInbox {
    /// The name of the file.
    pub name: Text,
    /// The bytes of the file.
    pub bytes: Bytes,
    /// A scan read it: hex digits alone are then plain text, never a key's line, as they may as
    /// well be a transaction id or a file's hash (`docs/SCANNING.md` §4.2).
    pub scanned: bool,
}

/// Where an arrival went: its handle, the name it has and what the Inbox did with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrived {
    /// The handle of the file.
    pub file: FileId,
    /// The name it was given.
    pub name: Text,
    /// How the file arrived.
    pub how: Arrival,
}

/// What the Inbox did with a file that came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    /// A new file under the name it came with.
    Listed,
    /// The same file was listed already: nothing changed.
    Already,
    /// A different file has the name: this one is kept under another.
    Renamed,
}

/// Takes a file out of the Inbox or Outbox.
pub struct TakeFile(pub FileId);

/// A read of a held file's bytes, Inbox or Outbox, by its handle: the file stays and nothing
/// says `FileGone`. The bytes come in a wiping buffer of their own, answered to the ticket that
/// asked. Today `TakeFile` answers the same; this one keeps meaning "read" if `TakeFile` is
/// made a real take.
pub struct ReadFile(pub FileId);

/// What a held file is to Check a timestamp (`Read::timestamp_file`). A proof and a raw header are
/// binary, so the session holds them as secrets; these facts say what a card may offer without
/// the asker seeing a byte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimestampFile {
    /// The file starts as an OpenTimestamps proof does, and how the rest of it reads.
    pub proof: Option<ProofFile>,
    /// The file is a block header: its 80 bytes or their hex and, where the file is held as a
    /// secret, a binary file that is a header the mode's network takes, whose hash meets its own
    /// target.
    pub header: bool,
    /// The file is held as a secret, is of kind `Other`, reads as no text and gave no code. It was
    /// not searched for a secret, so one may be in it: it may be compared with a digest
    /// (`HeldIsDigest`), never read.
    pub compared: bool,
}

/// How a file that starts as a proof does reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProofFile {
    /// The whole file is a proof.
    Whole,
    /// The file is no proof, for this reason.
    Broken(faraday_ots::Error),
}

/// A read of a held proof's or block header's bytes, by its handle: given only for a file that
/// `Read::timestamp_file` says is a whole proof or a header, and refused for any other. The file
/// stays, and the bytes come in a buffer of their own.
pub struct ReadTimestamp(pub FileId);

/// What a held file is to a public SHA-256 (`HeldIsDigest`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum HeldDigest {
    /// The file's text is the digest in hex: 64 hex digits of either case with white space
    /// around them as a text file has.
    Text,
    /// The whole file's SHA-256 is the digest.
    Whole,
    /// Neither.
    Neither,
    /// The file is not held.
    Gone,
}

/// The hash a proof names for the file it stands for (`HeldIsDigest`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum HeldHash {
    /// SHA-256.
    Sha256,
    /// SHA-1.
    Sha1,
    /// RIPEMD-160.
    Ripemd160,
}

/// What a held file, Inbox or Outbox, is to `digest`, a public hash of `kind` such as a proof's:
/// its text, its whole-file hash, neither, or the file is not held (`main` hashed the whole file
/// first, then read it as hex text; the text counts under SHA-256 only, as it did). No byte of
/// the file comes out, so a file the session holds as a secret (a key line of 64 hex digits) can
/// be compared without being read by the asker. A digest of the wrong length for `kind` is
/// neither. A file over 3 MiB is hashed as the session's job and answered when it ends; the
/// answer carries the change's id, so the asker drops one that comes late.
pub struct HeldIsDigest {
    /// The file held.
    pub file: FileId,
    /// The hash the digest is of.
    pub kind: HeldHash,
    /// The digest bytes.
    pub digest: Vec<u8>,
}

/// Takes a file out of the session.
pub struct RemoveFile(pub FileId);

/// Takes a file out of the session.
pub struct RenameFile {
    /// The file to rename.
    pub file: FileId,
    /// Its new name.
    pub name: Text,
}

/// Moves a file of the Outbox to Files, over a file of its name there: a backup that is done wrote it
/// to every stick of its plan. It keeps its id and its secret mark, so a lock drops a secret one.
pub struct ToFiles(pub FileId);

/// Marks a file as written out.
pub struct MarkWritten {
    /// The file written out.
    pub file: FileId,
    /// The SHA-256 of what was written.
    pub sha: Sha256,
}

/// A key and its copy written.
pub struct Hold(pub KeyId);

/// Releases a held key: a copy of it is written. The key of its words alone, which that copy
/// covers, is released with it; another passphrase of them is not.
pub struct Release(pub KeyId);

/// The holds of these keys are a wallet's backup flow's until it releases them: the vaults it
/// seals from here say the backup is done, and the keys sign nothing until the last stick is
/// written. One of them whose copy is written already is held no more by it, and the open vaults
/// say its backup is done too.
pub struct HoldToFlow(pub Vec<KeyId>);

/// Every stick of a wallet's backup is written: the holds a backup flow keeps ([`HoldToFlow`]) of
/// the keys with these fingerprints end though the keys are not in the session, so that each signs
/// when it is typed in again. A key's own hold, one no flow keeps, stays.
pub struct ReleaseAway(pub Vec<Fingerprint>);

/// Read an LND aezeed as Convert's source: the 24 words as typed (separated by spaces) and the
/// aezeed's passphrase, both moved in and wiped as the job ends. The owner reads the words, runs
/// the stretch as a job and holds the result as the source, never as a key
/// (`Keys::aezeed_hold`), the fingerprint of whose seed is the answer. A newer read, a
/// [`StopAezeed`], a moving session and a lock answer the one out [`AezeedRefusal::Stopped`] and
/// its late result is dropped.
pub struct ReadAezeed {
    /// The words of the aezeed.
    pub words: SecretText,
    /// The passphrase the aezeed is encrypted with.
    pub passphrase: SecretText,
}

/// Stops the aezeed read out, if any, and answers it `Stopped` at once.
pub struct StopAezeed;

/// Drops the aezeed held as the source, and any read out.
pub struct ForgetAezeed;

/// Why a [`ReadAezeed`] held nothing.
pub enum AezeedRefusal {
    /// The words are not 24 (their number is told).
    Count(usize),
    /// The word at this place (from 1) is not on the list.
    NotInList(usize),
    /// A moving session takes no read.
    Moving,
    /// Stopped by a stop, a newer read or a lock.
    Stopped,
    /// The keys' own refusal, worded: a stick attached, not an aezeed, a published sample node,
    /// a node that is a wallet's.
    Refused(Text),
}

/// Hold one more typed share of a SLIP-39 set as Convert's source: the share as typed (any
/// case and spacing), moved in. The owner holds it with the shares held before
/// (`Keys::slip39_set_hold`) and never as a key; the facts of the set held (identifier, groups,
/// thresholds, the members typed, whether it recovers) are read from the keys' view. A share
/// refused leaves what was held as it was. An aezeed held as the source is dropped.
pub struct HoldShare {
    /// The share to hold.
    pub share: SecretText,
}

/// Drops the SLIP-39 set held as the source.
pub struct ForgetSet;

/// Why a [`HoldShare`] held nothing.
pub enum ShareRefusal {
    /// A moving session takes no share.
    Moving,
    /// The refusal, worded as `main` worded it: a stick attached, Practice, a published sample's
    /// set on Mainnet, a share that does not parse or is of another set, a duplicate member, a
    /// bad checksum, or the self-test not yet passed.
    Refused(Text),
}

/// Load key record `record` of open vault `vault` into the session as a key, with the passphrase
/// the record stores, as the vault's own Load does (Convert's vault key as its source). `fingerprint`
/// is the one the record showed when it was chosen: a key of another fingerprint is not loaded. The
/// vault stays open and unchanged. The owner builds the job over the vault's record (A35) and adds
/// the key as `AddLoaded` does, so the keys' own refusals stand (a stick, Practice, the network, a
/// key already held); the answer is the key's fingerprint. A moving session and a lock answer the
/// one out [`VaultKeyRefusal::Stopped`] and its late result is dropped.
pub struct LoadVaultKey {
    /// The vault the key is in.
    pub vault: faraday_keys::vault::VaultId,
    /// The record's position in the vault.
    pub record: usize,
    /// The fingerprint of the key.
    pub fingerprint: Fingerprint,
    /// The session wallet the key is loaded for: a key that is not this wallet's, at the wallet's
    /// own path, is not loaded. `None` where any key is taken.
    pub wallet: Option<WalletId>,
}

/// Why a [`LoadVaultKey`] loaded nothing.
pub enum VaultKeyRefusal {
    /// A moving session takes no key.
    Moving,
    /// A lock came first.
    Stopped,
    /// The vault is not open, the record is not a key with words or a seed, it is a key of
    /// another fingerprint than the one chosen, or it is not a key of the wallet it was for.
    Gone,
    /// The self-test has not passed: a vault's keys load once it has.
    SelfTest,
    /// The keys' own refusal: a stick attached, Practice, another network, a key already held.
    Keys(Refusal),
}

/// Record the set Convert made of a held key's seed on that key, once the set is saved (a Seed
/// XOR set, a SLIP-39 set, or the SLIP-39 set Rotate made of the one typed in): public facts
/// only, never a part or a share. The key is the one with fingerprint `key` (the first held, as
/// `main`'s record found it). A key keeps one set of a kind: the first stays, and a second is
/// refused, except a rotated set, which replaces the recorded set it rotated
/// (`docs/decisions/F293.md`).
pub struct RecordSet {
    /// The master fingerprint of the key the set is recorded for.
    pub key: Fingerprint,
    /// The set that was made.
    pub made: SetMade,
}

/// The public facts of a whole set Convert made (`faraday-convert`'s `facts_of` works them out).
pub enum SetMade {
    /// A Seed XOR set: each part's master fingerprint.
    Xor(faraday_vault::xor::XorFacts),
    /// A SLIP-39 set: identifier, exponent, thresholds, and each group's size and members made.
    Slip39(faraday_vault::slip39::Slip39Facts),
    /// A SLIP-39 set Rotate made of the set typed in (`old`): it replaces the facts of the held
    /// key whose recorded set is that set. The key named in [`RecordSet`] is not used.
    Slip39Rotated {
        /// The facts of the set that was typed in.
        old: Box<faraday_keys::slip39_set::SetFacts>,
        /// The facts of the set that Rotate made.
        new: faraday_vault::slip39::Slip39Facts,
    },
}

/// Keep with a held key the strings of its codex32 set that were typed back or made here
/// (`docs/CODEX32.md` §9.5), so that a vault or a stick can take one (`main`'s `c32_keep_held`).
/// Each is proved again to be of the key, and one that is not is not kept; one that differs from
/// what the key keeps in its place keeps them all out. `set` is the plan's: it
/// becomes what the key says of its set where the key knew none or another, once a string of it is
/// proved.
pub struct KeepStrings {
    /// The master fingerprint of the key.
    pub key: Fingerprint,
    /// The set the strings are of: public facts.
    pub set: faraday_vault::codex32::SetFacts,
    /// The strings, moved in.
    pub strings: Vec<SecretText>,
}

/// What became of the strings of a [`KeepStrings`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StringsKept {
    /// The key keeps them, or those of them that were proved.
    Kept,
    /// None was proved, or no such key is here.
    Nothing,
    /// One differs from the string of its place the key keeps: nothing was kept or replaced.
    Differs,
}

/// The one codex32 string a backup's round after its lock takes for a vault and does not find: what
/// tells it, from the plan the flow keeps (`main`'s `plan::codex32::Wanted`). Public facts.
#[derive(Public, PartialEq, Eq)]
pub struct WantedString {
    /// The master fingerprint of the key it is of.
    pub key: Fingerprint,
    /// How many strings rebuild the seed.
    pub threshold: u8,
    /// The set's identifier, four characters in lower case.
    pub identifier: Text,
    /// Each string's length in characters.
    pub length: u8,
    /// How many strings of the set exist whose index is not known.
    pub unknown: u8,
    /// The share indices of the plan's strings, each a character in lower case.
    pub indices: Vec<u8>,
    /// The share index of the one wanted.
    pub index: u8,
}

impl WantedString {
    /// The set, as a key keeps it.
    #[must_use]
    pub fn set(&self) -> faraday_vault::codex32::SetFacts {
        let made = faraday_vault::codex32::State::Made;
        faraday_vault::codex32::SetFacts {
            threshold: self.threshold,
            identifier: <[u8; 4]>::try_from(self.identifier.as_bytes()).unwrap_or_default(),
            length: self.length,
            unknown: self.unknown,
            strings: self.indices.iter().map(|&i| (i, made)).collect(),
        }
    }

    /// The share's letter, as shown.
    #[must_use]
    pub fn letter(&self) -> Text {
        Text::from_char(char::from(self.index.to_ascii_uppercase())) // public text: a string's letter
    }
}

/// Keep with a held key the one codex32 string typed from its copy for a backup's round after the
/// lock (`docs/CODEX32.md` §9.5; `main`'s `c32_round_take`): proved to be of the key with those typed
/// after it, the strings the key keeps and the open vaults', and kept only then. The plan's set
/// becomes what the key says of its set where it knew none or another. One not kept changes nothing.
pub struct TakeString {
    /// The string asked for.
    pub wanted: WantedString,
    /// The string typed, then those of its set typed after it to prove it, moved in.
    pub strings: Vec<SecretText>,
}

/// What became of the string of a [`TakeString`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StringTaken {
    /// The key keeps it.
    Kept,
    /// It is of another seed.
    OtherSeed,
    /// It cannot be told: too few strings of the set are here, or the key keeps another in its
    /// place.
    Unproved,
    /// The key is not here.
    NoKey,
}

/// Why a [`RecordSet`] recorded nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordRefusal {
    /// A moving session records nothing.
    Moving,
    /// No key with that fingerprint is held (a lock or a removal came first), or, for a rotated
    /// set, no held key records the set rotated.
    NotHeld,
    /// The key has a set of that kind recorded already.
    Kept,
    /// The facts are more than the vault's layout can hold.
    Unsound,
    /// A rotated set that kept its identifier: its new shares would combine with the old, and a
    /// plan would read both as one set.
    SameIdentifier,
}

/// What the session is asked to change.
pub enum Change {
    /// Takes a key in.
    AddKey(AddKey),
    /// Takes in a key found in the Inbox.
    AddFound(AddFound),
    /// Takes in a key made from another.
    AddChild(AddChild),
    /// Keeps a checked key.
    KeepCheck(KeepCheck),
    /// Takes a key out.
    RemoveKey(RemoveKey),
    /// Takes every key out.
    RemoveAll(RemoveAll),
    /// Adds a wallet to the session.
    AddWallet(AddWallet),
    /// Confirms a wallet the session was shown.
    ConfirmWallet(ConfirmWallet),
    /// Adds a kept wallet.
    AddKept(AddKept),
    /// Adds a wallet the Inbox described.
    AddLoaded(AddLoaded),
    /// Takes a wallet out.
    RemoveWallet(RemoveWallet),
    /// Gives a wallet a new name.
    RenameWallet(RenameWallet),
    /// Marks a wallet checked.
    MarkChecked(MarkChecked),
    /// Sets the person's ticks of a wallet's keys.
    TickKeys(TickKeys),
    /// Checks a passphrase against a key.
    CheckPassphrase(CheckPassphrase),
    /// Compares a seed.
    Compare(Compare),
    /// Applies a passphrase to a key.
    WithPassphrase(WithPassphrase),
    /// Opens an envelope.
    OpenKef(OpenKef),
    /// Opens an envelope made from a key and compares it with the key's seed.
    CheckKef(CheckKef),
    /// Seals an envelope.
    SealKef(SealKef),
    /// Stops the envelope work.
    StopKef(StopKef),
    /// Times the envelope work.
    KefTime(KefTime),
    /// Searches for an address.
    Search(Search),
    /// Stops the address search running.
    StopSearch(StopSearch),
    /// Follows a network.
    Follow(Follow),
    /// Signs a PSBT.
    Sign(Sign),
    /// Signs a message with a key or a wallet's address.
    SignMessage(SignMessage),
    /// Draws random bytes.
    Draw(Draw),
    /// Draws This device's bytes for New key.
    DrawDevice(DrawDevice),
    /// Seeds the session's answers.
    Seed(Seed),
    /// Adds the person's own randomness.
    AddOwn(AddOwn),
    /// Puts a file in the Outbox.
    PutOutbox(PutOutbox),
    /// Puts a file in the Outbox beside another.
    PutOutboxBeside(PutOutboxBeside),
    /// Puts a file in the Outbox over its own earlier copy only.
    PutOutboxOver(PutOutboxOver),
    /// Puts a pair of files in the Outbox beside another.
    PutOutboxPairBeside(PutOutboxPairBeside),
    /// Puts the pictures of one public text's parts in the Outbox, all or none.
    PutOutboxParts(PutOutboxParts),
    /// Puts a file in the Inbox.
    PutInbox(PutInbox),
    /// Takes a file's bytes and removes it.
    TakeFile(TakeFile),
    /// Reads a file's bytes.
    ReadFile(ReadFile),
    /// Reads a held proof's or block header's bytes.
    ReadTimestamp(ReadTimestamp),
    /// Checks whether a held file is a digest.
    HeldIsDigest(HeldIsDigest),
    /// Takes a file out of the session.
    RemoveFile(RemoveFile),
    /// Gives a file a new name.
    RenameFile(RenameFile),
    /// Marks a file as written.
    MarkWritten(MarkWritten),
    /// Moves a written file to Files.
    ToFiles(ToFiles),
    /// Holds a key.
    Hold(Hold),
    /// Releases a key.
    Release(Release),
    /// Moves the holds of keys to a backup flow.
    HoldToFlow(HoldToFlow),
    /// Releases keys a backup flow kept that are not here.
    ReleaseAway(ReleaseAway),
    /// Decrypts an aezeed from its words and passphrase.
    ReadAezeed(ReadAezeed),
    /// Stops reading the aezeed.
    StopAezeed(StopAezeed),
    /// Forgets the aezeed read.
    ForgetAezeed(ForgetAezeed),
    /// Holds one share of a split key.
    HoldShare(HoldShare),
    /// Forgets the set of shares.
    ForgetSet(ForgetSet),
    /// Keeps a published key.
    KeepPublished(KeepPublished),
    /// Loads a key from a vault.
    LoadVaultKey(LoadVaultKey),
    /// Records the set that was made.
    RecordSet(RecordSet),
    /// Keeps strings of a key's codex32 set with the key.
    KeepStrings(KeepStrings),
    /// Keep the one string a backup's round asks for with its key.
    TakeString(TakeString),
    /// Reads a Lightning node from an aezeed or an `hsm_secret` file.
    ReadNode(ReadNode),
}

/// The answers to the session's changes.
#[expect(
    clippy::large_enum_variant,
    reason = "the kernel's enums carry the domain's real types, which differ in size; a value is moved once"
)]
pub enum Done {
    /// A key was added or refused.
    AddKey(Result<KeyId, Refusal>),
    /// A found key was added or refused.
    AddFound(Result<KeyId, Refusal>),
    /// A child key was added or refused.
    AddChild(Result<KeyId, Refusal>),
    /// A key was kept or not.
    KeepCheck(Result<KeyId, NotKept>),
    /// A key was removed or refused.
    RemoveKey(Result<(), Refusal>),
    /// Every key was removed or refused.
    RemoveAll(Result<(), Refusal>),
    /// A wallet was added or refused.
    AddWallet(Result<WalletId, AddRefusal>),
    /// A wallet was confirmed or refused.
    ConfirmWallet(Result<WalletId, Refusal>),
    /// A kept wallet was added or refused.
    AddKept(Result<WalletId, Refusal>),
    /// A loaded wallet was added or refused.
    AddLoaded(Result<Loaded, Refusal>),
    /// A wallet was removed or refused.
    RemoveWallet(Result<(), Refusal>),
    /// A wallet was renamed or refused.
    RenameWallet(Result<(), Refusal>),
    /// A wallet was marked checked or refused.
    MarkChecked(Result<(), Refusal>),
    /// The ticks were set.
    TickKeys(()),
    /// Whether the passphrase matches the key.
    CheckPassphrase(PassCheck),
    /// The outcome of the comparison.
    Compare(Comparison),
    /// The passphrased key, or why not.
    WithPassphrase(Result<PassphrasedKey, Refusal>),
    /// The envelope was opened or failed.
    OpenKef(Result<KefOpened, OpenFailure>),
    /// Whether the envelope opened to the key's seed, or why it did not open.
    CheckKef(Result<bool, OpenFailure>),
    /// The sealed bytes, or why not.
    SealKef(Result<Vec<u8>, SealFailure>),
    /// The envelope work stopped.
    StopKef(()),
    /// The time the work took, if known.
    KefTime(Option<u64>),
    /// The outcome of the search.
    Search(Searched),
    /// The search stopped.
    StopSearch(()),
    /// The network was followed or refused.
    Follow(Result<Followed, Refusal>),
    /// What was signed, or why not.
    Sign(Result<Signed, NotSigned>),
    /// The signed message, or why not.
    SignMessage(Result<faraday_psbt::message::Signed, MessageRefusal>),
    /// The random bytes, or why there are none.
    Draw(Result<Bytes, NoRandomness>),
    /// The session was seeded.
    Seed(()),
    /// The randomness was added.
    AddOwn(()),
    /// The file was put in the Outbox or refused.
    PutOutbox(Result<FileId, Refusal>),
    /// The file was placed or refused.
    PutOutboxBeside(Result<Placed, Refusal>),
    /// The file was placed, over its earlier copy or beside, or refused.
    PutOutboxOver(Result<Placed, Refusal>),
    /// The pair was placed or refused.
    PutOutboxPairBeside(Result<PlacedPair, Refusal>),
    /// The answer to [`PutOutboxParts`]: the files, in the order of the parts.
    PutOutboxParts(Result<Vec<FileId>, Refusal>),
    /// The file arrived or was refused.
    PutInbox(Result<Arrived, Refusal>),
    /// The file's bytes, or why not.
    TakeFile(Result<Bytes, Refusal>),
    /// The file's bytes, or why not.
    ReadFile(Result<Bytes, Refusal>),
    /// The proof's or the header's bytes, or why not.
    ReadTimestamp(Result<Bytes, Refusal>),
    /// What the held file's digest says.
    HeldIsDigest(HeldDigest),
    /// The file was removed or refused.
    RemoveFile(Result<(), Refusal>),
    /// The file was renamed or refused.
    RenameFile(Result<(), Refusal>),
    /// The file was marked written or refused.
    MarkWritten(Result<(), Refusal>),
    /// The answer to [`Change::ToFiles`].
    ToFiles(Result<(), Refusal>),
    /// The key was held.
    Hold(()),
    /// The key was released.
    Release(()),
    /// The holds are the flow's.
    HoldToFlow(()),
    /// The holds the flow kept are ended.
    ReleaseAway(()),
    /// The fingerprint of the aezeed's key, or why not.
    ReadAezeed(Result<Fingerprint, AezeedRefusal>),
    /// The aezeed read stopped.
    StopAezeed(()),
    /// The aezeed was forgotten.
    ForgetAezeed(()),
    /// The share was held or refused.
    HoldShare(Result<(), ShareRefusal>),
    /// The set was forgotten.
    ForgetSet(()),
    /// The published key was kept.
    KeepPublished(()),
    /// The fingerprint of the vault's key, or why not.
    LoadVaultKey(Result<Fingerprint, VaultKeyRefusal>),
    /// The set was recorded or refused.
    RecordSet(Result<(), RecordRefusal>),
    /// How a [`KeepStrings`] ended.
    KeepStrings(StringsKept),
    /// How a [`TakeString`] ended.
    TakeString(StringTaken),
    /// The node read, or why none was.
    ReadNode(Result<faraday_keys::lightning::Node, NodeRefusal>),
}

change!(Session, AddKey => Result<KeyId, Refusal>, Err(Refusal::Unfinished));
change!(Session, AddFound => Result<KeyId, Refusal>, Err(Refusal::Unfinished));
change!(Session, AddChild => Result<KeyId, Refusal>, Err(Refusal::Unfinished));
change!(Session, KeepCheck => Result<KeyId, NotKept>, Err(NotKept { why: Refusal::Unfinished, check: None }));
change!(Session, RemoveKey => Result<(), Refusal>, Err(Refusal::Unfinished));
change!(Session, KeepPublished => (), ());
change!(Session, RemoveAll => Result<(), Refusal>, Err(Refusal::Unfinished));
change!(Session, AddWallet => Result<WalletId, AddRefusal>, Err(AddRefusal::Refused(Refusal::Unfinished)));
change!(Session, ConfirmWallet => Result<WalletId, Refusal>, Err(Refusal::Unfinished));
change!(Session, AddKept => Result<WalletId, Refusal>, Err(Refusal::Unfinished));
change!(Session, AddLoaded => Result<Loaded, Refusal>, Err(Refusal::Unfinished));
change!(Session, RemoveWallet => Result<(), Refusal>, Err(Refusal::Unfinished));
change!(Session, RenameWallet => Result<(), Refusal>, Err(Refusal::Unfinished));
change!(Session, MarkChecked => Result<(), Refusal>, Err(Refusal::Unfinished));
change!(Session, TickKeys => (), ());
change!(Session, CheckPassphrase => PassCheck, PassCheck::Stopped);
change!(Session, Compare => Comparison, Comparison::of(Err(Refusal::Unfinished)));
change!(Session, WithPassphrase => Result<PassphrasedKey, Refusal>, Err(Refusal::Unfinished));
change!(Session, OpenKef => Result<KefOpened, OpenFailure>, Err(OpenFailure::Stopped));
change!(Session, CheckKef => Result<bool, OpenFailure>, Err(OpenFailure::Stopped));
change!(Session, SealKef => Result<Vec<u8>, SealFailure>, Err(SealFailure::Stopped));
change!(Session, StopKef => (), ());
change!(Session, KefTime => Option<u64>, None);
change!(Session, Search => Searched, Searched::Stopped);
change!(Session, StopSearch => (), ());
change!(Session, Follow => Result<Followed, Refusal>, Err(Refusal::Unfinished));
change!(Session, Sign => Result<Signed, NotSigned>, Err(NotSigned {
    why: SignRefusal::Keys(Refusal::SigningUnavailable),
    round: None,
}));
change!(Session, SignMessage => Result<faraday_psbt::message::Signed, MessageRefusal>, Err(MessageRefusal::Gone));
change!(Session, Draw => Result<Bytes, NoRandomness>, Err(NoRandomness::System));
change!(Session, Seed => (), ());
change!(Session, AddOwn => (), ());
change!(Session, PutOutbox => Result<FileId, Refusal>, Err(Refusal::Unfinished));
change!(Session, PutOutboxBeside => Result<Placed, Refusal>, Err(Refusal::Unfinished));
change!(Session, PutOutboxOver => Result<Placed, Refusal>, Err(Refusal::Unfinished));
change!(Session, PutOutboxParts => Result<Vec<FileId>, Refusal>, Err(Refusal::Unfinished));
change!(Session, PutOutboxPairBeside => Result<PlacedPair, Refusal>, Err(Refusal::Unfinished));
change!(Session, PutInbox => Result<Arrived, Refusal>, Err(Refusal::Unfinished));
change!(Session, TakeFile => Result<Bytes, Refusal>, Err(Refusal::Unfinished));
change!(Session, ReadFile => Result<Bytes, Refusal>, Err(Refusal::Unfinished));
change!(Session, ReadTimestamp => Result<Bytes, Refusal>, Err(Refusal::Unfinished));
change!(Session, HeldIsDigest => HeldDigest, HeldDigest::Gone);
change!(Session, RemoveFile => Result<(), Refusal>, Err(Refusal::Unfinished));
change!(Session, RenameFile => Result<(), Refusal>, Err(Refusal::Unfinished));
change!(Session, ToFiles => Result<(), Refusal>, Err(Refusal::Unfinished));
change!(Session, MarkWritten => Result<(), Refusal>, Err(Refusal::Unfinished));
change!(Session, Hold => (), ());
change!(Session, Release => (), ());
change!(Session, HoldToFlow => (), ());
change!(Session, ReleaseAway => (), ());
change!(Session, ReadAezeed => Result<Fingerprint, AezeedRefusal>, Err(AezeedRefusal::Stopped));
change!(Session, StopAezeed => (), ());
change!(Session, ForgetAezeed => (), ());
change!(Session, HoldShare => Result<(), ShareRefusal>, Err(ShareRefusal::Moving));
change!(Session, ForgetSet => (), ());
change!(Session, LoadVaultKey => Result<Fingerprint, VaultKeyRefusal>, Err(VaultKeyRefusal::Stopped));
change!(Session, RecordSet => Result<(), RecordRefusal>, Err(RecordRefusal::Moving));
change!(Session, KeepStrings => StringsKept, StringsKept::Nothing);
change!(Session, TakeString => StringTaken, StringTaken::Unproved);
change!(Session, ReadNode => Result<faraday_keys::lightning::Node, NodeRefusal>, Err(NodeRefusal::Stopped));

/// Read a Lightning node key from an LND aezeed or a Core Lightning `hsm_secret` file in Files,
/// for Lightning node key (`main`'s `lightning_read`). The owner builds the stretch job (A35):
/// the words and the passphrase are moved into it and wiped as it ends, and a file's bytes are
/// copied into it from the session's own files, never through the feature. The answer is the
/// node itself, which holds its private key and wipes as it drops; nothing is held by the
/// session. A newer read, a moving session and a lock answer the read out
/// [`NodeRefusal::Stopped`] and its late result is dropped.
pub struct ReadNode {
    /// Where the node comes from.
    pub from: NodeFrom,
}

/// What a [`ReadNode`] reads.
pub enum NodeFrom {
    /// LND's aezeed: the 24 words as typed and its passphrase (empty is LND's default).
    Aezeed {
        /// The words, as typed.
        words: SecretText,
        /// The passphrase.
        passphrase: SecretText,
    },
    /// A Core Lightning `hsm_secret` file the session holds, and the passphrase it is opened
    /// with. `None`: read it only if it asks for no passphrase, else answer [`NodeRefusal::Asks`].
    File {
        /// The file.
        file: FileId,
        /// The passphrase, once the file asked for one.
        passphrase: Option<SecretText>,
    },
}

/// Why a [`ReadNode`] gave no node.
pub enum NodeRefusal {
    /// The aezeed's words are not 24 (their number is told).
    Count(usize),
    /// The aezeed's word at this place (from 1) is not on the list.
    NotInList(usize),
    /// The file asks for a passphrase and none was given.
    Asks,
    /// The file is no longer held.
    Gone,
    /// A moving session takes no read.
    Moving,
    /// Stopped by a newer read or a lock.
    Stopped,
    /// Refused before any work, worded: a stick in the way of keys, a self-test not yet passed.
    Refused(Text),
    /// The aezeed's own refusal, worded: not an aezeed or a wrong passphrase, a published sample
    /// node, a node the demo does not take.
    Aezeed(Text),
    /// The file's own refusal, or the demo's.
    File(faraday_keys::hsm_node::NodeRefusal),
}

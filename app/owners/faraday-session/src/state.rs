use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{
    self, Done, FileView, HeldDigest, KeyView, MessageRefusal, NotSigned, PassCheck, SignRefusal,
    WaitingItem, WalletView,
};
use faraday_kernel::{AtLock, ChangeId, Edits, Effects, KeyId, Public, WalletId};
use faraday_keys::{Keys, Refusal};
use faraday_text::Text;

use crate::files::Files;
use crate::random::Random;
use crate::store::Store;
use crate::wallets::Wallets;
use crate::{Msg, Out};

/// A job that has not answered: which kind, by the change it answers. An id, never a value.
#[derive(Public, PartialEq, Eq)]
pub(crate) enum JobOut {
    /// A `Sign`.
    Sign(ChangeId),
    /// A `SignMessage`.
    Message(ChangeId),
    /// A `CheckPassphrase`.
    PassCheck(ChangeId),
    /// A `WithPassphrase`.
    WithPassphrase(ChangeId),
    /// A `HeldIsDigest`.
    Held(ChangeId),
}

/// What the session holds: the keys and which of them are held for their backup, the wallets and
/// the ones waiting for their sheet, the Inbox and the Outbox, and its randomness. A PSBT that
/// waits to be signed is not built (it needs the classification of `faraday-secrets`).
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) store: Store,
    #[lock(session)]
    pub(crate) random: Random,
    #[lock(session)]
    pub(crate) wallets: Wallets,
    #[lock(session)]
    pub(crate) files: Files,
    /// Whether a move was answered and its lock has not stopped: the scope restarts and takes
    /// nothing more.
    #[lock(public)]
    moving: bool,
    /// A count, never a secret.
    #[lock(public)]
    edits: Edits,
    /// The signings, passphrase checks, keys with a passphrase and compares of a held file whose
    /// job has not answered: ids only, never a value.
    #[lock(public)]
    jobs_out: Vec<JobOut>,
    /// The Krux open, seal and timed run out: ids and stop flags, never a value.
    #[lock(session)]
    pub(crate) kef: crate::kef::Kef,
    /// The vanity search out: its id and stop flag, never a value.
    #[lock(session)]
    pub(crate) search: crate::search::Searches,
    /// The `Compare` whose job has not answered: its id only, never a value; a newer one takes
    /// its place and the older job's answer is dropped.
    #[lock(public)]
    compare_job: Option<faraday_kernel::ChangeId>,
    /// The aezeed read out: its id only, never a value.
    #[lock(session)]
    pub(crate) aezeed: crate::aezeed::Aezeeds,
    /// The Lightning node read out: its id only, never a value.
    #[lock(session)]
    pub(crate) node: crate::node::Nodes,
    /// The open vaults whose marks "made on an online computer" are noted on the keys.
    #[lock(public)]
    pub(crate) online_read: Vec<faraday_keys::vault::VaultId>,
    /// The vault key loads out: ids and fingerprints, never a secret.
    #[lock(session)]
    pub(crate) vault_keys: crate::vault_key::VaultKeys,
}

impl State {
    /// An empty session on `network`.
    pub(crate) fn new(network: Network, files: Files) -> State {
        State {
            store: Store::new(network),
            random: Random::default(),
            wallets: Wallets::default(),
            files,
            moving: false,
            edits: Edits::NONE,
            jobs_out: Vec::new(),
            kef: crate::kef::Kef::default(),
            search: crate::search::Searches::default(),
            compare_job: None,
            aezeed: crate::aezeed::Aezeeds::default(),
            node: crate::node::Nodes::default(),
            online_read: Vec::new(),
            vault_keys: crate::vault_key::VaultKeys::default(),
        }
    }

    /// A job is out.
    pub(crate) fn job_out(&mut self, job: JobOut) {
        self.jobs_out.push(job);
    }

    /// The job answered: whether it was still out (a lock answers the ones it stopped).
    pub(crate) fn job_done(&mut self, job: JobOut) -> bool {
        let before = self.jobs_out.len();
        self.jobs_out.retain(|j| *j != job);
        self.jobs_out.len() != before
    }

    /// A `Compare` job is out for `id`, and no older one answers any more.
    pub(crate) fn compare_job_out(&mut self, id: faraday_kernel::ChangeId) {
        self.compare_job = Some(id);
    }

    /// Whether `id` is the compare asked last and not yet answered.
    pub(crate) fn compare_job_is(&self, id: faraday_kernel::ChangeId) -> bool {
        self.compare_job == Some(id)
    }

    /// The compare out is answered, or none is wanted.
    pub(crate) fn compare_job_done(&mut self) {
        self.compare_job = None;
    }

    /// The compare a lock stopped: it never answers, so the session answers it itself.
    pub(crate) fn compare_job_stopped(&mut self) -> Option<faraday_kernel::ChangeId> {
        self.compare_job.take()
    }

    /// Whether a move was answered and may still lock.
    pub(crate) fn moving(&self) -> bool {
        self.moving
    }

    /// A move was answered: nothing more comes in before the lock.
    pub(crate) fn move_answered(&mut self) {
        self.moving = true;
    }

    /// The move's lock stopped: the scope runs on, and things come in again.
    pub(crate) fn move_over(&mut self) {
        self.moving = false;
    }

    /// Whether the session holds nothing its restart would lose (the owner's call, 2026-11-30):
    /// no key or wallet, no file a lock drops, and nothing any of its parts holds: the person's
    /// own randomness, a wallet waiting on its sheet, a key's backup hold. A secret typed
    /// elsewhere (`Holds::typed`) does not refuse; no part of the session sets it.
    pub(crate) fn empty(&self) -> bool {
        self.store.keys().is_empty()
            && self.wallets.views().is_empty()
            && !self.files.drops()
            && !AtLock::holds(self).any()
    }

    /// The session held something different: a memo keyed by `edits` is worked out again.
    pub(crate) fn changed(&mut self) {
        self.edits = self.edits.after();
    }

    /// Costs what [`Files::refresh`] costs. The Inbox's found wallets, seeds and keys worked out
    /// again, when anything changed since `before` (the `edits` a message began at).
    pub(crate) fn refresh_found(&mut self, c: &Compute, before: Edits) {
        if self.edits != before {
            self.files
                .refresh(c, self.wallets.views(), self.store.keys());
        }
    }

    /// Costs what [`Files::refresh`] costs. The Inbox's found wallets, seeds and keys worked out
    /// now: at the start, for the files a lock carried over.
    pub(crate) fn refresh_all(&mut self, c: &Compute) {
        self.files
            .refresh(c, self.wallets.views(), self.store.keys());
    }

    /// The keys' signing contexts blinded again from the session's seed, when the seed arrives
    /// and whenever the person's randomness changes it (`docs/KEYS.md` §2).
    pub(crate) fn reblind(&mut self, c: &Compute) {
        if let Some(blind) = self.random.draw(b"faraday key blinding", b"") {
            self.store.keys_mut().reblind(c, blind.expose());
        }
    }
}

impl session::Read for State {
    fn keys(&self) -> &Keys {
        self.store.keys()
    }

    fn key(&self, id: KeyId) -> Option<KeyView<'_>> {
        self.store.view(id)
    }

    fn hold_is_stored(&self, id: KeyId) -> bool {
        self.store.hold_is_stored(id)
    }

    fn hold_of(&self, key: faraday_keys::KeyId) -> session::HoldOf {
        self.store.hold_of(key)
    }

    fn key_ids(&self) -> Vec<KeyId> {
        self.store.infos().map(|(id, _)| id).collect()
    }

    fn key_mark(&self, fp: faraday_bip::keys::Fingerprint) -> Option<session::Mark> {
        self.store.mark_of(fp)
    }

    fn published_pending(&self) -> Option<KeyId> {
        self.store.published_pending()
    }

    fn wallets(&self) -> &[WalletView] {
        self.wallets.views()
    }

    fn wallet(&self, id: WalletId) -> Option<&WalletView> {
        self.wallets.view(id)
    }

    /// The keys held for their backup; the PSBTs waiting to be signed are not built yet.
    fn waiting(&self) -> &[WaitingItem] {
        self.store.waiting()
    }

    fn inbox(&self) -> &[FileView] {
        self.files.inbox()
    }

    fn outbox(&self) -> &[FileView] {
        self.files.outbox()
    }

    fn read_from_stick(&self, id: faraday_kernel::FileId) -> bool {
        self.files.read_from_stick(id)
    }

    fn file_len(&self, id: faraday_kernel::FileId) -> Option<usize> {
        self.files.len_of(id)
    }

    fn file_sha(&self, id: faraday_kernel::FileId) -> Option<[u8; 32]> {
        self.files.file_sha(id)
    }

    fn psbt_seen(&self, id: faraday_kernel::FileId) -> Option<&faraday_psbt::verify::PsbtSeen> {
        self.files.psbt_seen(id)
    }

    fn file_keys(&self, id: faraday_kernel::FileId) -> Option<usize> {
        self.files.keys_of(id)
    }

    fn timestamp_file(&self, id: faraday_kernel::FileId) -> session::TimestampFile {
        self.files.timestamp_file(id)
    }

    fn found(&self) -> &session::Found {
        self.files.found()
    }

    fn vault_files(&self) -> &session::VaultFiles {
        self.files.vault_files()
    }

    fn outbox_free_name(&self, name: &str) -> Text {
        self.files.outbox_free_name(name)
    }

    fn seeded(&self) -> bool {
        self.random.seeded()
    }

    fn gives_none(&self) -> bool {
        self.random.none_said()
    }

    fn answers(&self) -> usize {
        self.random.ready()
    }

    fn own_counts(&self) -> session::OwnCounts {
        self.random.own_counts()
    }

    fn edits(&self) -> Edits {
        self.edits
    }
}

/// A lock stopped at the seal: the jobs it dropped never answer (05 §7.2), so each is answered here
/// as one the lock stopped, and the part that asked ends its wait. A MuSig2 round given to a
/// dropped signing went with it: its nonces are never used again.
pub(crate) fn jobs_stopped(state: &mut State) -> Effects<Msg, Out> {
    let mut fx = Effects::none();
    for job in core::mem::take(&mut state.jobs_out) {
        let (id, done) = match job {
            JobOut::Sign(id) => {
                let none = NotSigned {
                    why: SignRefusal::Stopped,
                    round: None,
                };
                (id, Done::Sign(Err(none)))
            }
            JobOut::Message(id) => (id, Done::SignMessage(Err(MessageRefusal::Stopped))),
            JobOut::PassCheck(id) => (id, Done::CheckPassphrase(PassCheck::Stopped)),
            JobOut::WithPassphrase(id) => (id, Done::WithPassphrase(Err(Refusal::Moving))),
            JobOut::Held(id) => (id, Done::HeldIsDigest(HeldDigest::Gone)),
        };
        fx = fx.and(crate::update::answer(id, done));
    }
    fx
}

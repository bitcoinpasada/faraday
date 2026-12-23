//! The fingerprint each key record of an open vault loads as, worked out in a light job of this
//! owner, one vault at a time (03 §7, `Read::vault_keys`).
//!
//! The job holds the words of the vault's key records, built over the store as the vault's own
//! Load builds its job (`OpenVaults::load_job`, A35), so that a passphrase kept alone in an open
//! vault is applied as the load applies it. Its answer holds public values only (a record and the
//! fingerprint it loads as); every secret it works out is wiped as the job ends. A lock drops the
//! read out and the late answer is ignored.

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::vaults::{KnownKey, VaultKey};
use faraday_kernel::{Ctx, Effects, Job, JobKind, WalletId};
use faraday_keys::job::KeysJob;
use faraday_keys::vault::VaultId;

use crate::{Msg, Out, State};

/// The job that works out the fingerprints of one open vault's key records.
pub const KEYS_READ: JobKind = JobKind("vaults.keys_read");

/// The job's input: the vault and the version it was read at, and a job for each key record.
pub(crate) struct Work {
    pub(crate) vault: VaultId,
    pub(crate) version: u64,
    pub(crate) jobs: Vec<(usize, KeysJob)>,
    /// The records that keep words with no passphrase.
    pub(crate) bare: Vec<usize>,
    /// The vault's wallets, as it keeps them: public text.
    pub(crate) wallets: Vec<faraday_text::Text>,
    /// The session's wallets, each matched with the keys: public.
    pub(crate) session: Vec<(WalletId, WalletPolicy)>,
}

/// Costs what `KeysJob::run` costs for each key record: a PBKDF2 and a master key (and one PBKDF2
/// for each passphrase kept alone where the record stores none). A record that makes no key is
/// left out. A key derivation for each session wallet's key of a record's fingerprint, to tell the
/// wallet's own key from another of that fingerprint. And a parse of each wallet the vault keeps, where a record keeps no passphrase.
fn run(work: Work, c: &Compute) -> Msg {
    let bare = work.bare;
    // The fingerprints the vault's wallets name: such a key loads with its wallet.
    let in_wallet: Vec<_> = work
        .wallets
        .iter()
        .filter(|_| !bare.is_empty())
        .filter_map(|text| faraday_intake::wallet::read_wallet(c, text.as_str()).ok())
        .flat_map(|w| {
            let fps = w.keys().iter().filter_map(|k| k.fingerprint());
            fps.collect::<Vec<_>>()
        })
        .collect();
    let mut wallet_keys = Vec::new();
    let mut seeds = Vec::new();
    let session = work.session;
    let keys = work
        .jobs
        .into_iter()
        .filter_map(|(record, job)| {
            let loaded = job.run(c);
            let (fingerprint, id, passphrase) = loaded.first_identity()?;
            // A record that keeps no passphrase and loads with one takes it from another record:
            // the vault alone does not give this key back, so its id is not said to be here.
            let own = !(passphrase && bare.contains(&record));
            seeds.push(KnownKey {
                fingerprint: fingerprint.0,
                id: own.then_some(id),
            });
            wallet_keys.extend(
                session
                    .iter()
                    .filter(|(_, policy)| loaded.is_key_of(policy))
                    .map(|(wallet, _)| (record, *wallet)),
            );
            Some(VaultKey {
                record,
                fingerprint,
                no_passphrase: bare.contains(&record) && !in_wallet.contains(&fingerprint),
            })
        })
        .collect();
    Msg::KeysRead(work.vault, work.version, (keys, seeds), wallet_keys)
}

/// The read of the next vault whose keys are not answered at its version, if none is out: after
/// a vault was opened, edited or closed, or a wallet came that names one of its keys.
pub(crate) fn start(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.seal.sealing() {
        return Effects::none();
    }
    let network = cx.view.session.keys().network();
    match state
        .open
        .next_keys(cx.compute, network, cx.view.session.wallets())
    {
        Some(work) => Effects::none().job(Job::new(KEYS_READ, work, run).quiet()),
        None => Effects::none(),
    }
}

/// The job answered: kept where it is the read out, and the next vault's read started.
pub(crate) fn answered(
    state: &mut State,
    vault: VaultId,
    version: u64,
    (keys, seeds): (Vec<VaultKey>, Vec<KnownKey>),
    wallet_keys: Vec<(usize, WalletId)>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let taken = state.open.keys_answered(vault, version, keys, wallet_keys);
    // Told to the parts that list the keys (Convert); not `Edited`, which other owners act on.
    if taken {
        state.open.seeds_answered(vault, version, seeds);
        // Read of the vault as its file has it: the seeds are the file's.
        if state.open.filed.contains(&(vault, version)) {
            crate::contents::remember(state, vault);
        }
    }
    let told = if taken {
        Effects::none().out(Out::Shared(faraday_kernel::shared::Changed::Vaults(
            faraday_kernel::vaults::Changed::Keys(vault),
        )))
    } else {
        Effects::none()
    };
    told.and(start(state, cx))
}

//! Signing: `Sign` signs a PSBT and `SignMessage` a message, each on a job over the masters behind
//! their `Arc` (03 §7.4; `main`'s `Session::sign_job`, `sign_message` and `sign_message_at`).
//! Nothing is kept: the round and the PSBT go in and come back, the message and its signature are
//! the job's alone.

use faraday_bip::bitcoin::consensus::serialize;
use faraday_bip::bitcoin::hashes::{Hash, sha256};
use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath};
use faraday_bip::bitcoin::{Address, CompressedPublicKey, NetworkKind};
use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_bip::policy::{Template, WalletPolicy};
use faraday_crypto::work::Compute;
use faraday_kernel::session::{self, MessageAt, MessageRefusal, NotSigned, SignRefusal, Signed};
use faraday_kernel::{ChangeId, Ctx, Done, Effects, Job, JobKind};
use faraday_keys::Keys;
use faraday_keys::job::{SignJob, Signing};
use faraday_port::bytes::Bytes;
use faraday_psbt::Psbt;
use faraday_text::Text;

use crate::wallets::follow;
use crate::{Msg, Out, State};

/// The job that signs a PSBT.
pub(crate) const SIGN: JobKind = JobKind("session.sign");

/// The job that signs a message.
pub(crate) const SIGN_MESSAGE: JobKind = JobKind("session.sign_message");

fn answer(id: ChangeId, done: session::Done) -> Effects<Msg, Out> {
    Effects::none().done(id, Done::Session(done))
}

fn not_signed(
    id: ChangeId,
    why: SignRefusal,
    round: Option<faraday_psbt::MusigSession>,
) -> Effects<Msg, Out> {
    answer(id, session::Done::Sign(Err(NotSigned { why, round })))
}

/// The network a PSBT is on, when it says: its global xpubs, or the coin type of a BIP-44, 49,
/// 84, 86 or 48 key path. A PSBT that says neither is taken on the session's network
/// (`main`'s `psbt_network`).
fn psbt_network(psbt: &Psbt, current: Network) -> Option<Network> {
    let inner = psbt.inner();
    if let Some(x) = inner.xpub.keys().next() {
        return Some(faraday_intake::wallet::network_of_kind(x.network, current));
    }
    let paths = inner
        .inputs
        .iter()
        .flat_map(|i| {
            i.bip32_derivation
                .values()
                .map(|(_, p)| p)
                .chain(i.tap_key_origins.values().map(|(_, (_, p))| p))
        })
        .chain(inner.outputs.iter().flat_map(|o| {
            o.bip32_derivation
                .values()
                .map(|(_, p)| p)
                .chain(o.tap_key_origins.values().map(|(_, (_, p))| p))
        }));
    for path in paths {
        let v: Vec<ChildNumber> = path.into_iter().copied().collect();
        if let [
            ChildNumber::Hardened {
                index: 44 | 49 | 84 | 86 | 48,
            },
            ChildNumber::Hardened { index: c },
            ..,
        ] = v[..]
        {
            return Some(match c {
                0 => Network::Mainnet,
                _ => faraday_intake::wallet::network_of_kind(NetworkKind::Test, current),
            });
        }
    }
    None
}

/// Costs a txid per input with a previous transaction. The SHA-256 of the unsigned transaction and
/// the amount each input states, when every input states one the PSBT's own checks read (`main`'s
/// `memory::stated`).
pub(crate) fn stated(psbt: &Psbt) -> Option<([u8; 32], Vec<u64>)> {
    let inner = psbt.inner();
    let hash = sha256::Hash::hash(&serialize(&inner.unsigned_tx)).to_byte_array();
    let amounts = faraday_psbt::verify::spent_outputs(inner)
        .into_iter()
        .map(|out| out.map(|o| o.value.to_sat()))
        .collect::<Option<Vec<u64>>>()?;
    Some((hash, amounts))
}

/// Costs a key derivation per key, and one more per path a wallet names under a held fingerprint
/// that no account of the key is at. The keys as the PSBT crate refers to them, each with the
/// extended public key it gives at those wallets' paths, once per path (`main`'s
/// `register::wallet_xpubs`): what says a wallet holds a key and which of its keys are the
/// person's. The xpubs are public.
fn wallet_key_refs(
    c: &Compute,
    keys: &Keys,
    policies: &[WalletPolicy],
) -> Vec<faraday_psbt::KeyRef> {
    let mut refs = keys.key_refs(c);
    for r in &mut refs {
        let Some(i) = keys.position(r.fingerprint) else {
            continue;
        };
        for key in policies.iter().flat_map(|p| p.keys()) {
            let Some(path) = key.path() else { continue };
            if key.fingerprint() != Some(r.fingerprint)
                || r.xpub_at(path).is_some()
                || r.extra.iter().any(|(p, _)| p == path)
            {
                continue;
            }
            if let Some(xpub) = keys.xpub_at(c, i, path) {
                r.extra.push((path.clone(), xpub));
            }
        }
    }
    refs
}

/// Costs a key derivation per key and an inspection. `Sign`: the refusals at once, in the order of
/// 03 §7.4, each moving the round back; else a job over the masters of the keys the PSBT names
/// that the session holds.
pub(crate) fn sign(
    state: &mut State,
    id: ChangeId,
    sign: session::Sign,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let session::Sign {
        psbt,
        round,
        accepted,
        wallet: _,
    } = sign;
    let c = cx.compute;
    let psbt = match Psbt::parse_bytes(c, psbt.expose()) {
        Ok(psbt) => psbt,
        Err(e) => return not_signed(id, SignRefusal::Psbt(e), round),
    };
    let keys = state.store.keys();
    let network = keys.network();
    if let Err(refusal) = follow(keys, psbt_network(&psbt, network)) {
        return not_signed(id, SignRefusal::Keys(refusal), round);
    }
    let policies: Vec<WalletPolicy> = state
        .wallets
        .views()
        .iter()
        .map(|w| w.policy.clone())
        .collect();
    let refs = wallet_key_refs(c, keys, &policies);
    let inspection = faraday_psbt::inspect(
        c,
        &psbt,
        &faraday_psbt::Context {
            network,
            keys: &refs,
            wallets: &policies,
            musig_session: None,
        },
    );
    let held = state.store.held_fingerprints();
    let waiting: Vec<Fingerprint> = inspection
        .participating_keys
        .iter()
        .copied()
        .filter(|fp| held.contains(fp))
        .collect();
    if !waiting.is_empty() {
        return not_signed(id, SignRefusal::BackupFirst(waiting), round);
    }
    // Any such input may open a round, which draws secret nonces: what the pass does with it is
    // decided only as it signs (`main`'s `spend_opens_round`).
    if inspection.inputs.iter().any(|i| i.musig.is_some()) && !state.random.seeded() {
        return not_signed(id, SignRefusal::NoRandomness, round);
    }
    // The same transaction stating other amounts than when it was signed is refused, with no
    // override, whatever the setting says (`main`'s `amounts_refused`).
    if let Some((tx, amounts)) = stated(&psbt)
        && cx.view.vaults.amounts().refused(&tx, &amounts).is_some()
    {
        return not_signed(id, SignRefusal::OtherAmounts, round);
    }
    let selection: Vec<Fingerprint> = inspection
        .participating_keys
        .iter()
        .copied()
        .filter(|fp| keys.position(*fp).is_some())
        .collect();
    if selection.is_empty() {
        return not_signed(id, SignRefusal::NoSigningKey, round);
    }
    let seed = state.random.sign_seed();
    let job = state.store.keys().sign_job(
        psbt,
        selection,
        (network, refs, policies),
        (accepted, round, seed),
    );
    Effects::none().job(Job::new(SIGN, SignRun { id, job }, run_sign))
}

/// The job's input: the change it answers and the signing.
struct SignRun {
    id: ChangeId,
    job: SignJob,
}

/// Costs what `faraday_psbt::sign` costs.
fn run_sign(run: SignRun, c: &Compute) -> Msg {
    Msg::Signed(run.id, run.job.run(c))
}

/// A signing job ended: the PSBT as it was signed and the round as it stands, or the signing's own
/// refusal with the round, both moved back.
pub(crate) fn signed(id: ChangeId, done: Signing) -> Effects<Msg, Out> {
    let (psbt, round, result) = done.into_parts();
    match result {
        Ok(signing) => answer(
            id,
            session::Done::Sign(Ok(Signed {
                psbt: Bytes::new(psbt.to_bytes()),
                round,
                signing,
            })),
        ),
        Err(e) => not_signed(id, SignRefusal::Psbt(e), round),
    }
}

/// What the job checks the address signed for against.
enum Against {
    /// The wallet's receive address at the index.
    Wallet(Box<WalletPolicy>, u32),
    /// The address a find gave.
    Found(Text),
}

/// The job's input, all public but the masters behind their `Arc` and the message.
struct MessageRun {
    id: ChangeId,
    keys: Keys,
    place: usize,
    fingerprint: Fingerprint,
    path: DerivationPath,
    script: ScriptType,
    text: Text,
    format: faraday_psbt::message::Format,
    against: Against,
}

/// `SignMessage`: the refusals at once, in the order of 03 §7.4; else a job.
pub(crate) fn sign_message(
    state: &State,
    id: ChangeId,
    sign: session::SignMessage,
) -> Effects<Msg, Out> {
    let session::SignMessage { at, text, format } = sign;
    let refused = |why| answer(id, session::Done::SignMessage(Err(why)));
    let keys = state.store.keys();
    let held = state.store.held_fingerprints();
    let (fingerprint, path, script, against) = match at {
        MessageAt::Wallet { wallet, index } => {
            let Some(view) = state.wallets.view(wallet) else {
                return refused(MessageRefusal::Gone);
            };
            let Template::Single { script } = view.policy.template() else {
                return refused(MessageRefusal::NotSingle);
            };
            let Some(key) = view.policy.keys().first() else {
                return refused(MessageRefusal::NotSingle);
            };
            let Some(fingerprint) = key.fingerprint() else {
                return refused(MessageRefusal::NoFingerprint);
            };
            if held.contains(&fingerprint) {
                return refused(MessageRefusal::Held(fingerprint));
            }
            if keys.position(fingerprint).is_none() {
                return refused(MessageRefusal::NotLoaded(fingerprint));
            }
            let Some(origin) = key.path() else {
                return refused(MessageRefusal::NoOrigin);
            };
            let (Ok(chain), Ok(leaf)) = (
                ChildNumber::from_normal_idx(0),
                ChildNumber::from_normal_idx(index),
            ) else {
                return refused(MessageRefusal::Index);
            };
            let path = origin.child(chain).child(leaf);
            (
                fingerprint,
                path,
                script,
                Against::Wallet(Box::new(view.policy.clone()), index),
            )
        }
        MessageAt::Key {
            fingerprint,
            path,
            script,
            address,
        } => {
            if held.contains(&fingerprint) {
                return refused(MessageRefusal::Held(fingerprint));
            }
            if keys.position(fingerprint).is_none() {
                return refused(MessageRefusal::NotLoaded(fingerprint));
            }
            (fingerprint, path, script, Against::Found(address))
        }
    };
    let Some(place) = keys.position(fingerprint) else {
        return refused(MessageRefusal::NotLoaded(fingerprint));
    };
    let run = MessageRun {
        id,
        keys: keys.job_view(),
        place,
        fingerprint,
        path,
        script,
        text,
        format,
        against,
    };
    Effects::none().job(Job::new(SIGN_MESSAGE, run, run_sign_message))
}

/// Costs a key derivation, a signature and an address derivation (two derivations for a found
/// address, one to check and one inside the signing).
fn run_sign_message(run: MessageRun, c: &Compute) -> Msg {
    let fingerprint = run.fingerprint;
    Msg::MessageSigned(run.id, fingerprint, signed_message(&run, c))
}

fn signed_message(
    run: &MessageRun,
    c: &Compute,
) -> Result<faraday_psbt::message::Signed, MessageRefusal> {
    let fp = run.fingerprint;
    let network = run.keys.network();
    if let Against::Found(found) = &run.against {
        let xpub = run
            .keys
            .xpub_at(c, run.place, &run.path)
            .ok_or(MessageRefusal::CannotDerive(fp))?;
        let gives = address_text(&CompressedPublicKey(xpub.public_key), run.script, network);
        if gives != *found {
            return Err(MessageRefusal::NotThisAddress(fp));
        }
    }
    let signed = run
        .keys
        .sign_message(c, run.place, &run.path, run.script, &run.text, run.format)
        .ok_or(MessageRefusal::NotLoaded(fp))?
        .map_err(MessageRefusal::Format)?;
    match &run.against {
        Against::Wallet(policy, index) => {
            let receive = policy
                .address_at(c, network, false, *index)
                .map(|a| Text::of(&a.to_string()));
            if receive.as_ref() != Ok(&signed.address) {
                return Err(MessageRefusal::NotYourKey(fp));
            }
        }
        Against::Found(found) => {
            if signed.address != *found {
                return Err(MessageRefusal::NotThisAddress(fp));
            }
        }
    }
    Ok(signed)
}

/// The address of `pk` as `script` pays to it on `network` (`main`'s `explore::address_of`).
pub(crate) fn address_text(pk: &CompressedPublicKey, script: ScriptType, network: Network) -> Text {
    let net = faraday_bip::bitcoin::Network::from(network);
    let kind = NetworkKind::from(net);
    let secp = faraday_bip::bitcoin::secp256k1::Secp256k1::verification_only();
    let address: Address = match script {
        ScriptType::NativeSegwit => Address::p2wpkh(pk, net),
        ScriptType::NestedSegwit => Address::p2shwpkh(pk, kind),
        ScriptType::Legacy => Address::p2pkh(*pk, kind),
        ScriptType::Taproot => Address::p2tr(&secp, pk.0.x_only_public_key().0, None, net),
    };
    Text::of(&address.to_string())
}

/// A message job ended: the key's hold is read again, and a key held now answers `Held` in the
/// place of whatever the job made (it was not held when the job began).
pub(crate) fn message_signed(
    state: &State,
    id: ChangeId,
    fingerprint: Fingerprint,
    answered: Result<faraday_psbt::message::Signed, MessageRefusal>,
) -> Effects<Msg, Out> {
    let answered = if state.store.held_fingerprints().contains(&fingerprint) {
        Err(MessageRefusal::Held(fingerprint))
    } else {
        answered
    };
    answer(id, session::Done::SignMessage(answered))
}

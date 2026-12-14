//! `Compare`: a key, an address or a wallet the person gives, held against what a seed makes at
//! the account picked (03 §7.3). `main`'s `seed_check/compare.rs` and `Job::SeedCompare`.
//!
//! The owner builds the job (A35). A loaded key is read through `Keys::compare_view` (its master
//! behind the same `Arc`, its words copied for the job's time); the key a check holds, which the
//! flow keeps in a store of its own, comes in as its words and passphrase or its seed bytes,
//! moved in, read again in the job and wiped as it ends. Public values only come out.

use faraday_bip::bitcoin::address::NetworkUnchecked;
use faraday_bip::bitcoin::bip32::{DerivationPath, Xpub};
use faraday_bip::bitcoin::secp256k1::Secp256k1;
use faraday_bip::bitcoin::{Address, Network as BtcNetwork, NetworkKind};
use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_bip::policy::{PolicyKey, WalletPolicy};
use faraday_bip::slip132;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{self, Compare, CompareSeed, Compared, Comparison};
use faraday_kernel::{ChangeId, Ctx, Effects, Job, JobKind};
use faraday_keys::{Keys, Refusal, TakenCheck};
use faraday_port::bytes::Bytes;
use faraday_secrets::{MAX_TEXT, TextCheck, check};
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::{Msg, Out, State};

/// The job that compares a value with a seed's account.
pub(crate) const COMPARE: JobKind = JobKind("session.compare");

/// How many indices of each chain an address is looked for at.
const DEPTH: u32 = 100;

/// The seed, as the job reads it.
enum Source {
    /// A store holding the one loaded key, as key 0.
    Loaded(Box<Keys>),
    /// The check's key, read again from its words and passphrase.
    Words(SecretText, SecretText),
    /// The check's key, read again from its master seed.
    Seed(Bytes),
    /// The check taken whole, moved into the job's store and taken out again after the compare
    /// to be given back with the answer.
    Check(Box<Keys>),
}

/// The job's input: the change it answers, the seed and what it is held against; the words, the
/// passphrase and the seed wipe as the job ends.
struct Work {
    id: ChangeId,
    network: Network,
    /// Whether the self-test has passed, as the session's store was last told: the store the job
    /// reads words or a seed into is told the same.
    self_test_passed: bool,
    source: Source,
    fingerprint: Fingerprint,
    without: Option<Fingerprint>,
    derivation: DerivationPath,
    path: Text,
    xpub: Xpub,
    kind: ScriptType,
    cosigner: bool,
    text: Text,
}

/// Costs what `compare` costs, and for words or a seed moved in what `Keys::check_read` costs (a
/// PBKDF2, twice with a passphrase) or `check_read_seed` (a master key); a check taken whole is not
/// read again.
fn run(work: Work, c: &Compute) -> Msg {
    let Work {
        id,
        network,
        self_test_passed,
        source,
        fingerprint,
        without,
        derivation,
        path,
        xpub,
        kind,
        cosigner,
        text,
    } = work;
    let (mut keys, held, from_check) = match source {
        Source::Loaded(keys) => (*keys, false, false),
        Source::Check(keys) => (*keys, true, true),
        Source::Words(words, passphrase) => {
            let mut keys = Keys::on(network, self_test_passed);
            if let Err(e) = keys.check_read(c, words.as_str(), passphrase.as_str()) {
                return Msg::Compared(id, Err(e), None);
            }
            (keys, true, false)
        }
        Source::Seed(seed) => {
            let mut keys = Keys::on(network, self_test_passed);
            if let Err(e) = keys.check_read_seed(c, seed.expose()) {
                return Msg::Compared(id, Err(e), None);
            }
            (keys, true, false)
        }
    };
    let seed = Seed {
        c,
        keys: &keys,
        held,
        fingerprint,
        without,
        account: &derivation,
    };
    let made = Made {
        path: &path,
        xpub,
        kind,
        cosigner,
    };
    let found = compare(&seed, &made, network, &text);
    let taken = if from_check { keys.check_take() } else { None };
    Msg::Compared(id, Ok(found), taken)
}

/// The account the value is held against, as the Result shows it.
struct Made<'a> {
    path: &'a Text,
    xpub: Xpub,
    kind: ScriptType,
    cosigner: bool,
}

/// What one key of a value is to the seed.
enum Verdict {
    /// The seed's own key.
    Ours,
    /// The key the same words make with no passphrase.
    Without,
    /// The origin names the seed, and the key is not its key.
    Fingerprint,
    /// Another key.
    Other,
}

/// The seed the comparison reads keys of.
struct Seed<'a> {
    c: &'a Compute,
    keys: &'a Keys,
    /// The check's key (else key 0 of the store).
    held: bool,
    /// The seed's fingerprint, the passphrase applied.
    fingerprint: Fingerprint,
    /// The same words' fingerprint with no passphrase, where one was given.
    without: Option<Fingerprint>,
    /// The account picked.
    account: &'a DerivationPath,
}

impl Seed<'_> {
    /// Costs a key derivation and an elliptic-curve multiplication. The seed's extended public
    /// key at `path`.
    fn xpub_at(&self, path: &DerivationPath) -> Option<Xpub> {
        if self.held {
            self.keys.check_xpub_at(self.c, path)
        } else {
            self.keys.xpub_at(self.c, 0, path)
        }
    }

    /// Costs a PBKDF2, a key derivation and an elliptic-curve multiplication. The extended
    /// public key at `path` of the same words with no passphrase, where a passphrase was given.
    fn xpub_without_at(&self, path: &DerivationPath) -> Option<Xpub> {
        self.without?;
        if self.held {
            self.keys.check_xpub_without_passphrase_at(self.c, path)
        } else {
            self.keys.xpub_without_passphrase_at(self.c, 0, path)
        }
    }

    /// Costs two key derivations and, where the seed has a passphrase, a PBKDF2 and two more.
    /// What the key `xpub`, at `path` and of the master `fingerprint` where its origin names
    /// one, is to the seed.
    fn judge(
        &self,
        fingerprint: Option<Fingerprint>,
        path: &DerivationPath,
        xpub: &Xpub,
    ) -> Verdict {
        let same = |a: Option<Xpub>| {
            a.is_some_and(|a| a.public_key == xpub.public_key && a.chain_code == xpub.chain_code)
        };
        match fingerprint {
            Some(f) if f == self.fingerprint => {
                if same(self.xpub_at(path)) {
                    Verdict::Ours
                } else {
                    Verdict::Fingerprint
                }
            }
            Some(f) if Some(f) == self.without => {
                if same(self.xpub_without_at(path)) {
                    Verdict::Without
                } else {
                    Verdict::Fingerprint
                }
            }
            Some(_) => Verdict::Other,
            None => {
                if same(self.xpub_at(path)) {
                    Verdict::Ours
                } else if same(self.xpub_without_at(path)) {
                    Verdict::Without
                } else {
                    Verdict::Other
                }
            }
        }
    }
}

/// The path as the Result writes it, `m/84h/0h/0h`; the master is `m`.
fn path_text(path: &DerivationPath) -> Text {
    let shown = Text::replaced(&Text::formatted(format_args!("{path}")), "'", "h");
    if shown.as_str().is_empty() {
        return Text::of("m");
    }
    Text::formatted(format_args!("m/{}", shown.as_str()))
}

fn network_is(kind: NetworkKind, network: Network) -> bool {
    (kind == NetworkKind::Main) == (network == Network::Mainnet)
}

/// Costs what `slip132::plain_descriptor` and `PolicyKey::parse` cost, and two key derivations (a
/// PBKDF2 more where the seed has a passphrase). `text` as a key with its origin, in any
/// spelling; `None` where it is none. A key with no origin is refused, and one whose origin is
/// at another path than the account picked is not that account's key: the path is named.
fn as_key(seed: &Seed<'_>, network: Network, text: &str) -> Option<Compared> {
    // A bare extended public key in any spelling (`xpub`, `zpub`) has no origin: refused.
    if slip132::decode_xpub(text.trim()).is_ok() {
        return Some(Compared::Refused(Text::of(EN.create_scan_no_origin)));
    }
    let plain = slip132::plain_descriptor(text).ok()?;
    let parsed = PolicyKey::parse(plain.trim()).ok()?;
    let (Some(fingerprint), Some(path)) = (parsed.fingerprint(), parsed.path()) else {
        return Some(Compared::Refused(Text::of(EN.create_scan_no_origin)));
    };
    let xpub = parsed.xpub();
    if !network_is(xpub.network, network) {
        return Some(Compared::Refused(Text::of(EN.seed_check_compare_network)));
    }
    if path != seed.account {
        return Some(Compared::Differs(
            Some(Text::fill(EN.seed_check_other_path, &[&path_text(path)])),
            false,
        ));
    }
    Some(match seed.judge(Some(fingerprint), path, xpub) {
        Verdict::Ours => Compared::Matches(None),
        Verdict::Without => Compared::Differs(Some(Text::of(EN.seed_check_without_pass)), false),
        Verdict::Fingerprint => finger_only(path),
        Verdict::Other => Compared::Differs(None, false),
    })
}

fn finger_only(path: &DerivationPath) -> Compared {
    Compared::Differs(
        Some(Text::fill(EN.seed_check_finger_only, &[&path_text(path)])),
        true,
    )
}

/// Costs an address derivation for each of the first [`DEPTH`] indices of both chains. `text` as
/// an address of the account picked; `None` where it is none.
fn as_address(c: &Compute, made: &Made<'_>, network: Network, text: &str) -> Option<Compared> {
    let address: Address<NetworkUnchecked> = text.trim().parse().ok()?;
    let Ok(address) = address.require_network(BtcNetwork::from(network)) else {
        return Some(Compared::Refused(Text::of(EN.seed_check_compare_network)));
    };
    if made.cosigner {
        return Some(Compared::Refused(Text::of(EN.seed_check_compare_cosigner)));
    }
    let Ok(policy) = WalletPolicy::from_xpub(made.xpub, made.kind) else {
        return Some(Compared::Differs(None, false));
    };
    let target = address.script_pubkey();
    let secp = Secp256k1::verification_only();
    for index in 0..DEPTH {
        for change in [false, true] {
            if policy.script_at_with(c, &secp, change, index).ok().as_ref() == Some(&target) {
                let at = Text::formatted(format_args!(
                    "{}/{}/{index}",
                    made.path.as_str(),
                    u8::from(change)
                ));
                let line = if change {
                    EN.seed_check_found_change
                } else {
                    EN.seed_check_found_receive
                };
                let n = Text::num(u64::from(index));
                return Some(Compared::Matches(Some(Text::fill(line, &[&n, &at]))));
            }
        }
    }
    Some(Compared::Differs(
        Some(Text::fill(
            EN.seed_check_not_found,
            &[&Text::num(u64::from(DEPTH))],
        )),
        false,
    ))
}

/// Costs what Files' reader costs (`read_wallet`) and, for each key of the wallet with this
/// seed's fingerprint, what [`Seed::judge`] costs. `text` as a descriptor, a BIP-388 policy or a
/// wallet file.
fn as_wallet(seed: &Seed<'_>, network: Network, text: &str) -> Compared {
    let policy = match faraday_intake::wallet::read_wallet(seed.c, text) {
        Ok(p) => p,
        Err(e) => return Compared::Refused(e.text()),
    };
    if policy
        .keys()
        .iter()
        .any(|k| !network_is(k.network_kind(), network))
    {
        return Compared::Refused(Text::of(EN.seed_check_compare_network));
    }
    let judged = judge_all(seed, &policy);
    // Every key is judged first: this seed's fingerprint on a key that is not this seed's is a
    // changed file, whether or not another key matches.
    if let Some(path) = judged.finger.and_then(|k| policy.keys()[k].path()) {
        finger_only(path)
    } else if let Some((k, path)) = judged
        .ours
        .first()
        .copied()
        .and_then(|k| policy.keys()[k].path().map(|p| (k, p)))
    {
        let n = Text::num(k as u64 + 1);
        let line = match (policy.quorum(), policy.keys().len()) {
            (Some((m, total)), _) => Some(Text::fill(
                EN.seed_check_key_of,
                &[&n, &Text::num(m as u64), &Text::num(total as u64)],
            )),
            (None, 1) => None,
            (None, _) => Some(Text::fill(EN.seed_check_key_of_wallet, &[&n])),
        };
        // The account picked is one path; a key of the wallet at another is named, so no answer
        // passes it for this one.
        let line = if path == seed.account {
            line
        } else {
            let at = path_text(path);
            Some(match line {
                Some(l) => Text::formatted(format_args!("{} · {}", l.as_str(), at.as_str())),
                None => Text::fill(EN.seed_check_matches_at, &[&at]),
            })
        };
        Compared::Matches(line)
    } else if judged.without {
        Compared::Differs(Some(Text::of(EN.seed_check_without_pass)), false)
    } else {
        Compared::Differs(None, false)
    }
}

/// What each cosigner of a wallet is to a seed, by its place.
struct Judged {
    /// Every key that is the seed's own, by its place.
    ours: Vec<usize>,
    /// A key is the one the same words make with no passphrase.
    without: bool,
    /// The first key whose origin names the seed and which is not its key.
    finger: Option<usize>,
}

/// Costs what [`Seed::judge`] costs for each key with an origin.
fn judge_all(seed: &Seed<'_>, policy: &WalletPolicy) -> Judged {
    let mut judged = Judged {
        ours: Vec::new(),
        without: false,
        finger: None,
    };
    for (k, key) in policy.keys().iter().enumerate() {
        let Some(path) = key.path() else { continue };
        match seed.judge(key.fingerprint(), path, key.xpub()) {
            Verdict::Ours => judged.ours.push(k),
            Verdict::Without => judged.without = true,
            Verdict::Fingerprint => judged.finger = judged.finger.or(Some(k)),
            Verdict::Other => {}
        }
    }
    judged
}

/// Costs what [`as_key`], [`as_address`] and [`as_wallet`] cost. What `text` is to the seed
/// whose Result is `made`: a key, an address and a wallet are tried in turn.
fn compare(seed: &Seed<'_>, made: &Made<'_>, network: Network, text: &str) -> Compared {
    let text = text.trim();
    if let Some(a) = as_key(seed, network, text) {
        return a;
    }
    if let Some(a) = as_address(seed.c, made, network, text) {
        return a;
    }
    if text.is_empty() {
        return Compared::Refused(Text::of(EN.seed_check_compare_unread));
    }
    as_wallet(seed, network, text)
}

/// Costs what `faraday_secrets::check` costs. The refusal for a value that may not be compared: a
/// private key, a seed, a secret file or a part of one, or a value too long to check.
fn refusal(c: &Compute, network: Network, text: &str) -> Option<Text> {
    let private = match check(c, text) {
        TextCheck::TooLong => {
            let size = Text::formatted(format_args!("{:.1}", MAX_TEXT as f64 / 1e3));
            let size = Text::fill(EN.kind_line_kb, &[&size]);
            return Some(Text::fill(EN.seed_check_compare_too_long, &[&size]));
        }
        TextCheck::Secret(_) | TextCheck::Inside(_) | TextCheck::Partial | TextCheck::SeedHex => {
            true
        }
        TextCheck::Fine => false,
    };
    (private || slip132::key_facts(text.trim(), network) == slip132::KeyReading::Private)
        .then(|| Text::of(EN.seed_check_compare_private))
}

/// The change: a secret or too long a value is refused with no job, as `main` refused it when
/// the value was taken; a key not loaded, or whose words are not held, is refused as
/// `WithPassphrase` refuses it; else the job. A compare still out is answered `Replaced` at once
/// and its job's result dropped, whatever this one's outcome (A22).
pub(crate) fn start(
    state: &mut State,
    id: ChangeId,
    change: Compare,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let older = replaced(state);
    let network = state.store.keys().network();
    let Compare {
        seed,
        fingerprint,
        without,
        derivation,
        path,
        xpub,
        kind,
        cosigner,
        text,
    } = change;
    if let Some(why) = refusal(cx.compute, network, text.as_str()) {
        // A refused value leaves the check whole for the flow to hold again.
        let check = match seed {
            CompareSeed::Check(check) => Some(check),
            _ => None,
        };
        return older.and(crate::update::answer(
            id,
            session::Done::Compare(Comparison {
                result: Ok(Compared::Secret(why)),
                check,
            }),
        ));
    }
    let source = match seed {
        CompareSeed::Check(check) => Some(Source::Check(Box::new(Keys::compare_view_taken(
            check, network,
        )))),
        CompareSeed::Loaded(key) => state
            .store
            .place(key)
            .and_then(|i| state.store.keys().compare_view(Some(i)))
            .map(|keys| Source::Loaded(Box::new(keys))),
        CompareSeed::Words { words, passphrase } => Some(Source::Words(
            words,
            passphrase.unwrap_or_else(SecretText::new),
        )),
        CompareSeed::Seed(seed) => Some(Source::Seed(seed)),
    };
    match source {
        None => older.and(crate::update::answer(
            id,
            session::Done::Compare(Comparison::of(Err(Refusal::Words(Text::of(""))))),
        )),
        Some(source) => {
            state.compare_job_out(id);
            older.job(Job::new(
                COMPARE,
                Work {
                    id,
                    network,
                    self_test_passed: state.store.keys().self_test_passed(),
                    source,
                    fingerprint,
                    without,
                    derivation,
                    path,
                    xpub,
                    kind,
                    cosigner,
                    text,
                },
                run,
            ))
        }
    }
}

/// The compare still out, if any, is answered `Replaced` and forgotten, so its job's result is
/// dropped when it comes: a newer compare, answered or refused, is the only one left (A22).
pub(crate) fn replaced(state: &mut State) -> Effects<Msg, Out> {
    match state.compare_job_stopped() {
        Some(old) => crate::update::answer(
            old,
            session::Done::Compare(Comparison::of(Ok(Compared::Replaced))),
        ),
        None => Effects::none(),
    }
}

/// A lock stopped at the seal: the job it dropped never answers (05 §7.2), so it is answered with
/// a refusal and the part that asked ends its wait.
pub(crate) fn stopped(state: &mut State) -> Effects<Msg, Out> {
    match state.compare_job_stopped() {
        Some(id) => crate::update::answer(
            id,
            session::Done::Compare(Comparison::of(Err(Refusal::Moving))),
        ),
        None => Effects::none(),
    }
}

/// The job ended: answered unless a newer compare replaced it, which answered it already.
pub(crate) fn compared(
    state: &mut State,
    id: ChangeId,
    answered: Result<Compared, Refusal>,
    check: Option<TakenCheck>,
) -> Effects<Msg, Out> {
    if !state.compare_job_is(id) {
        // A late answer: its check drops here, wiped.
        return Effects::none();
    }
    state.compare_job_done();
    crate::update::answer(
        id,
        session::Done::Compare(Comparison {
            result: answered,
            check,
        }),
    )
}

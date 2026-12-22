//! What a wallet's backup reads of an open vault, before it first saves there and at its Copy the
//! key (`docs/BACKUP-FLOW.md` §15.8), each record once: the fingerprint of a key record, the wallet
//! another names, and the tokens that tell what a vault holds, which what the plan puts there is
//! asked against (`needs.rs`). Public facts only.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_keys::vault::{OpenVaults, RecordView, VaultId, codex32_share_header, key_identity};
use faraday_keys::{Keys, fp_text};
use faraday_plan::kept::seeds_of;
use faraday_plan::text::plan_digest;
use faraday_text::{Text, text};
use faraday_vault::records::{field, kind};

/// What stands in a vault's list of other wallets' keys for the wallet itself: its keys may come
/// from a record in ways the copy cannot see.
const OTHER_WALLET: &str = "*";

/// One record of an open vault, read.
pub struct VaultRecord {
    /// Its place in the vault.
    pub at: usize,
    /// Its type.
    pub kind: u8,
    /// A key record's own fingerprint, its stored passphrase applied and no other.
    pub fp: Option<Fingerprint>,
    /// A key record stores its passphrase, or an Electrum seed's extension.
    pub pass: bool,
    /// The wallet a wallet's, a plan's or a wallet share's record describes.
    pub policy: Option<WalletPolicy>,
    /// A wallet share's text, told from another by [`share_digest`].
    pub share: Option<Text>,
    /// The session holds another secret under its name: a string of a set with the same header, or
    /// a passphrase the key is not loaded with.
    pub other: bool,
    /// Its secret is in the session or another open vault too, or it holds none and is made again
    /// from the wallet: a save may take it out.
    pub beside: bool,
    /// A codex32 share or a passphrase kept alone whose key is loaded, from whichever set.
    pub loaded: bool,
}

/// Costs a PBKDF2 and two elliptic-curve multiplications per key record, and a description read
/// (`wallet`, the caller's reader) per wallet, plan and share record. The records of open vault
/// `v`, read against what the session `keys` holds.
#[must_use]
pub fn read_vault(
    store: &OpenVaults,
    c: &Compute,
    keys: &Keys,
    v: VaultId,
    wallet: &dyn Fn(&str) -> Option<WalletPolicy>,
) -> Vec<VaultRecord> {
    store
        .records(v)
        .iter()
        .map(|(at, r)| VaultRecord {
            at,
            kind: r.kind(),
            fp: (r.kind() == kind::KEY)
                .then(|| key_identity(c, keys.network(), r).map(|(fp, _)| fp))
                .flatten(),
            pass: r.has(field::KEY_PASSPHRASE) || r.has(field::KEY_EXTENSION),
            policy: description(r).and_then(wallet),
            share: (r.kind() == kind::WALLET_SHARE)
                .then(|| r.public_text(field::SHARE).map(share_digest))
                .flatten(),
            other: store.another_secret(r, keys),
            beside: matches!(r.kind(), kind::WALLET | kind::WALLET_SHARE)
                || store.held_beside(c, keys, v, at),
            loaded: of_key(r)
                .and_then(|n| r.public(n))
                .and_then(|fp| <[u8; 4]>::try_from(fp).ok())
                .is_some_and(|fp| keys.position_of(fp).is_some()),
        })
        .collect()
}

/// The field that names the key of a record that is a piece of one.
fn of_key(r: RecordView<'_>) -> Option<u8> {
    match r.kind() {
        kind::PASSPHRASE => Some(field::PASSPHRASE_KEY),
        kind::CODEX32_SHARE => Some(field::CODEX32_KEY),
        _ => None,
    }
}

/// The description a wallet's, a plan's or a wallet share's record keeps.
fn description(r: RecordView<'_>) -> Option<&str> {
    r.public_text(match r.kind() {
        kind::WALLET => field::WALLET,
        kind::PLAN => field::PLAN_WALLET,
        kind::WALLET_SHARE => field::SHARE_WALLET,
        _ => return None,
    })
}

/// Costs a SHA-256 of the text. What tells the text of a wallet's share from another's: the same
/// share with more or fewer keys left off is another text.
#[must_use]
pub fn share_digest(share: &str) -> Text {
    let sha = faraday_crypto::sha256(share.as_bytes());
    faraday_crypto::hex::encode_string(&sha[..8])
}

/// The token of a key's record: `p` and its fingerprint with its passphrase (or an Electrum seed's
/// extension), `k` for its words alone.
#[must_use]
pub fn key_token(fp: &str, pass: bool) -> Text {
    text!("{}{fp}", if pass { 'p' } else { 'k' })
}

/// The token of the passphrase of key `fp` kept alone.
#[must_use]
pub fn passphrase_token(fp: &str) -> Text {
    text!("a{fp}")
}

/// The token of string `index` of key `fp`'s codex32 set of threshold `k` and identifier `id`.
#[must_use]
pub fn string_token(fp: &str, k: u8, id: [u8; 4], index: u8) -> Text {
    let set = set_token(fp, k, id);
    text!("{}{}", &*set, char::from(index.to_ascii_lowercase()))
}

/// How the token of each string of that set begins.
#[must_use]
pub fn set_token(fp: &str, k: u8, id: [u8; 4]) -> Text {
    let id = id.iter().map(|b| char::from(b.to_ascii_lowercase()));
    text!("c{fp}:{k}{}", &*id.collect::<Text>())
}

/// Costs a SHA-256 of the description. What tells a wallet from another whatever order its
/// description writes its keys in, where the order says nothing (`WalletPolicy::same_text`): the
/// `same` of the tokens below. The wallet's own id is of the description as written.
#[must_use]
pub fn wallet_same(policy: &WalletPolicy) -> Text {
    let sha = faraday_crypto::sha256(policy.same_text().as_bytes());
    faraday_crypto::hex::encode_string(&sha[..16])
}

/// The token of the description of the wallet `same` ([`wallet_same`]).
#[must_use]
pub fn wallet_token(same: &str) -> Text {
    text!("w{same}")
}

/// The token of the wallet's backup plan of digest `digest` (`faraday_plan::text::plan_digest`).
#[must_use]
pub fn plan_token(same: &str, digest: &str) -> Text {
    text!("b{same}:{digest}")
}

/// The token of share `n`, from 1, of the wallet, whose text has digest `digest`.
#[must_use]
pub fn share_token(same: &str, n: u8, digest: &str) -> Text {
    text!("s{same}:{n}:{digest}")
}

/// Costs a SHA-256 of the answers. The token of a plan's record, its description read as `policy`.
fn plan_of(r: RecordView<'_>, policy: &WalletPolicy) -> Option<Text> {
    let answers = r.public_text(field::PLAN_ANSWERS)?;
    let seeds: Vec<Text> = seeds_of(policy).into_iter().map(fp_text).collect();
    let digest = plan_digest(answers, &seeds);
    Some(plan_token(&wallet_same(policy), &digest))
}

/// The token of a record named as `token` whose secret is not the one the session holds under that
/// name: no need of a plan is met by it.
#[must_use]
pub fn other_token(token: &str) -> Text {
    text!("{token}!")
}

/// Said beside `token` of a record a save may take out: its secret is held elsewhere too.
#[must_use]
pub fn beside_token(token: &str) -> Text {
    text!("+{token}")
}

/// Said beside `token` of a codex32 share whose key is loaded.
#[must_use]
pub fn loaded_token(token: &str) -> Text {
    text!("~{token}")
}

/// Said beside `token` of a string or a passphrase kept alone whose key is not loaded: it is told by
/// its name alone, and whether it is the plan's is not known.
#[must_use]
pub fn unread_token(token: &str) -> Text {
    text!("?{token}")
}

/// Whether `token` is a record's, not one said beside it.
#[must_use]
pub fn is_record(token: &str) -> bool {
    !token.starts_with(['+', '~', '?'])
}

/// What tells record `r` of an open vault, read as `read`, from another: a token of one of the
/// kinds above. None is made from a passphrase or from a string beyond its header. `None` for a
/// record no backup writes, and for one that does not read.
#[must_use]
pub fn vault_token(r: RecordView<'_>, read: &VaultRecord) -> Option<Text> {
    let token = record_token(r, read)?;
    Some(if read.other {
        other_token(&token)
    } else {
        token
    })
}

fn record_token(r: RecordView<'_>, read: &VaultRecord) -> Option<Text> {
    let four = |f: u8| {
        let fp = <[u8; 4]>::try_from(r.public(f)?).ok()?;
        Some(fp_text(Fingerprint(fp)))
    };
    let same = || Some(wallet_same(read.policy.as_ref()?));
    match read.kind {
        kind::KEY => Some(key_token(&fp_text(read.fp?), read.pass)),
        kind::WALLET => Some(wallet_token(&same()?)),
        kind::PLAN => plan_of(r, read.policy.as_ref()?),
        kind::PASSPHRASE => Some(passphrase_token(&four(field::PASSPHRASE_KEY)?)),
        kind::WALLET_SHARE => {
            let n = *r.public(field::SHARE_NUMBER)?.first()?;
            Some(share_token(&same()?, n, read.share.as_ref()?))
        }
        kind::CODEX32_SHARE => {
            let (k, set, index) = codex32_share_header(r)?;
            Some(string_token(&four(field::CODEX32_KEY)?, k, set, index))
        }
        _ => None,
    }
}

/// Everything open vault `v`, read as `reads`, holds, as [`vault_token`]s; beside the token of a
/// record that may be taken out its [`beside_token`], never beside a key's while the vault keeps a
/// record of a wallet other than `same`, and beside that of a share or a passphrase kept alone its
/// [`loaded_token`] or its [`unread_token`], by whether its key is loaded.
#[must_use]
pub fn vault_tokens(
    store: &OpenVaults,
    v: VaultId,
    reads: &[VaultRecord],
    same: &str,
) -> Vec<Text> {
    let records = store.records(v);
    let shared = reads
        .iter()
        .filter_map(|x| x.policy.as_ref())
        .any(|p| *wallet_same(p) != *same);
    let mut all = Vec::new();
    for x in reads {
        let Some(token) = records.get(x.at).and_then(|r| vault_token(r, x)) else {
            continue;
        };
        if x.beside && !(shared && x.kind == kind::KEY) {
            all.push(beside_token(&token));
        }
        if x.loaded {
            all.push(loaded_token(&token));
        } else if matches!(x.kind, kind::CODEX32_SHARE | kind::PASSPHRASE) {
            all.push(unread_token(&token));
        }
        all.push(token);
    }
    sorted(all)
}

/// The keys, by fingerprint, that a record of a wallet other than the one `ours` tells names.
#[must_use]
pub fn vault_others(reads: &[VaultRecord], ours: &dyn Fn(&WalletPolicy) -> bool) -> Vec<Text> {
    let mut out = Vec::new();
    for p in reads.iter().filter_map(|x| x.policy.as_ref()) {
        if ours(p) {
            continue;
        }
        out.push(Text::of(OTHER_WALLET));
        out.extend(p.keys().iter().filter_map(|k| k.fingerprint()).map(fp_text));
    }
    sorted(out)
}

fn sorted(mut all: Vec<Text>) -> Vec<Text> {
    all.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
    all.dedup();
    all
}

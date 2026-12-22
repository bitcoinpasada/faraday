//! What a wallet's backup reads of an open vault, before it first saves there and at its Copy the
//! key (`docs/BACKUP-FLOW.md` §15.8), each record once: the fingerprint of a key record, the wallet another names, and the tokens that tell what
//! a vault held before the flow. Public facts only.

use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_keys::fp_text;
use faraday_keys::vault::{OpenVaults, RecordView, VaultId, key_identity};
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
}

/// Costs a PBKDF2 and two elliptic-curve multiplications per key record, and a description read
/// per wallet, plan and share record. The records of open vault `v`.
#[must_use]
pub fn read_vault(
    store: &OpenVaults,
    c: &Compute,
    network: Network,
    v: VaultId,
) -> Vec<VaultRecord> {
    store
        .records(v)
        .iter()
        .map(|(at, r)| VaultRecord {
            at,
            kind: r.kind(),
            fp: (r.kind() == kind::KEY)
                .then(|| key_identity(c, network, r).map(|(fp, _)| fp))
                .flatten(),
            pass: r.has(field::KEY_PASSPHRASE) || r.has(field::KEY_EXTENSION),
            policy: described(c, r),
        })
        .collect()
}

/// Costs a description read. The wallet a record describes: a wallet's own, whatever form its
/// text is in, a plan's or a wallet share's.
fn described(c: &Compute, r: RecordView<'_>) -> Option<WalletPolicy> {
    let text = r.public_text(match r.kind() {
        kind::WALLET => field::WALLET,
        kind::PLAN => field::PLAN_WALLET,
        kind::WALLET_SHARE => field::SHARE_WALLET,
        _ => return None,
    })?;
    faraday_intake::wallet::read_wallet(c, text)
        .ok()
        .or_else(|| WalletPolicy::parse_any(c, text).ok())
}

/// What tells record `r` of an open vault, read as `read`, from another: `k` and the fingerprint
/// for a key's words alone, `p` for one with its passphrase, `a` for a passphrase kept alone, `w`
/// and the checksum for a wallet, `s` with the wallet's id and the number for a wallet's share.
#[must_use]
pub fn vault_token(r: RecordView<'_>, read: &VaultRecord) -> Option<Text> {
    match read.kind {
        kind::KEY => {
            let fp = fp_text(read.fp?);
            Some(if read.pass {
                text!("p{}", &*fp)
            } else {
                text!("k{}", &*fp)
            })
        }
        kind::WALLET => Some(text!("w{}", read.policy.as_ref()?.checksum())),
        kind::PASSPHRASE => {
            let fp = <[u8; 4]>::try_from(r.public(field::PASSPHRASE_KEY)?).ok()?;
            Some(text!("a{}", &*fp_text(Fingerprint(fp))))
        }
        kind::WALLET_SHARE => {
            let n = r.public(field::SHARE_NUMBER)?.first()?;
            Some(text!("s{}:{n}", &*read.policy.as_ref()?.id().to_hex()))
        }
        _ => None,
    }
}

/// Everything open vault `v`, read as `reads`, holds, as [`vault_token`]s.
#[must_use]
pub fn vault_tokens(store: &OpenVaults, v: VaultId, reads: &[VaultRecord]) -> Vec<Text> {
    let records = store.records(v);
    let all = reads
        .iter()
        .filter_map(|x| vault_token(records.get(x.at)?, x))
        .collect();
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

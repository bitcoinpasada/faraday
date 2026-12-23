//! What a wallet's backup reads of an open vault, before it first saves there and at its Copy the
//! key (`docs/BACKUP-FLOW.md` §15.8), each record once: the fingerprint of a key record, the wallet
//! another names, and what tells each record from another. A record's name ([`Name`]) and what is
//! known of its secret ([`Known`]) are two things: a set of codex32 strings made anew under the old
//! one's identifier has strings of the same names. What the plan puts in the vault is asked against
//! both (`needs.rs`). Public facts only.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_keys::vault::{
    OpenVaults, RecordView, SecretIs, VaultId, codex32_share_header, key_identity,
};
use faraday_keys::{Keys, fp_text};
use faraday_plan::kept::seeds_of;
use faraday_plan::text::plan_digest;
use faraday_plan::{Answers, Mapped, Seed, Shape};
use faraday_text::{Text, text};
use faraday_vault::records::{field, kind};

use crate::message::Public;

/// What stands in a vault's list of other wallets' keys for the wallet itself: its keys may come
/// from a record in ways the copy cannot see.
const OTHER_WALLET: &str = "*";

/// A codex32 set of a key: what the header of each of its strings states.
#[derive(Public, PartialEq, Eq)]
pub struct SetName {
    /// The key's fingerprint, as text.
    pub fp: Text,
    /// The threshold.
    pub k: u8,
    /// The identifier, in lower case.
    pub id: [u8; 4],
}

impl SetName {
    /// The set of key `fp` of threshold `k` and identifier `id`.
    #[must_use]
    pub fn of(fp: &str, k: u8, id: [u8; 4]) -> SetName {
        SetName {
            fp: Text::of(fp),
            k,
            id: id.map(|b| b.to_ascii_lowercase()),
        }
    }
}

/// What a record a backup writes is called: made from nothing secret, a string's from its header
/// alone. Two records of one name may keep different secrets.
#[derive(Public, PartialEq, Eq)]
pub enum Name {
    /// The key of this fingerprint, with its passphrase (or an Electrum seed's extension) or its
    /// words alone.
    Key(Text, bool),
    /// The passphrase of the key of this fingerprint, kept alone.
    Passphrase(Text),
    /// The string of this set at this share index.
    String(SetName, u8), // public text: a string named by its set and its letter
    /// The description of this wallet ([`wallet_same`]).
    Wallet(Text),
    /// A share of this wallet's description: its number, from 1, and the digest of its text.
    Share(Text, u8, Text),
    /// This wallet's backup plan, of this digest (`faraday_plan::text::plan_digest`).
    Plan(Text, Text),
}

impl Name {
    /// The record of key `fp`, with its passphrase or its words alone.
    #[must_use]
    pub fn key(fp: &str, pass: bool) -> Name {
        Name::Key(Text::of(fp), pass)
    }

    /// The passphrase of key `fp` kept alone.
    #[must_use]
    pub fn passphrase(fp: &str) -> Name {
        Name::Passphrase(Text::of(fp))
    }

    /// String `index` of key `fp`'s codex32 set of threshold `k` and identifier `id`.
    #[must_use]
    pub fn string(fp: &str, k: u8, id: [u8; 4], index: u8) -> Name {
        Name::String(SetName::of(fp, k, id), index.to_ascii_lowercase())
    }

    /// The description of the wallet `same`.
    #[must_use]
    pub fn wallet(same: &str) -> Name {
        Name::Wallet(Text::of(same))
    }

    /// Share `n`, from 1, of the wallet `same`, whose text has digest `digest` ([`share_digest`]).
    #[must_use]
    pub fn share(same: &str, n: u8, digest: &str) -> Name {
        Name::Share(Text::of(same), n, Text::of(digest))
    }

    /// The backup plan of the wallet `same`, of digest `digest`.
    #[must_use]
    pub fn plan(same: &str, digest: &str) -> Name {
        Name::Plan(Text::of(same), Text::of(digest))
    }

    /// The name as a flow keeps it over a lock.
    #[must_use]
    pub fn to_text(&self) -> Text {
        match self {
            Name::Key(fp, pass) => text!("{}{}", if *pass { 'p' } else { 'k' }, &**fp),
            Name::Passphrase(fp) => text!("a{}", &**fp),
            Name::String(set, index) => {
                let id: Text = set.id.iter().map(|&b| char::from(b)).collect();
                text!("c{}:{}{}{}", &*set.fp, set.k, &*id, char::from(*index))
            }
            Name::Wallet(same) => text!("w{}", &**same),
            Name::Share(same, n, digest) => text!("s{}:{n}:{}", &**same, &**digest),
            Name::Plan(same, digest) => text!("b{}:{}", &**same, &**digest),
        }
    }

    /// [`Name::to_text`] read back; `None` for anything else.
    #[must_use]
    pub fn read(text: &str) -> Option<Name> {
        let (kind, rest) = text.split_at_checked(1)?;
        Some(match kind {
            "p" | "k" => Name::key(rest, kind == "p"),
            "a" => Name::passphrase(rest),
            "c" => {
                let (fp, set) = rest.split_once(':')?;
                let set = set.as_bytes();
                let &[k, a, b, c, d, index] = set else {
                    return None;
                };
                let k = k.checked_sub(b'0').filter(|k| *k <= 9)?;
                Name::string(fp, k, [a, b, c, d], index)
            }
            "w" => Name::wallet(rest),
            "s" => {
                let mut parts = rest.splitn(3, ':');
                let (same, n) = (parts.next()?, parts.next()?.parse().ok()?);
                Name::share(same, n, parts.next()?)
            }
            "b" => {
                let (same, digest) = rest.split_once(':')?;
                Name::plan(same, digest)
            }
            _ => return None,
        })
    }
}

/// What is known of the secret a record keeps under its [`Name`].
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Known {
    /// It is the one the name's key has, which a plan means by it: the name tells it whole, or it
    /// was compared with the session's or proved to rebuild the key.
    Plans,
    /// It is another.
    Another,
    /// It was neither compared nor proved, and why: it may be the plan's or another.
    Unknown(Unread),
}

/// Why nothing is known of a record's secret.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Unread {
    /// Its key is not loaded.
    NoKey,
    /// Its key is loaded without that codex32 string, and with too few of the others to prove it.
    FewStrings,
}

/// A record a backup may write, as an open vault or the file it was sealed to holds it.
#[derive(Public, PartialEq, Eq)]
pub struct KnownRecord {
    /// What it is called.
    pub name: Name,
    /// What is known of its secret.
    pub known: Known,
    /// It is a passphrase kept alone or a codex32 string, and its key is loaded now. What is known
    /// of it may be from when the key was, so that does not tell.
    pub loaded: bool,
    /// Its secret is in the session or another open vault too, or it has none and is made again
    /// from the wallet.
    pub beside: bool,
    /// The wallets ([`wallet_same`]) whose records in the same vault may need it: for a key each
    /// wallet there, for a codex32 string each whose plan there keeps that string in a vault.
    pub wallets: Vec<Text>,
}

impl KnownRecord {
    /// A record called `name` of which `known` is known, held nowhere else.
    #[must_use]
    pub fn of(name: Name, known: Known) -> KnownRecord {
        KnownRecord {
            name,
            known,
            loaded: false,
            beside: false,
            wallets: Vec::new(),
        }
    }

    /// Whether a save for the wallet `same` may take it out: nothing is lost by it, and no other
    /// wallet of the vault may need it there.
    #[must_use]
    pub fn may_go(&self, same: &str) -> bool {
        self.beside && self.wallets.iter().all(|w| **w == *same)
    }

    /// The record as a lock carries it to the next process.
    #[must_use]
    pub fn to_text(&self) -> Text {
        let known = match self.known {
            Known::Plans => 'p',
            Known::Another => 'a',
            Known::Unknown(Unread::NoKey) => 'k',
            Known::Unknown(Unread::FewStrings) => 's',
        };
        let of = |yes: bool| if yes { '+' } else { '-' };
        let (loaded, beside) = (of(self.loaded), of(self.beside));
        let mut out = text!("{known}{loaded}{beside}{}", &*self.name.to_text());
        for w in &self.wallets {
            out.push_str(&text!(" {}", &**w));
        }
        out
    }

    /// [`KnownRecord::to_text`] read back; `None` for anything else.
    #[must_use]
    pub fn read(text: &str) -> Option<KnownRecord> {
        let (known, rest) = text.split_at_checked(1)?;
        let (loaded, rest) = rest.split_at_checked(1)?;
        let (beside, rest) = rest.split_at_checked(1)?;
        let yes = |mark: &str| match mark {
            "+" => Some(true),
            "-" => Some(false),
            _ => None,
        };
        let mut parts = rest.split(' ');
        Some(KnownRecord {
            known: match known {
                "p" => Known::Plans,
                "a" => Known::Another,
                "k" => Known::Unknown(Unread::NoKey),
                "s" => Known::Unknown(Unread::FewStrings),
                _ => return None,
            },
            loaded: yes(loaded)?,
            beside: yes(beside)?,
            name: Name::read(parts.next()?)?,
            wallets: parts.map(Text::of).collect(),
        })
    }
}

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
    /// What a backup tells it by; `None` for a record no backup writes, and for one that does not
    /// read.
    pub held: Option<KnownRecord>,
}

/// Costs a PBKDF2 and two elliptic-curve multiplications per key record, what
/// `OpenVaults::secret_is` costs per passphrase and codex32 share, and per wallet, plan and share
/// record a description read (`wallet`, the caller's reader), with a map of each plan's answers.
/// The records of open vault `v`, read against what the session `keys` holds.
#[must_use]
pub fn read_vault(
    store: &OpenVaults,
    c: &Compute,
    keys: &Keys,
    v: VaultId,
    wallet: &dyn Fn(&str) -> Option<WalletPolicy>,
) -> Vec<VaultRecord> {
    let records = store.records(v);
    let mut out: Vec<VaultRecord> = records
        .iter()
        .map(|(at, r)| {
            let mut read = VaultRecord {
                at,
                kind: r.kind(),
                fp: (r.kind() == kind::KEY)
                    .then(|| key_identity(c, keys.network(), r).map(|(fp, _)| fp))
                    .flatten(),
                pass: r.has(field::KEY_PASSPHRASE) || r.has(field::KEY_EXTENSION),
                policy: description(r).and_then(wallet),
                held: None,
            };
            let known = match store.secret_is(c, keys, v, at) {
                None | Some(SecretIs::TheKeys) => Known::Plans,
                Some(SecretIs::Another) => Known::Another,
                Some(SecretIs::NoKey) => Known::Unknown(Unread::NoKey),
                Some(SecretIs::FewStrings) => Known::Unknown(Unread::FewStrings),
            };
            read.held = record_name(r, &read).map(|name| KnownRecord {
                loaded: of_key(r).is_some_and(|fp| keys.position_of(fp).is_some()),
                beside: matches!(r.kind(), kind::WALLET | kind::WALLET_SHARE)
                    || store.held_beside(c, keys, v, at),
                ..KnownRecord::of(name, known)
            });
            read
        })
        .collect();
    let mut wallets: Vec<Text> = Vec::new();
    let mut claims: Vec<(Name, Text)> = Vec::new();
    for x in &out {
        let Some(policy) = &x.policy else { continue };
        let same = wallet_same(policy);
        if x.kind == kind::PLAN {
            let answers = records.get(x.at);
            let answers = answers.and_then(|r| r.public_text(field::PLAN_ANSWERS));
            let names = answers.map_or_else(Vec::new, |t| strings_in_vaults(c, policy, t));
            claims.extend(names.into_iter().map(|n| (n, same.clone())));
        }
        if !wallets.contains(&same) {
            wallets.push(same);
        }
    }
    for held in out.iter_mut().filter_map(|x| x.held.as_mut()) {
        held.wallets = match held.name {
            Name::Key(..) => wallets.clone(),
            _ => {
                let of = claims.iter().filter(|(n, _)| *n == held.name);
                of.map(|(_, w)| w.clone()).collect()
            }
        };
    }
    out
}

/// Costs a map of the answers. The names of the codex32 strings a stored plan of the wallet
/// `policy`, whose answers are `text`, keeps in its vaults.
fn strings_in_vaults(c: &Compute, policy: &WalletPolicy, text: &str) -> Vec<Name> {
    let seeds: Vec<Seed> = seeds_of(policy)
        .into_iter()
        .map(|fp| Seed {
            name: fp_text(fp),
            here: true,
            shares: false,
            passphrase: false,
            electrum: false,
        })
        .collect();
    let shape = Shape {
        paths: Vec::new(),
        m: 1,
        keys: policy.keys().len().max(1),
        seeds,
        splits: false,
        vaults: 0,
        seed_alone_fails: true,
        text_files: false,
        silent: false,
        said: false,
    };
    let Some(answers) = Answers::from_text(&shape, text) else {
        return Vec::new();
    };
    if answers.codex32.is_empty() {
        return Vec::new();
    }
    let map = Mapped::of(c, &shape, &answers);
    let made = answers.vaults_made(&shape).into_iter();
    let strings = made.flat_map(|v| map.vault_strings(&answers, v));
    strings
        .filter_map(|(i, j)| string_name(&answers, &shape.seeds.get(i)?.name, i, j))
        .collect()
}

/// The name of string `j` of the set the plan `answers` has for seed `i`, whose key is `fp`.
pub(super) fn string_name(answers: &Answers, fp: &str, i: usize, j: usize) -> Option<Name> {
    let set = answers.c32(i)?;
    let index = u8::try_from(faraday_plan::codex32::index_char(j)).ok()?;
    Some(Name::string(fp.get(..8)?, set.k, set.identifier, index))
}

/// The fingerprint of the key that a passphrase kept alone or a codex32 string is of.
fn of_key(r: RecordView<'_>) -> Option<[u8; 4]> {
    let of = match r.kind() {
        kind::PASSPHRASE => field::PASSPHRASE_KEY,
        kind::CODEX32_SHARE => field::CODEX32_KEY,
        _ => return None,
    };
    r.public(of)?.try_into().ok()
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

/// The fingerprint a plan names a seed by, read.
#[must_use]
pub fn fingerprint(name: &Text) -> Option<Fingerprint> {
    faraday_crypto::hex::decode_exact(name.get(..8)?).map(Fingerprint)
}

/// Costs a SHA-256 of the description. What tells a wallet from another whatever order its
/// description writes its keys in, where the order says nothing (`WalletPolicy::same_text`): the
/// `same` of the names above. The wallet's own id is of the description as written.
#[must_use]
pub fn wallet_same(policy: &WalletPolicy) -> Text {
    let sha = faraday_crypto::sha256(policy.same_text().as_bytes());
    faraday_crypto::hex::encode_string(&sha[..16])
}

/// Costs a SHA-256 of the answers. The name of a plan's record, its description read as `policy`.
fn plan_of(r: RecordView<'_>, policy: &WalletPolicy) -> Option<Name> {
    let answers = r.public_text(field::PLAN_ANSWERS)?;
    let seeds: Vec<Text> = seeds_of(policy).into_iter().map(fp_text).collect();
    let digest = plan_digest(answers, &seeds);
    Some(Name::plan(&wallet_same(policy), &digest))
}

/// The name of record `r` of an open vault, read as `read`. `None` for a record no backup writes,
/// and for one that does not read.
fn record_name(r: RecordView<'_>, read: &VaultRecord) -> Option<Name> {
    let four = |f: u8| {
        let fp = <[u8; 4]>::try_from(r.public(f)?).ok()?;
        Some(fp_text(Fingerprint(fp)))
    };
    let same = || Some(wallet_same(read.policy.as_ref()?));
    match read.kind {
        kind::KEY => Some(Name::key(&fp_text(read.fp?), read.pass)),
        kind::WALLET => Some(Name::wallet(&same()?)),
        kind::PLAN => plan_of(r, read.policy.as_ref()?),
        kind::PASSPHRASE => Some(Name::passphrase(&four(field::PASSPHRASE_KEY)?)),
        kind::WALLET_SHARE => {
            let n = *r.public(field::SHARE_NUMBER)?.first()?;
            let digest = share_digest(r.public_text(field::SHARE)?);
            Some(Name::share(&same()?, n, &digest))
        }
        kind::CODEX32_SHARE => {
            let (k, set, index) = codex32_share_header(r)?;
            Some(Name::string(&four(field::CODEX32_KEY)?, k, set, index))
        }
        _ => None,
    }
}

/// Everything a vault read as `reads` holds that a backup may write, each once.
#[must_use]
pub fn vault_holds(reads: &[VaultRecord]) -> Vec<KnownRecord> {
    let mut all: Vec<(Text, KnownRecord)> = reads
        .iter()
        .filter_map(|x| x.held.as_ref())
        .map(|h| (h.to_text(), h.clone()))
        .collect();
    all.sort_unstable_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
    all.dedup_by(|a, b| a.0 == b.0);
    all.into_iter().map(|x| x.1).collect()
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
    out.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::{Known, KnownRecord, Name, Unread};
    use faraday_text::Text;

    /// Invariant: What is known of a vault's record is read back as it was written, for every kind of name and everything that can be known of its secret, so what is asked of a vault after a lock is what stood before it.
    /// Regression: A kind of name, or "not known", was written with one letter and read as another or not at all, so after a lock a vault lacking part of the plan read as holding it.
    /// Owner: app
    #[test]
    fn what_is_known_of_a_record_is_read_back_after_a_lock() {
        let names = || {
            [
                Name::key("73c5da0a", false),
                Name::key("73c5da0a", true),
                Name::passphrase("73c5da0a"),
                Name::string("73c5da0a", 2, *b"NAME", b'A'),
                Name::wallet("same"),
                Name::share("same", 12, "digest"),
                Name::plan("same", "digest"),
            ]
        };
        let known = [
            Known::Plans,
            Known::Another,
            Known::Unknown(Unread::NoKey),
            Known::Unknown(Unread::FewStrings),
        ];
        for known in known {
            for (i, name) in names().into_iter().enumerate() {
                let mut record = KnownRecord::of(name, known);
                record.loaded = i % 2 == 0;
                record.beside = i % 2 == 1;
                record.wallets = ["one", "*"].into_iter().take(i % 3).map(Text::of).collect();
                let text = record.to_text();
                let read = KnownRecord::read(&text);
                assert!(read.is_some_and(|r| r == record), "{:?}", text.as_str());
            }
        }
    }
}

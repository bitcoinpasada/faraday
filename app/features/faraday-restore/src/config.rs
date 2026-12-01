//! A multisig config or one share of it, read and merged (`main`'s `restore.rs`: `parts`,
//! `is_path`, `merge`). Nothing here is secret: a config holds fingerprints, derivations and
//! extended public keys, kept as `Text`, which wipes on drop.

use core::fmt::Write as _;

use faraday_bip::keys::Network;
use faraday_bip::multisig_config;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::Public;
use faraday_text::Text;

/// What one multisig config file, whole or a share, says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigParts {
    /// `Name:`.
    pub name: Option<Text>,
    /// `Policy: M of N`.
    pub m: usize,
    /// The N of the policy.
    pub n: usize,
    /// `Format:`, P2SH when the file has none (F263).
    pub format: Text,
    /// Each key line: fingerprint, the derivation in force, the xpub.
    pub keys: Vec<(Text, Text, Text)>,
}

/// The longest `Derivation:` value read: a BIP-32 path at its deepest, `m` and 255 steps of
/// `/2147483647h`. Each key line keeps a copy of the derivation in force, so a longer one is
/// refused rather than copied fifteen times.
const MAX_DERIVATION_LEN: usize = 1 + 255 * 12;

/// BIP-341's unspendable internal key, a Taproot multisig's.
const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// Whether `v` is a derivation path as Faraday's own sheets write one: empty (a share without a
/// `Derivation:` line has none), `m` or `m/`, or an optional lowercase `m/` followed by 1 to 255
/// steps separated by single `/`. A step is ASCII digits only, with no leading zero unless it is
/// `0`, a value below 2^31 and at most one trailing `'` or `h`. Anything else is refused, so the
/// value is written into the rebuilt wallet as read.
fn is_path(v: &str) -> bool {
    if matches!(v, "" | "m" | "m/") {
        return true;
    }
    let body = v.strip_prefix("m/").unwrap_or(v);
    let steps = body.split('/');
    steps.clone().count() <= 255
        && steps.into_iter().all(|step| {
            let digits = step.strip_suffix(['\'', 'h']).unwrap_or(step);
            !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit())
                && (digits == "0" || !digits.starts_with('0'))
                && digits.len() <= 10
                && digits.parse::<u64>().is_ok_and(|n| n < 1 << 31)
        })
}

/// Reads a multisig config's lines without requiring every key. A policy of more than
/// [`multisig_config::MAX_KEYS`] keys, more key lines than the policy names, a sixteenth key
/// line or a derivation longer than a BIP-32 path can be is refused, so a long file costs no
/// more than a wallet does.
#[must_use]
pub fn parts(text: &str) -> Option<ConfigParts> {
    let mut name = None;
    let mut policy = None;
    let mut format = None;
    let mut derivation = Text::default();
    let mut keys = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, v) = line.split_once(':')?;
        let (k, v) = (k.trim(), v.trim());
        match Text::ascii_lowercase(k).as_str() {
            "name" => name = Some(Text::of(v)),
            "policy" => {
                let (m, n) = v.split_once(" of ")?;
                policy = Some((m.trim().parse().ok()?, n.trim().parse().ok()?));
            }
            "format" => format = Some(Text::of(v)),
            "derivation" => {
                if v.len() > MAX_DERIVATION_LEN || !is_path(v) {
                    return None;
                }
                derivation = Text::of(v);
            }
            fp if fp.len() == 8 && fp.chars().all(|c| c.is_ascii_hexdigit()) => {
                if keys.len() == multisig_config::MAX_KEYS {
                    return None;
                }
                // One extended public key, as a Coldcard file reads it.
                faraday_bip::slip132::decode(v).ok()?;
                keys.push((Text::of(fp), derivation.clone(), Text::of(v)));
            }
            _ => {}
        }
    }
    let (m, n) = policy?;
    if keys.is_empty() || n > multisig_config::MAX_KEYS || keys.len() > n {
        return None;
    }
    Some(ConfigParts {
        name,
        m,
        n,
        format: format.unwrap_or_else(|| Text::of("P2SH")),
        keys,
    })
}

/// Whether a config holds fewer keys than its policy names: a share.
#[must_use]
pub fn is_share(text: &str) -> bool {
    parts(text).is_some_and(|p| p.keys.len() < p.n)
}

/// What a set of shares adds up to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    /// The quorum and size, from the shares.
    pub m: usize,
    /// Keys in the wallet.
    pub n: usize,
    /// The fingerprints in hand.
    pub have: Vec<Text>,
    /// The whole config, once every key is in hand.
    pub whole: Option<Text>,
    /// The `Name:` the shares carry, as written: untrusted.
    pub name: Option<Text>,
}

/// Why shares do not merge.
#[derive(Public, PartialEq, Eq)]
pub enum MergeRefusal {
    /// A text is not a multisig config.
    NotMultisig,
    /// A share names this fingerprint twice: it does not say which is the wallet's.
    KeyTwice(Text),
    /// The shares disagree on the quorum, the format, the name, or on a fingerprint's key, or
    /// hold more keys than the policy names: they are of different wallets.
    TheseShares,
    /// There is no share.
    NoShares,
}

/// Room for the lines of `keys` in a rebuilt text, so it is written once and never regrown.
fn keys_size(keys: &[(Text, Text, Text)]) -> usize {
    keys.iter()
        .map(|(fp, d, x)| fp.len() + d.len() + x.len() + 24)
        .sum()
}

/// A derivation as written, `'` and `h` alike, for comparing two.
fn same_derivation(a: &str, b: &str) -> bool {
    let norm = |d: &str| -> Text {
        d.trim()
            .chars()
            .map(|c| {
                if c == '\'' {
                    'h'
                } else {
                    c.to_ascii_lowercase()
                }
            })
            .collect()
    };
    norm(a) == norm(b)
}

/// Merges shares of one wallet. Shares that disagree on the quorum, the format or the name
/// (where both carry one), that hold more keys than the policy names, or that give one
/// fingerprint two xpubs or two derivations, are refused: sheets of two wallets are never
/// combined. So is a share that names one fingerprint twice.
///
/// # Errors
///
/// [`MergeRefusal`] says which of those it is.
pub fn merge<T: AsRef<str>>(texts: &[T]) -> Result<Merged, MergeRefusal> {
    let mut all: Option<ConfigParts> = None;
    for t in texts {
        let p = parts(t.as_ref()).ok_or(MergeRefusal::NotMultisig)?;
        for (i, k) in p.keys.iter().enumerate() {
            if p.keys[..i].iter().any(|x| x.0.eq_ignore_ascii_case(&k.0)) {
                return Err(MergeRefusal::KeyTwice(Text::lowercase(&k.0)));
            }
        }
        match all.as_mut() {
            None => all = Some(p),
            Some(a) => {
                if a.m != p.m || a.n != p.n || !a.format.eq_ignore_ascii_case(&p.format) {
                    return Err(MergeRefusal::TheseShares);
                }
                match (&a.name, &p.name) {
                    (Some(x), Some(y)) if x.trim() != y.trim() => {
                        return Err(MergeRefusal::TheseShares);
                    }
                    (None, Some(_)) => a.name = p.name.clone(),
                    _ => {}
                }
                for k in p.keys {
                    let same_fp = || a.keys.iter().filter(|x| x.0.eq_ignore_ascii_case(&k.0));
                    if same_fp().any(|x| x.2 == k.2 && same_derivation(&x.1, &k.1)) {
                        continue;
                    }
                    if same_fp().next().is_some() || a.keys.len() >= a.n {
                        return Err(MergeRefusal::TheseShares);
                    }
                    a.keys.push(k);
                }
            }
        }
    }
    let a = all.ok_or(MergeRefusal::NoShares)?;
    let have: Vec<Text> = a.keys.iter().map(|k| Text::lowercase(&k.0)).collect();
    // A Taproot multisig's sheets rebuild its descriptor: Coldcard's config has no Taproot
    // format.
    if a.format.eq_ignore_ascii_case("P2TR") {
        let whole = (a.keys.len() >= a.n).then(|| {
            let size = keys_size(&a.keys) + NUMS.len() + 48;
            let mut out = Text::with_room(size);
            let _ = write!(out, "tr({NUMS},sortedmulti_a({},", a.m);
            for (i, (fp, d, x)) in a.keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let path: Text = d
                    .trim_start_matches("m/")
                    .chars()
                    .map(|c| if c == '\'' { 'h' } else { c })
                    .collect();
                let fp = Text::lowercase(fp);
                if path.is_empty() || path == "m" {
                    let _ = write!(out, "[{}]{}/<0;1>/*", &*fp, &**x);
                } else {
                    let _ = write!(out, "[{}/{}]{}/<0;1>/*", &*fp, &*path, &**x);
                }
            }
            out.push_str("))");
            out
        });
        return Ok(Merged {
            m: a.m,
            n: a.n,
            have,
            whole,
            name: a.name,
        });
    }
    let whole = (a.keys.len() >= a.n).then(|| {
        let size =
            keys_size(&a.keys) + a.name.as_ref().map_or(0, |n| n.len() + 8) + a.format.len() + 128;
        let mut out = Text::with_room(size);
        out.push_str("# Multisig config rebuilt by Faraday from its shares\n");
        if let Some(n) = &a.name {
            let _ = writeln!(out, "Name: {}", &**n);
        }
        let _ = write!(out, "Policy: {} of {}\nFormat: {}\n", a.m, a.n, &*a.format);
        for (fp, d, x) in &a.keys {
            let _ = write!(out, "\nDerivation: {}\n{}: {}\n", &**d, &**fp, &**x);
        }
        out
    });
    Ok(Merged {
        m: a.m,
        n: a.n,
        have,
        whole,
        name: a.name,
    })
}

/// Whether two of a policy's keys name one fingerprint: one seed at two of its keys, which
/// [`merge`] cannot tell apart from sheets of two wallets and refuses. A lookup.
#[must_use]
pub fn repeats_a_seed(policy: &faraday_bip::policy::WalletPolicy) -> bool {
    let fps: Vec<_> = policy
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .collect();
    fps.iter().enumerate().any(|(i, f)| fps[..i].contains(f))
}

/// Costs what `parse` and `read_wallet` cost. Whether the rebuilt text reads as a wallet.
#[must_use]
pub fn readable(c: &Compute, whole: &str) -> bool {
    multisig_config::parse(c, whole).is_ok()
        || faraday_intake::wallet::read_wallet(c, whole).is_ok()
}

/// Costs a parse of the wallet and four address derivations. Whether `texts`, a whole config or
/// some sheets of a split backup, rebuild `wallet` as Restore rebuilds it ([`merge`], then
/// `read_wallet`): the rebuilt wallet's first receive and change addresses on `network` are the
/// wallet's own.
#[must_use]
pub fn rebuilds(
    c: &Compute,
    network: Network,
    wallet: &WalletPolicy,
    texts: &[impl AsRef<str>],
) -> bool {
    let Some(whole) = merge(texts).ok().and_then(|m| m.whole) else {
        return false;
    };
    let Ok(back) = faraday_intake::wallet::read_wallet(c, &whole) else {
        return false;
    };
    [false, true].into_iter().all(|change| {
        match (
            wallet.address_at(c, network, change, 0),
            back.address_at(c, network, change, 0),
        ) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
    })
}

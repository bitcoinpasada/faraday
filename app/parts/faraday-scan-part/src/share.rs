//! The multisig config a file may be, read without requiring every key: only to tell a share (fewer keys than its policy names) from a whole wallet (`main`'s `restore::parts` and `is_share`).

use faraday_bip::multisig_config;
use faraday_text::Text;

/// The longest `Derivation:` value read: a BIP-32 path at its deepest,
/// `m` and 255 steps of `/2147483647h`.
const MAX_DERIVATION_LEN: usize = 1 + 255 * 12;

/// Whether `v` is a derivation path as Faraday's own sheets write one:
/// empty (a share without a `Derivation:` line has none), `m` or `m/`, or
/// an optional lowercase `m/` followed by 1 to 255 steps separated by single
/// `/`. A step is ASCII digits only, with no leading zero unless it is `0`,
/// a value below 2^31 and at most one trailing `'` or `h`. Anything else
/// is refused.
fn is_path(v: &str) -> bool {
    if v.len() > MAX_DERIVATION_LEN {
        return false;
    }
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

/// How many keys a multisig config's lines hold and how many its policy names, read without
/// requiring every key. A policy of more than [`multisig_config::MAX_KEYS`] keys, more key lines
/// than the policy names, a sixteenth key line or a derivation that is no BIP-32 path is refused,
/// so a long file costs no more than a wallet does.
fn keys_of(text: &str) -> Option<(usize, usize)> {
    let mut named = None;
    let mut keys = 0;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, v) = line.split_once(':')?;
        let (k, v) = (k.trim(), v.trim());
        match Text::ascii_lowercase(k).as_str() {
            "policy" => {
                let (m, n) = v.split_once(" of ")?;
                let _: usize = m.trim().parse().ok()?;
                named = Some(n.trim().parse().ok()?);
            }
            "derivation" if !is_path(v) => return None,
            fp if fp.len() == 8 && fp.chars().all(|c| c.is_ascii_hexdigit()) => {
                if keys == multisig_config::MAX_KEYS {
                    return None;
                }
                // One extended public key, as a Coldcard file reads it.
                faraday_bip::slip132::decode(v).ok()?;
                keys += 1;
            }
            _ => {}
        }
    }
    let n = named?;
    (keys > 0 && n <= multisig_config::MAX_KEYS && keys <= n).then_some((keys, n))
}

/// Whether a config holds fewer keys than its policy names: a share.
pub fn is_share(text: &str) -> bool {
    keys_of(text).is_some_and(|(keys, n)| keys < n)
}

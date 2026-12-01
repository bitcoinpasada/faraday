//! The account keys a slot takes, and the rules each must meet: its origin given, at the kind's
//! derivation, on its network's coin type, under the kind's script (`main`'s `create.rs`,
//! `read_keys`, `key_for_slot`, `key_of_wallet`, `at_kind`).
//!
//! A key is public text, `[fingerprint/path]xpub`. A bare xpub without its origin is refused
//! everywhere: its path would be a guess.

use faraday_bip::keys::{Network, ScriptType};
use faraday_bip::policy::{PolicyKey, WalletPolicy};
use faraday_bip::slip132;
use faraday_intake::wallet::network_of_key;
use faraday_kernel::Public;
use faraday_text::Text;

use crate::kind::NewKind;

/// The longest xpub typed into a slot's field, in bytes (`main` took 400 characters).
pub const XPUB_MOST: usize = 400;

/// Why a cosigner's key is refused (03 §9.3).
#[derive(Public, PartialEq, Eq)]
pub enum CosignerRefusal {
    /// The text holds no key the kind could take.
    NoKey,
    /// The key has no origin, `[fingerprint/path]`: its path would be a guess.
    OriginMissing,
    /// The key's origin is at a path other than the kind's: the path it names.
    OtherPath { path: Text },
    /// The key's version names another script than the kind's: the path it names.
    OtherScript { path: Text },
    /// The key's path has the coin type of another network than its xpub's.
    OtherCoin,
    /// A descriptor that holds several keys, or none, does not choose one: how many it holds.
    NotOneKey { holds: usize },
    /// Two slots hold the same key, whatever their origins.
    SameKeyTwice,
}

/// The account key in a file, if the file is one: the first of [`read_keys`].
#[must_use]
pub fn read_key(text: &str) -> Option<Text> {
    read_keys(text).into_iter().next()
}

/// Every account key a file offers, as `[fingerprint/path]xpub`: a BIP 129 key record whose
/// signature is the key's; Coldcard's multisig key file and generic export; a single-key file
/// (Cobo's, Keystone's, Coldcard's for Wasabi); or `[fingerprint/path]xpub` on lines of their
/// own.
#[must_use]
pub fn read_keys(text: &str) -> Vec<Text> {
    if faraday_bip::bsms::is_signer_record(text) {
        return faraday_bip::bsms::SignerRecord::parse(text)
            .ok()
            .filter(|r| r.verify().is_ok())
            .map(|r| Text::of(&r.key.key_text()))
            .into_iter()
            .collect();
    }
    if text.trim_start().starts_with('{') {
        // A single-key file: its one key.
        if let Ok(v) = faraday_bip::json::parse(text)
            && let Some(read) = faraday_intake::single_key::read(&v)
        {
            return read
                .ok()
                .and_then(|k| PolicyKey::parse(&k.key).ok())
                .map(|k| Text::of(&k.key_text()))
                .into_iter()
                .collect();
        }
        // Coldcard's multisig key file or generic export.
        return faraday_bip::coldcard::cosigner_keys(text)
            .iter()
            .map(|k| Text::of(k))
            .collect();
    }
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| match slip132::key_line(l) {
            Some(read) => PolicyKey::parse(&read.ok()?.text).ok(),
            None => PolicyKey::parse(l).ok(),
        })
        .map(|k| Text::of(&k.key_text()))
        .collect()
}

/// A cosigner's account key as typed or pasted: `[fingerprint/path]xpub` or the xpub alone, in
/// any of its SLIP-132 forms whose script type agrees with the purpose in its path, with or
/// without a `/<0;1>/*` tail. Returns it as a descriptor writes it (`main`'s
/// `seeds::cosigner_key`).
#[must_use]
pub fn typed_key(text: &str) -> Option<Text> {
    let t: Text = text.chars().filter(|c| !c.is_whitespace()).collect();
    let t = t.split_once("/<").map_or(t.as_str(), |(a, _)| a);
    let t = t
        .strip_suffix("/0/*")
        .or_else(|| t.strip_suffix("/*"))
        .unwrap_or(t);
    let line = slip132::key_line(t)?.ok()?;
    PolicyKey::parse(&line.text)
        .ok()
        .map(|k| Text::of(&k.key_text()))
}

/// The path of an account key `[fingerprint/path]xpub`, as its origin writes it; `None` for a
/// key with no origin.
#[must_use]
pub fn origin_path(key: &str) -> Option<&str> {
    key.get(key.find('/')? + 1..key.find(']')?)
}

/// Purpose, and for BIP-48 the script type: what a derivation path says apart from its coin
/// type and account.
fn path_shape(path: &str) -> Option<Text> {
    let steps: Vec<Text> = path
        .trim_start_matches('m')
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| Text::of(s.trim_end_matches(['h', '\'', 'H'])))
        .collect();
    match steps.first().map(Text::as_str) {
        Some("48") => steps
            .get(3)
            .map(|t| faraday_text::text!("48/{}", t.as_str())),
        Some(p) => Some(Text::of(p)),
        None => None,
    }
}

/// Whether an account key's path has the coin type of its xpub's network: 0 for an `xpub`, 1
/// for a `tpub`. `m/45'` has no coin type. A key with no origin has none to agree.
fn coin_agrees(key: &str) -> bool {
    let Some(path) = origin_path(key) else {
        return false;
    };
    if path_shape(path).as_deref() == Some("45") {
        return true;
    }
    let xpub = key
        .get(key.find(']').map_or(0, |i| i + 1)..)
        .unwrap_or_default();
    let coin = if xpub.starts_with("xpub") {
        "0"
    } else if xpub.starts_with("tpub") {
        "1"
    } else {
        return false;
    };
    path.split('/')
        .nth(1)
        .map(|s| s.trim_end_matches(['h', '\'', 'H']))
        == Some(coin)
}

/// Whether an account key `[fingerprint/path]xpub` is at a `kind` wallet's derivation, any
/// account and any network, or, when the creation takes BIP-87's path (`bip87`), at BIP-87's
/// and no other: its path leaves the script to the descriptor, and every key of the wallet is at
/// it. A key with no origin is at none.
#[must_use]
pub fn at_kind(kind: NewKind, key: &str, bip87: bool) -> bool {
    let want = path_shape(&kind.path(Network::Mainnet));
    let shape = origin_path(key).and_then(path_shape);
    want.is_some()
        && if bip87 && kind.has_bip87() {
            shape.as_deref() == Some("87")
        } else {
            shape == want
        }
}

/// The script type a `kind` wallet's keys are written under.
fn kind_script(kind: NewKind) -> ScriptType {
    match kind {
        NewKind::NativeSegwit | NewKind::Multi => ScriptType::NativeSegwit,
        NewKind::NestedSegwit | NewKind::MultiNested => ScriptType::NestedSegwit,
        NewKind::Legacy | NewKind::MultiLegacy => ScriptType::Legacy,
        NewKind::Taproot | NewKind::TapMulti | NewKind::MuSig => ScriptType::Taproot,
    }
}

/// Whether every key in a file whose version is SLIP-132's names the script type of a `kind`
/// wallet: a `zpub` fills a native SegWit slot and no other.
fn named_agrees(kind: NewKind, text: &str) -> bool {
    use slip132::Script;
    let around = match kind {
        NewKind::NativeSegwit => Script::NativeSegwit,
        NewKind::NestedSegwit => Script::NestedSegwit,
        NewKind::Legacy => Script::Legacy,
        NewKind::Multi => Script::NativeMultisig,
        NewKind::MultiNested => Script::NestedMultisig,
        NewKind::MultiLegacy => Script::LegacyMultisig,
        NewKind::Taproot | NewKind::TapMulti | NewKind::MuSig => Script::Taproot,
    };
    text.lines()
        .filter_map(slip132::key_line)
        .filter_map(Result::ok)
        .all(|k| slip132::agrees(k.named, around))
}

/// The key in a file for a slot of a `kind` wallet, or why there is none: of the keys the file
/// offers, the first with its origin at the kind's derivation (any account; with `bip87`,
/// BIP-87's instead), its path's coin type that of its xpub's network, and in a file of one key
/// a SLIP-132 version, where it has one, naming the kind's script type. A key with no origin, or
/// at another path, is never taken for the slot: its path would be a guess.
///
/// # Errors
/// [`CosignerRefusal`], as above.
pub fn key_for_slot(kind: NewKind, bip87: bool, text: &str) -> Result<Text, CosignerRefusal> {
    let keys = read_keys(text);
    if let Some(k) = keys
        .iter()
        .find(|k| at_kind(kind, k, bip87) && coin_agrees(k))
    {
        if keys.len() == 1 && !named_agrees(kind, text) {
            let path = Text::of(origin_path(k).unwrap_or_default());
            return Err(CosignerRefusal::OtherScript { path });
        }
        return Ok(k.clone());
    }
    match keys.as_slice() {
        [k] => Err(match origin_path(k) {
            None => CosignerRefusal::OriginMissing,
            Some(path) if !at_kind(kind, k, bip87) => CosignerRefusal::OtherPath {
                path: Text::of(path),
            },
            Some(_) => CosignerRefusal::OtherCoin,
        }),
        _ => Err(CosignerRefusal::NoKey),
    }
}

/// The one key a wallet description offers for a slot of a `kind` wallet, with the network its
/// xpub is on (`current` naming which test network a `tpub` is), or why it does not: the
/// description names exactly one key, with its fingerprint and path, under the kind's script
/// type at the kind's derivation (any account), its path's coin type that of its network.
///
/// # Errors
/// [`CosignerRefusal`], as above.
pub fn key_of_wallet(
    kind: NewKind,
    bip87: bool,
    policy: &WalletPolicy,
    current: Network,
) -> Result<(Text, Network), CosignerRefusal> {
    let [key] = policy.keys() else {
        return Err(CosignerRefusal::NotOneKey {
            holds: policy.keys().len(),
        });
    };
    let text = Text::of(&key.key_text());
    let (Some(_), Some(path)) = (key.fingerprint(), origin_path(&text)) else {
        return Err(CosignerRefusal::OriginMissing);
    };
    if !at_kind(kind, &text, bip87) {
        return Err(CosignerRefusal::OtherPath {
            path: Text::of(path),
        });
    }
    if kind_script(kind) != policy.script_type() {
        return Err(CosignerRefusal::OtherScript {
            path: Text::of(path),
        });
    }
    let net = network_of_key(key, current);
    let coin = path
        .split('/')
        .nth(1)
        .map(|s| s.trim_end_matches(['h', '\'', 'H']));
    if path_shape(path).as_deref() != Some("45")
        && coin != Some(faraday_text::Text::num(u64::from(net.coin_type())).as_str())
    {
        return Err(CosignerRefusal::OtherCoin);
    }
    Ok((text, net))
}

/// The network a cosigner's key text is on, `current` naming which test network a `tpub` is.
#[must_use]
pub fn network_of_text(key: &str, current: Network) -> Option<Network> {
    PolicyKey::parse(key)
        .ok()
        .map(|p| network_of_key(&p, current))
}

//! The account key files that go out with a wallet's public files (`main`'s `account_key_files`):
//! for each key of a wallet of several keys whose seed is loaded here, its account key, and its
//! signed BIP 129 key record where the wallet has one. A cosigner's key not loaded here has
//! neither: its account key is in the descriptor. The Public files sheet offers each by itself,
//! with its code.

use faraday_bip::bitcoin::bip32::ChildNumber;
use faraday_bip::keys::{Fingerprint, MultisigScriptType};
use faraday_bip::origin::Path;
use faraday_bip::policy::{PolicyKey, Template, WalletPolicy, Wrapper};
use faraday_kernel::session::{WalletView, kind_line};
use faraday_kernel::{Ctx, PublicCode};
use faraday_keys::Keys;
use faraday_strings::EN;
use faraday_text::{Text, text};

/// What kind of wallet the key is a key of, by name: Create's, else the wallet's shape.
fn kind_name(policy: &WalletPolicy) -> Text {
    match policy.template() {
        Template::Multi { wrapper, .. } => Text::of(match wrapper {
            Wrapper::Wsh => EN.create_multisig_native,
            Wrapper::ShWsh => EN.create_multisig_nested,
            Wrapper::Sh => EN.create_multisig_legacy,
        }),
        Template::Tree if policy.tapscript_quorum().is_some() => {
            Text::of(EN.create_multisig_taproot)
        }
        Template::MuSig => Text::of(EN.create_all_keys_musig2),
        _ => kind_line(policy, &EN),
    }
}

/// The script and whether the path is BIP-87's, of a key that stands at Create's own account.
type Standard = (MultisigScriptType, bool);

/// A key of the wallet whose seed is loaded here.
struct Here<'a> {
    place: usize,
    key: &'a PolicyKey,
    fp: Fingerprint,
}

/// The keys of wallet `w` whose seeds are loaded here, one a seed: none for a wallet of one key
/// or a silent payments wallet. A lookup.
fn here<'a>(w: &'a WalletView, keys: &Keys) -> Vec<Here<'a>> {
    let policy = &w.policy;
    let mut out: Vec<Here<'a>> = Vec::new();
    if policy.silent().is_some() || policy.keys().len() < 2 {
        return out;
    }
    for key in policy.keys() {
        let Some(fp) = key
            .fingerprint()
            .filter(|f| !out.iter().any(|h| h.fp == *f))
        else {
            continue;
        };
        if let Some(place) = keys.position(fp) {
            out.push(Here { place, key, fp });
        }
    }
    out
}

/// Key `fp` of `w`, whose seed is loaded here, as a lookup: unlike [`here`] a wallet of one key has
/// it too, for a key's details' own Show xpub QR and Xpub file (`main`'s `wallet_key`, which any
/// wallet but a silent payments wallet answers). The sheet's rows stay [`here`]'s.
fn held<'a>(w: &'a WalletView, keys: &Keys, fp: [u8; 4]) -> Option<Here<'a>> {
    if w.policy.silent().is_some() {
        return None;
    }
    let key = w
        .policy
        .keys()
        .iter()
        .find(|k| k.fingerprint().is_some_and(|f| f.0 == fp))?;
    let fp = key.fingerprint()?;
    Some(Here {
        place: keys.position(fp)?,
        key,
        fp,
    })
}

/// Whether a key with this fingerprint is one of `w`'s loaded here, whose files the sheet offers.
/// A lookup.
pub(crate) fn is_here(w: &WalletView, keys: &Keys, fp: [u8; 4]) -> bool {
    here(w, keys).iter().any(|h| h.fp.0 == fp)
}

/// Costs a key derivation the first time. The script and path of `h` where it stands at account 0
/// of a `wsh` or `sh(wsh)` multisig, on BIP-48's path or BIP-87's as its own path is: only such a
/// key has a BIP 129 key record or an account code.
fn standard(cx: &Ctx<'_>, keys: &Keys, policy: &WalletPolicy, h: &Here<'_>) -> Option<Standard> {
    let script = match policy.template() {
        Template::Multi {
            wrapper: Wrapper::Wsh,
            ..
        } => MultisigScriptType::NativeSegwit,
        Template::Multi {
            wrapper: Wrapper::ShWsh,
            ..
        } => MultisigScriptType::NestedSegwit,
        _ => return None,
    };
    let bip87 = h.key.path().and_then(|p| p.into_iter().next().copied())
        == Some(ChildNumber::Hardened { index: 87 });
    let own = keys
        .multisig_account(cx.compute, h.place, script, 0, bip87)?
        .ok()?;
    (own.xpub == *h.key.xpub() && Some(&own.path) == h.key.path()).then_some((script, bip87))
}

/// Costs a key derivation the first time, and a signature. The BIP 129 key record of `h`, signed
/// by the key.
fn record(cx: &Ctx<'_>, keys: &Keys, h: &Here<'_>, (script, bip87): Standard) -> Option<Text> {
    keys.bsms_record(
        cx.compute,
        h.place,
        script,
        0,
        bip87,
        &text!("Faraday key {}", faraday_keys::fp_text(h.fp).as_str()), // not wording: the record's description, as Create writes it
    )
}

/// The account key's file: its comment line, then the key as the descriptor writes it.
fn key_file(policy: &WalletPolicy, h: &Here<'_>) -> (String, Vec<u8>) {
    let fp = faraday_keys::fp_text(h.fp);
    let fp = fp.as_str();
    let file = text!(
        "# Account xpub {fp}, {}\n{}\n",
        &*kind_name(policy),
        &*h.key.key_text()
    );
    (format!("xpub-{fp}.txt"), file.as_bytes().to_vec())
}

/// The signed key record's file.
fn record_file(h: &Here<'_>, record: &Text) -> (String, Vec<u8>) {
    let name = format!("xpub-{}-bsms.txt", faraday_keys::fp_text(h.fp).as_str());
    (name, record.as_bytes().to_vec())
}

/// Costs a key derivation and a signature per key held here. The account key files of wallet
/// `w`, by name: none for a wallet of one key or a silent payments wallet.
pub(crate) fn account_key_files(w: &WalletView, cx: &Ctx<'_>) -> Vec<(String, Vec<u8>)> {
    let keys = cx.view.session.keys();
    let mut out = Vec::new();
    for h in here(w, keys) {
        out.push(key_file(&w.policy, &h));
        if let Some(record) =
            standard(cx, keys, &w.policy, &h).and_then(|s| record(cx, keys, &h, s))
        {
            out.push(record_file(&h, &record));
        }
    }
    out
}

/// Costs a key derivation per key held here, the first time. The keys of `w` whose files the sheet
/// offers: each one's fingerprint and whether it has a signed record.
pub(crate) fn key_rows(w: &WalletView, cx: &Ctx<'_>) -> Vec<([u8; 4], bool)> {
    let keys = cx.view.session.keys();
    here(w, keys)
        .iter()
        .map(|h| (h.fp.0, standard(cx, keys, &w.policy, h).is_some()))
        .collect()
}

/// Costs a key derivation, and a signature for the record. The file of the key `fp` of `w`: its
/// account key, or its signed record.
pub(crate) fn one_key_file(
    w: &WalletView,
    fp: [u8; 4],
    signed: bool,
    cx: &Ctx<'_>,
) -> Option<(String, Vec<u8>)> {
    let keys = cx.view.session.keys();
    let h = held(w, keys, fp)?;
    if !signed {
        return Some(key_file(&w.policy, &h));
    }
    let at = standard(cx, keys, &w.policy, &h)?;
    Some(record_file(&h, &record(cx, keys, &h, at)?))
}

/// The line that names a key under its code: its fingerprint, the kind of wallet and its path.
fn key_label(policy: &WalletPolicy, h: &Here<'_>) -> Text {
    let fp = faraday_keys::fp_text(h.fp);
    let kind = kind_name(policy);
    match h.key.path().filter(|p| !p.is_empty()) {
        Some(p) => Text::fill(
            EN.key_label_key_kind_path,
            &[fp.as_str(), &kind, &text!("{}", Path::from(p))],
        ),
        None => Text::fill(EN.key_label_key, &[fp.as_str(), &kind]),
    }
}

/// Costs a key derivation, and a signature for the record. The code of the key `fp` of `w`
/// (`main`'s `Code::WalletKey` and `Code::WalletKeyBsms`): its account key, as the
/// `ur:crypto-account` SeedSigner shows where it is a `wsh` multisig's at account 0, or its
/// signed record.
pub(crate) fn key_code(
    w: &WalletView,
    fp: [u8; 4],
    signed: bool,
    cx: &Ctx<'_>,
) -> Option<PublicCode> {
    let keys = cx.view.session.keys();
    let h = held(w, keys, fp)?;
    let at = standard(cx, keys, &w.policy, &h);
    let name = faraday_keys::fp_text(h.fp);
    let name = name.as_str();
    let label = key_label(&w.policy, &h);
    let spends = Text::of(EN.code_view_public_spends);
    let code = |title, text, key, file, lines| PublicCode {
        title,
        text,
        key,
        parts: false,
        whole: false,
        caution: None,
        wallet: None,
        name: file,
        lines,
    };
    if signed {
        return Some(code(
            Text::fill(EN.code_view_key_bsms, &[name]),
            record(cx, keys, &h, at?)?,
            None,
            text!("xpub-{name}-bsms.png"),
            vec![label, Text::of(EN.code_view_bip_129_key), spends],
        ));
    }
    let account = match at {
        Some((MultisigScriptType::NativeSegwit, bip87)) => keys
            .multisig_account(
                cx.compute,
                h.place,
                MultisigScriptType::NativeSegwit,
                0,
                bip87,
            )
            .and_then(Result::ok)
            .map(|a| {
                let path: Vec<_> = a.path.into_iter().copied().collect();
                let cbor =
                    faraday_qr::registry::account_cbor(a.fingerprint.0, &path, &a.xpub, false);
                faraday_codec::ur::encode_single("crypto-account", &cbor)
            }),
        _ => None,
    };
    Some(code(
        Text::fill(EN.code_view_xpub_kind, &[name, &kind_name(&w.policy)]),
        Text::of(&h.key.key_text()),
        Some(account),
        text!("xpub-{name}.png"),
        vec![label, spends],
    ))
}

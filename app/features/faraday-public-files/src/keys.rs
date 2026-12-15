//! The account key files that go out with a wallet's public files (`main`'s `account_key_files`):
//! for each key of a wallet of several keys whose seed is loaded here, its account key, and its
//! signed BIP 129 key record where the wallet has one. A cosigner's key not loaded here has
//! neither: its account key is in the descriptor.

use faraday_bip::bitcoin::bip32::ChildNumber;
use faraday_bip::keys::MultisigScriptType;
use faraday_bip::policy::{PolicyKey, Template, WalletPolicy, Wrapper};
use faraday_kernel::Ctx;
use faraday_kernel::session::{WalletView, kind_line};
use faraday_keys::{Keys, Spec};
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

/// Costs a key derivation the first time, and a signature. The BIP 129 key record of wallet key
/// `pk`, signed by the key at `place`: only for a `wsh` or `sh(wsh)` multisig, at account 0 on
/// BIP-48's path or BIP-87's, as `pk`'s own path is.
fn record(
    cx: &Ctx<'_>,
    keys: &Keys,
    place: usize,
    policy: &WalletPolicy,
    pk: &PolicyKey,
    fp: &str,
) -> Option<Text> {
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
    let bip87 = pk.path().and_then(|p| p.into_iter().next().copied())
        == Some(ChildNumber::Hardened { index: 87 });
    let spec = if bip87 {
        Spec::Path(
            text!("m/87'/{}'/0'", keys.network().coin_type())
                .parse()
                .ok()?,
        )
    } else {
        Spec::Multisig(script, 0)
    };
    let own = keys.key_text(cx.compute, place, &spec)?.ok()?;
    let own = PolicyKey::parse(&own).ok()?;
    if own.xpub() != pk.xpub() || own.path() != pk.path() {
        return None;
    }
    keys.bsms_record(
        cx.compute,
        place,
        script,
        0,
        bip87,
        &text!("Faraday key {fp}"), // not wording: the record's description, as Create writes it
    )
}

/// Costs a key derivation and a signature per key held here. The account key files of wallet
/// `w`, by name: none for a wallet of one key or a silent payments wallet.
pub(crate) fn account_key_files(w: &WalletView, cx: &Ctx<'_>) -> Vec<(String, Vec<u8>)> {
    let keys = cx.view.session.keys();
    let policy = &w.policy;
    let mut out = Vec::new();
    if policy.silent().is_some() || policy.keys().len() < 2 {
        return out;
    }
    let mut seen = Vec::new();
    for pk in policy.keys() {
        let Some(of) = pk.fingerprint().filter(|f| !seen.contains(f)) else {
            continue;
        };
        let Some(place) = keys.position(of) else {
            continue;
        };
        seen.push(of);
        let fp = faraday_keys::fp_text(of);
        let fp = fp.as_str();
        // not wording: the file's comment line, then the key as the descriptor writes it
        let file = text!(
            "# Account xpub {fp}, {}\n{}\n",
            &*kind_name(policy),
            &*pk.key_text()
        );
        out.push((format!("xpub-{fp}.txt"), file.as_bytes().to_vec()));
        if let Some(record) = record(cx, keys, place, policy, pk, fp) {
            out.push((format!("xpub-{fp}-bsms.txt"), record.as_bytes().to_vec()));
        }
    }
    out
}

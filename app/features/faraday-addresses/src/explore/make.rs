//! **Make a wallet** at the explored path (`main`'s `explore/make.rs` and `make_wallet_at`): the
//! wallet Create would make for a loaded key at a standard single-key account, its first address
//! checked against the key's own before it is added; the session names it and checks it against
//! its keys and the network.

use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath};
use faraday_bip::bitcoin::{Address, CompressedPublicKey, NetworkKind};
use faraday_bip::keys::ScriptType;
use faraday_bip::policy::{Template, WalletPolicy};
use faraday_kernel::session::{AddWallet, WalletSource};
use faraday_kernel::{Ctx, View, WalletId};
use faraday_keys::Spec;
use faraday_text::{Text, text};

use super::state::{AccountOf, MakeWhy};
use crate::accounts::descriptor;

/// The address of `pk` as `script` pays to it on `net`.
pub(crate) fn address_of(
    pk: &CompressedPublicKey,
    script: ScriptType,
    net: faraday_bip::bitcoin::Network,
) -> Address {
    let kind = NetworkKind::from(net);
    let secp = faraday_bip::bitcoin::secp256k1::Secp256k1::verification_only();
    match script {
        ScriptType::NativeSegwit => Address::p2wpkh(pk, net),
        ScriptType::NestedSegwit => Address::p2shwpkh(pk, kind),
        ScriptType::Legacy => Address::p2pkh(*pk, kind),
        ScriptType::Taproot => Address::p2tr(&secp, pk.0.x_only_public_key().0, None, net),
    }
}

/// An account is standard where it has three hardened levels, the purpose the script's and the
/// coin type the network's.
fn standard(account: &DerivationPath, script: ScriptType, coin: u32) -> bool {
    matches!(
        account.as_ref(),
        [
            ChildNumber::Hardened { index: p },
            ChildNumber::Hardened { index: c },
            ChildNumber::Hardened { .. },
        ] if *p == script.purpose() && *c == coin
    )
}

/// The loaded wallet that is a single key of this key's account and script.
fn wallet_of(
    view: &View<'_>,
    fp: faraday_bip::keys::Fingerprint,
    account: &DerivationPath,
    script: ScriptType,
) -> Option<WalletId> {
    view.session
        .wallets()
        .iter()
        .find(|w| {
            let p = &w.policy;
            let [key] = p.keys() else {
                return false;
            };
            matches!(p.template(), Template::Single { .. })
                && p.script_type() == script
                && key.fingerprint() == Some(fp)
                && key.path() == Some(account)
        })
        .map(|w| w.id)
}

/// The wallet already made at this account: a loaded key's standard account that a wallet is.
pub(crate) fn existing(view: &View<'_>, of: &AccountOf) -> Option<WalletId> {
    let (Some(fp), true) = (of.key, of.loaded) else {
        return None;
    };
    let account = of.account.as_str().parse::<DerivationPath>().ok()?;
    let script = of.script.kind();
    let coin = view.session.keys().network().coin_type();
    if standard(&account, script, coin) {
        wallet_of(view, fp, &account, script)
    } else {
        None
    }
}

/// Whether Make a wallet is offered at this account: a loaded key, a standard single-key account,
/// and no wallet of it loaded already.
pub(crate) fn offered(view: &View<'_>, of: &AccountOf) -> bool {
    let (Some(fp), true) = (of.key, of.loaded) else {
        return false;
    };
    let Ok(account) = of.account.as_str().parse::<DerivationPath>() else {
        return false;
    };
    let script = of.script.kind();
    let coin = view.session.keys().network().coin_type();
    standard(&account, script, coin) && wallet_of(view, fp, &account, script).is_none()
}

/// Costs two key derivations, a descriptor parse and an address. The wallet to add at `of`, or why
/// not: a key no longer loaded, a descriptor that does not parse, or a first address that is not the
/// one the key gives at `account/0/0`.
pub(crate) fn prepare(cx: &Ctx<'_>, of: &AccountOf) -> Result<AddWallet, MakeWhy> {
    let keys = cx.view.session.keys();
    let c = cx.compute;
    let place = of
        .key
        .and_then(|fp| keys.position(fp))
        .ok_or(MakeWhy::NotLoaded)?;
    let account: DerivationPath = of
        .account
        .as_str()
        .parse()
        .map_err(|_| MakeWhy::NotLoaded)?;
    let script = of.script.kind();
    let net: faraday_bip::bitcoin::Network = keys.network().into();
    let key = match keys.key_text(c, place, &Spec::Path(account.clone())) {
        Some(Ok(k)) => k,
        _ => return Err(MakeWhy::NotLoaded),
    };
    let d = descriptor(script, key.as_str());
    let policy = WalletPolicy::parse_any(c, d.as_str()).map_err(MakeWhy::Policy)?;
    let path = Text::replaced(&text!("m/{account}"), "'", "h");
    // The first address is checked before the wallet is kept.
    let made = policy.address_at(c, keys.network(), false, 0).ok();
    let mut leaf: Vec<ChildNumber> = account.as_ref().to_vec();
    leaf.extend([ChildNumber::Normal { index: 0 }; 2]);
    let gives = keys
        .xpub_at(c, place, &DerivationPath::from(leaf))
        .map(|x| address_of(&CompressedPublicKey(x.public_key), script, net));
    if made.is_none() || made != gives {
        return Err(MakeWhy::Differs(path));
    }
    Ok(AddWallet {
        policy,
        // The session names the wallet after its key and account.
        name: None,
        source: WalletSource::Made,
    })
}

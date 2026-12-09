//! Coldcard's account export of a test seed, as the device writes one (Coldcard's
//! `docs/generic-wallet-export.md`): a single-sig account with its first receive address, and a
//! silent payments account (BIP-352) beside it where asked. Over the domain crates only.

use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_keys::{Keys, Part, Reveal};
use faraday_text::{Text, text};

use crate::compute;
use crate::psbts::master_on;

/// The export of test seed 1 on `network`: its BIP-84 account, and its silent payments account
/// where `silent`.
pub(crate) fn export_on(network: Network, silent: bool) -> Result<String, Text> {
    let c = compute();
    let m = master_on(0, network)?;
    let coin = network.coin_type();
    let deriv = format!("m/84'/{coin}'/0'");
    let path: DerivationPath = deriv.parse().map_err(|e| text!("{e}"))?;
    let xpub = m.derive(&c, &path).to_xpub(&c);
    let xfp = m.fingerprint();
    let wallet =
        WalletPolicy::from_descriptor(&c, &text!("wpkh([{xfp}/84h/{coin}h/0h]{xpub}/<0;1>/*)"))
            .map_err(|e| text!("{e:?}"))?;
    let first = wallet
        .address_at(&c, network, false, 0)
        .map_err(|e| text!("{e:?}"))?;
    let mut out = format!(
        "{{\"chain\":\"{}\",\"xfp\":\"{xfp}\",\"account\":0,\"bip84\":{{\"name\":\"p2wpkh\",\"deriv\":\"{deriv}\",\"xpub\":\"{xpub}\",\"first\":\"{first}\"}}",
        if coin == 0 { "BTC" } else { "XTN" }
    );
    if silent {
        let mut keys = Keys::on(network, true);
        keys.add_words(&c, crate::test_seeds()[0].words, "test", None)
            .map_err(|e| text!("{e:?}"))?;
        let scan = keys
            .silent_receiver(&c, 0, 0)
            .and_then(|r| r.scan_key(Reveal::OutboxFile(Part::ScanKey)))
            .ok_or_else(|| text!("no scan key"))?;
        out.push_str(&format!(
            ",\"bip352\":{{\"name\":\"p2tr\",\"deriv\":\"m/352'/{coin}'/0'\",\"spscan\":\"{}\"}}",
            scan.as_str()
        ));
    }
    out.push('}');
    Ok(out)
}

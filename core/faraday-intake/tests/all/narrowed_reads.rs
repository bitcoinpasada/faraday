//! The path steps the readers of other wallets' files refuse since they
//! read through the one grammar (`faraday_bip::origin`): a step with a
//! sign or a leading zero, and an upper-case `H` mark, which BIP-380 does
//! not write. Each is tried on a real file with one field changed.

use crate::common::{interop, parse};
use faraday_intake::{caravan, electrum, single_key};

/// Invariant: An Electrum keystore whose derivation has an `H` mark, a signed step or a step with a leading zero is refused; with `'` or `h` it reads as the same wallet.
/// Regression: Electrum's reader took `H` and any digits a parse took, so a path BIP-380 refuses made a wallet's key origin.
/// Owner: domain
#[test]
fn an_electrum_derivation_out_of_the_grammar_is_refused() {
    let text = interop("sparrow/electrum-singlesig-wallet.json");
    let read = electrum::descriptor(&parse(&text)).unwrap();
    let field = "\"m/49'/0'/0'\"";
    assert!(text.contains(field));
    for bad in ["m/49H/0'/0'", "m/49'/+0'/0'", "m/49'/00'/0'"] {
        let file = text.replace(field, &format!("\"{bad}\""));
        assert!(electrum::descriptor(&parse(&file)).is_err(), "{bad}");
    }
    let file = text.replace(field, "\"m/49h/0h/0h\"");
    assert_eq!(electrum::descriptor(&parse(&file)).unwrap(), read);
}

/// Invariant: A Cobo or Keystone file whose account path has an `H` mark, a signed step or a step with a leading zero is refused; with `h` it reads as the same key.
/// Regression: The single-key reader took `H` and any digits a parse took, so a path BIP-380 refuses made the key's origin.
/// Owner: domain
#[test]
fn a_cobo_account_path_out_of_the_grammar_is_refused() {
    let text = interop("sparrow/cobo-singlesig-keystore-1.json");
    let read = single_key::read(&parse(&text)).unwrap().unwrap();
    let field = "\"84'/0'/0'\"";
    assert!(text.contains(field));
    for bad in ["84H/0'/0'", "+84'/0'/0'", "084'/0'/0'"] {
        let file = text.replace(field, &format!("\"{bad}\""));
        assert!(single_key::read(&parse(&file)).unwrap().is_err(), "{bad}");
    }
    let file = text.replace(field, "\"84h/0h/0h\"");
    assert_eq!(single_key::read(&parse(&file)).unwrap().unwrap(), read);
}

/// Invariant: A Caravan config whose key path has a signed step or a step with a leading zero is refused; with no `m/` head it reads as the same wallet.
/// Regression: Caravan's reader passed a key's path through as text, so a path no other reader takes went into the wallet.
/// Owner: domain
#[test]
fn a_caravan_key_path_out_of_the_grammar_is_refused() {
    let text = interop("sparrow/caravan-multisig-export-1.json");
    let read = caravan::descriptor(&parse(&text)).unwrap();
    let field = "\"m/48'/0'/0'/2'\"";
    assert!(text.contains(field));
    for bad in ["m/48'/+0'/0'/2'", "m/48'/00'/0'/2'"] {
        let file = text.replacen(field, &format!("\"{bad}\""), 1);
        assert!(caravan::descriptor(&parse(&file)).is_err(), "{bad}");
    }
    let file = text.replace(field, "\"48'/0'/0'/2'\"");
    assert_eq!(caravan::descriptor(&parse(&file)).unwrap(), read);
}

//! The path steps the readers of other wallets' files refuse since they
//! read through the one grammar (`faraday_bip::origin`): a step with a
//! sign or a leading zero, and an upper-case `H` mark, which BIP-380 does
//! not write. Each is tried on a real file with one field changed.

use crate::common::{interop, parse};
use faraday_intake::electrum;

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

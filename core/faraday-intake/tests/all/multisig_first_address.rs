//! The nine kinds of multisig wallet and their first receive address, as Bitcoin Core derives
//! them from the same descriptor (`tools/vectors/multisig-check`).

use crate::common::{compute, parse, tools_vector};
use faraday_intake::wallet::{first_address, read_wallet};

/// Invariant: Each kind of multisig descriptor Bitcoin Core was asked about (wsh, sh(wsh) and sh, each multi and sortedmulti; tr with multi_a and sortedmulti_a; a wsh miniscript) reads as a wallet whose first receive address is the one Core derives.
/// Regression: A multisig kind is read with its keys in another order or wrapped in another script, so a person is shown an address that is not the wallet's, or a taproot sortedmulti_a wallet's receive line alone is refused as a template it does not support (main fc42643ae)
/// Owner: domain
#[test]
fn the_first_address_of_every_kind_is_the_one_bitcoin_core_derives() {
    let c = compute();
    let v = parse(&tools_vector("multisig-check/vectors.json"));
    let rows = v.as_array().expect("rows");
    assert_eq!(rows.len(), 9);
    for row in rows {
        let name = row.get("name").and_then(|n| n.as_str()).expect("name");
        let descriptor = row
            .get("descriptor")
            .and_then(|n| n.as_str())
            .expect("descriptor");
        let address = row
            .get("address")
            .and_then(|n| n.as_str())
            .expect("address");
        let wallet =
            read_wallet(&c, descriptor).unwrap_or_else(|e| panic!("{name}: {}", &*e.text()));
        let (_, first) = first_address(&c, &wallet).unwrap_or_else(|| panic!("{name}: no address"));
        assert_eq!(&*first, address, "{name}");
    }
}

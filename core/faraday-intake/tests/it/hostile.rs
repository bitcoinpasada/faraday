//! The wallet file reader over damaged copies of the files it reads (`docs/spec/07-tests.md` §7.4),
//! seeded from its fuzz target's corpus.

macro_rules! seed {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../../../fuzz/faraday/corpus/read_wallet/",
            $name
        ))
        .as_slice()
    };
}

/// Invariant: No damaged copy of a wallet file, Caravan, Electrum, a single key, a multisig setup, an addwallet line or a silent payments key, makes the description reader panic or hang.
/// Regression: A reader indexes a field it found by a length or a position past the end of the text it was given.
/// Owner: domain
#[test]
fn hostile_read_wallet() {
    let seeds = [
        seed!("caravan.json"),
        seed!("electrum-multisig.json"),
        seed!("electrum-singlesig.json"),
        seed!("keystone-sp.txt"),
        seed!("multisig-config.txt"),
        seed!("single-key.txt"),
        seed!("specter-diy-addwallet.txt"),
        seed!("unchained.json"),
    ];
    faraday_test_support::sweep("read_wallet", &seeds, |bytes| {
        // As the fuzz target: text alone reaches the reader.
        if let Ok(text) = core::str::from_utf8(bytes) {
            let _ = faraday_intake::wallet::read_wallet(&crate::common::compute(), text);
        }
    });
}

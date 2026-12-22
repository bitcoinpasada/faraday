//! The network rule of the test kit's sticks: a stick written for one network holds nothing of
//! another.

use std::path::Path;

use faraday_bip::keys::Network;
use faraday_testkit_sticks::{TEST_STICK, write};

/// Every file of the test stick written under `out`: its name and its text, lossily.
fn stick(out: &Path) -> Vec<(String, String)> {
    std::fs::read_dir(out.join(TEST_STICK))
        .expect("the stick's folder")
        .map(|e| {
            let e = e.expect("an entry");
            let bytes = std::fs::read(e.path()).expect("a file");
            (
                e.file_name().to_string_lossy().into_owned(),
                String::from_utf8_lossy(&bytes).into_owned(),
            )
        })
        .collect()
}

/// Whether a file of the stick holds `text`, or is named it.
fn holds(files: &[(String, String)], text: &str) -> bool {
    files
        .iter()
        .any(|(name, body)| name == text || body.contains(text))
}

/// Invariant: A stick written for Mainnet over one written for testnet holds the Mainnet wallets alone: no testnet key and not the testnet vault.
/// Regression: Asking for Mainnet keeps testnet keys, or a file of the earlier run stays in the folder, so the Mainnet tour reads a testnet stick.
/// Owner: domain
#[test]
fn a_mainnet_stick_written_over_a_testnet_one_holds_nothing_of_testnet() {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("over");
    write(&out, Network::Testnet).expect("the testnet stick");
    let files = stick(&out);
    assert!(holds(&files, "tpubD") && holds(&files, "vault.kdbx"));
    write(&out, Network::Mainnet).expect("the Mainnet stick");
    let files = stick(&out);
    assert!(holds(&files, "xpub6"), "no xpub on the Mainnet stick");
    assert!(
        holds(&files, "/48h/0h/0h/2h]"),
        "no coin type 0 path on the Mainnet stick"
    );
    assert!(!holds(&files, "tpubD"), "a tpub on the Mainnet stick");
    assert!(!holds(&files, "vault.kdbx"), "the testnet vault stayed");
}

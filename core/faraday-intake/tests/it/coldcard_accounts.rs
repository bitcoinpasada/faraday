//! Coldcard's account export of a single-sig and a silent payments account: the two accounts a
//! person chooses between, and the sentence an export with a damaged one is refused with.

use crate::common::interop;
use faraday_intake::wallet::{Refusal, coldcard_accounts, read_wallet};
use faraday_strings::EN;
use faraday_text::Text;

/// Invariant: Coldcard's export of a single-sig and a silent payments account gives both, named "BIP-84" and "BIP-352", and an export of single-sig accounts alone gives one; an export with either account damaged is refused with that account's sentence, and other text is no such export.
/// Regression: A damaged account was dropped and the other given alone, or the refusal named neither account.
/// Owner: domain
#[test]
fn coldcards_export_gives_its_two_accounts_and_a_damaged_one_is_refused_by_name() {
    let c = crate::common::compute();
    let export = interop("sparrow/cc-singlesig-sp-keystore-1.json");
    let both = coldcard_accounts(&c, &export).unwrap().unwrap();
    let bips: Vec<&str> = both.iter().map(|a| a.bip.as_str()).collect();
    assert_eq!(bips, ["BIP-84", "BIP-352"]);
    assert_eq!(both[0].policy, read_wallet(&c, &export).unwrap());
    assert!(both[1].policy.silent().is_some());
    let one = coldcard_accounts(&c, &interop("sparrow/cc-singlesig-keystore-1.json"))
        .unwrap()
        .unwrap();
    assert_eq!(one.len(), 1);

    let why = |text: &str| match coldcard_accounts(&c, text) {
        Some(Err(Refusal::NotAWallet(why))) => String::from(&*why),
        other => panic!("{other:?}"),
    };
    let other = "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7";
    let first = export.replace("tb1qupyd58ndsh7lut0et0vtrq432jvu9jtdyws9n9", other);
    let wrong_first = Text::fill(EN.wallet_its_first_address, &["bip84", other]);
    assert_eq!(
        why(&first),
        String::from(&*Text::fill(EN.wallet_coldcard_export, &[&wrong_first]))
    );
    let moved = export.replace("m/352'/1'/0'", "m/352'/0'/0'");
    assert_eq!(
        why(&moved),
        String::from(&*Text::fill(EN.wallet_sp, &[EN.wallet_sp_origin]))
    );
    assert!(coldcard_accounts(&c, "wpkh(xpub)").is_none());
}

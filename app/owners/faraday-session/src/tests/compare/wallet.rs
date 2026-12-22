//! A wallet given to compare, and the keys and addresses the account picked cannot answer for.

use faraday_bip::bitcoin::NetworkKind;
use faraday_bip::bitcoin::bip32::ChainCode;

use super::*;

/// The extended public key at `at` of `words` with no passphrase.
fn xpub_of(cx: &Ctx<'_>, words: &str, at: &str) -> Xpub {
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    assert!(keys.check_read(cx.compute, words, "").is_ok());
    keys.check_xpub_at(cx.compute, &at.parse().expect("a path"))
        .expect("an xpub")
}

/// A key of a wallet file: its origin, the key and both chains.
fn part(fp: Fingerprint, at: &str, xpub: &Xpub) -> String {
    format!("[{fp}/{at}]{xpub}/<0;1>/*")
}

/// Invariant: A wallet is compared by its keys: the seed's own key matches and its place among several is said, one at another account than the one picked names that account, the key the same words make with no passphrase is named as such, and a wallet with no key of the seed differs.
/// Regression: A wallet's key at another account passed for the account picked, or the wallet of the words without their passphrase read as a stranger's.
/// Owner: app
#[test]
fn a_wallet_is_compared_by_its_own_keys() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let a = account(&cx, "");
    let pass = account(&cx, "TREZOR");
    let next = xpub_of(&cx, WORDS, "m/84'/0'/1'");
    let theirs = xpub_of(&cx, OTHER_WORDS, "m/84'/0'/0'");
    let them = Fingerprint([1, 2, 3, 4]);
    let own = part(a.fingerprint, "84'/0'/0'", &a.xpub);
    let other = part(them, "84'/0'/0'", &theirs);
    let mut run = |n: u32, p: &str, of: &Account, text: String| {
        ask(&mut state, &cx, n, change(words(p), of, &text))
    };
    let one = format!("wpkh({own})");
    assert_eq!(run(1, "", &a, one.clone()), Ok(Compared::Matches(None)));
    let second = Text::fill(
        EN.seed_check_key_of,
        &[&Text::num(2), &Text::num(1), &Text::num(2)],
    );
    assert_eq!(
        run(2, "", &a, format!("wsh(sortedmulti(1,{other},{own}))")),
        Ok(Compared::Matches(Some(second)))
    );
    let elsewhere = part(a.fingerprint, "84'/0'/1'", &next);
    assert_eq!(
        run(3, "", &a, format!("wpkh({elsewhere})")),
        Ok(Compared::Matches(Some(Text::fill(
            EN.seed_check_matches_at,
            &[&Text::of("m/84h/0h/1h")]
        ))))
    );
    assert_eq!(
        run(4, "TREZOR", &pass, one),
        Ok(Compared::Differs(
            Some(Text::of(EN.seed_check_without_pass)),
            false
        ))
    );
    assert_eq!(
        run(5, "", &a, format!("wpkh({other})")),
        Ok(Compared::Differs(None, false))
    );
}

/// Invariant: A key that names the seed's fingerprint and is not the seed's key is told as changed, though its public key is right and only its chain code is not, and in a wallet though another key of it is the seed's own.
/// Regression: The fingerprint alone, or the public key alone, was taken for the seed's key, or a wallet with one good key hid the one that was swapped.
/// Owner: app
#[test]
fn a_changed_key_under_the_seeds_fingerprint_is_told() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let a = account(&cx, "");
    let theirs = xpub_of(&cx, OTHER_WORDS, "m/84'/0'/1'");
    let own = part(a.fingerprint, "84'/0'/0'", &a.xpub);
    let mut run = |n: u32, text: &str| ask(&mut state, &cx, n, change(words(""), &a, text));
    let mut chained = a.xpub;
    chained.chain_code = ChainCode::from([9; 32]);
    assert!(matches!(
        run(1, &origin_key(a.fingerprint, &chained)),
        Ok(Compared::Differs(Some(_), true))
    ));
    let pair = |fp| {
        let second = part(fp, "84'/0'/1'", &theirs);
        format!("wsh(sortedmulti(1,{own},{second}))")
    };
    assert!(matches!(
        run(2, &pair(a.fingerprint)),
        Ok(Compared::Differs(Some(_), true))
    ));
    // The same wallet with that key under its own fingerprint matches by the seed's key.
    assert!(matches!(
        run(3, &pair(Fingerprint([1, 2, 3, 4]))),
        Ok(Compared::Matches(Some(_)))
    ));
}

/// Invariant: A key and a wallet of another network are refused as such, though their keys are the seed's own, and an address is refused for an account that is one cosigner's, whose key alone makes no address of the wallet.
/// Regression: A test network's key read as the mainnet account's, or a cosigner's account answered that an address of its wallet is not the seed's.
/// Owner: app
#[test]
fn a_value_the_account_cannot_answer_for_is_refused_with_its_reason() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let a = account(&cx, "");
    let mut elsewhere = a.xpub;
    elsewhere.network = NetworkKind::Test;
    let network = Ok(Compared::Refused(Text::of(EN.seed_check_compare_network)));
    let key = origin_key(a.fingerprint, &elsewhere);
    assert_eq!(
        ask(&mut state, &cx, 1, change(words(""), &a, &key)),
        network
    );
    let wallet = format!("wpkh({})", part(a.fingerprint, "84'/0'/0'", &elsewhere));
    assert_eq!(
        ask(&mut state, &cx, 2, change(words(""), &a, &wallet)),
        network
    );
    let Change::Compare(mut cosigner) = change(words(""), &a, RECEIVE_0) else {
        unreachable!()
    };
    cosigner.cosigner = true;
    assert_eq!(
        ask(&mut state, &cx, 3, Change::Compare(cosigner)),
        Ok(Compared::Refused(Text::of(EN.seed_check_compare_cosigner)))
    );
}

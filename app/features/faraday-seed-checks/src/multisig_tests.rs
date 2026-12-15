//! Check a multisig setup's seed: what the seed the check holds is to a setup's cosigners, and the
//! setups refused before they are read.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_intake::wallet::read_wallet;
use faraday_kernel::StepFlow;
use faraday_keys::Keys;
use faraday_testkit::TestWallet;
use faraday_text::Text;

use crate::flow::Flow;
use crate::multisig_check::{SeedAnswer, check_text, seed_given};
use crate::{Out, Own, Press};

const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ZOO: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
const THIRD: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const PATH: &str = "48h/0h/0h/2h";

/// A check store reading `words` with `pass`: its fingerprint and its key at the cosigner path.
fn held(words: &str, pass: &str) -> (Keys, String, String) {
    let c = test_compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    let facts = keys.check_read(c, words, pass).unwrap();
    let path = format!("m/{PATH}").parse().unwrap();
    let xpub = keys.check_xpub_at(c, &path).unwrap();
    (keys, facts.fingerprint.to_string(), xpub.to_string())
}

/// A 2 of 2 setup of two keys given by fingerprint and key.
fn setup(a: &(String, String), b: &(String, String)) -> String {
    format!(
        "wsh(sortedmulti(2,[{}/{PATH}]{}/0/*,[{}/{PATH}]{}/0/*))",
        a.0, a.1, b.0, b.1
    )
}

fn answer(keys: &Keys, text: &str) -> Option<SeedAnswer> {
    let c = test_compute();
    let policy = read_wallet(c, text).unwrap();
    seed_given(c, keys, &policy)
}

/// Invariant: The seed the check holds is named as the cosigner whose key it makes at the path of the setup, whatever place that cosigner has, and a seed that is none of the cosigners is not.
/// Regression: A seed is told to be a cosigner of a setup it is not, or the wrong cosigner is named, so a person trusts a wallet that cannot be signed with the seed.
/// Owner: app
#[test]
fn a_seed_is_the_cosigner_whose_key_it_makes() {
    let (about, about_fp, about_key) = held(ABOUT, "");
    let (zoo, zoo_fp, zoo_key) = held(ZOO, "");
    let (a, z) = ((about_fp, about_key), (zoo_fp, zoo_key));
    assert_eq!(
        answer(&about, &setup(&a, &z)),
        Some(SeedAnswer::Key(vec![0], None))
    );
    assert_eq!(
        answer(&about, &setup(&z, &a)),
        Some(SeedAnswer::Key(vec![1], None))
    );
    assert_eq!(
        answer(&zoo, &setup(&z, &a)),
        Some(SeedAnswer::Key(vec![0], None))
    );
    // A third seed is none of them.
    let (third, _, _) = held(THIRD, "");
    assert_eq!(answer(&third, &setup(&a, &z)), Some(SeedAnswer::Not(false)));
}

/// Invariant: A cosigner whose origin names the seed's fingerprint with another key is a changed key and the seed is not told to be a cosigner; the same words with no passphrase making a cosigner are named so.
/// Regression: A setup whose key was swapped under the seed's fingerprint is shown as the person's own, or a passphrase that was forgotten is shown as no match at all.
/// Owner: app
#[test]
fn a_changed_key_and_a_missing_passphrase_are_named() {
    let (about, about_fp, about_key) = held(ABOUT, "");
    let (_, _, zoo_key) = held(ZOO, "");
    let (_, third_fp, third_key) = held(THIRD, "");
    // The setup's first key is the zoo seed's, under the about seed's fingerprint.
    let swapped = (about_fp.clone(), zoo_key);
    let other = (third_fp, third_key);
    match answer(&about, &setup(&swapped, &other)) {
        Some(SeedAnswer::Changed(line)) => assert!(!line.as_str().is_empty()),
        got => panic!("a changed key is named, got {got:?}"),
    }
    // The seed read with a passphrase; the setup holds the key of the same words without one.
    let (with_pass, _, _) = held(ABOUT, "extra");
    let plain = (about_fp, about_key);
    assert_eq!(
        answer(&with_pass, &setup(&plain, &other)),
        Some(SeedAnswer::Not(true))
    );
}

/// Invariant: A setup text that holds a private key, whose descriptor checksum fails or that is one key alone is refused with its line and read no further.
/// Regression: A private key pasted as a setup is shown back on the screen, or a mistyped descriptor is read as the wallet.
/// Owner: app
#[test]
fn a_setup_with_a_private_key_or_one_key_is_refused() {
    let c = test_compute();
    let (_, fp, key) = held(ABOUT, "");
    let one = format!("wpkh([{fp}/{PATH}]{key}/0/*)");
    assert!(check_text(c, &one, Network::Mainnet).is_err());
    let private = format!(
        "wsh(sortedmulti(1,{}))",
        "xprv".to_owned() + &"9".repeat(120)
    );
    let line = check_text(c, &private, Network::Mainnet).unwrap_err();
    assert_eq!(line.as_str(), faraday_strings::EN.mscheck_private);
    let (_, zfp, zkey) = held(ZOO, "");
    let bad = format!("{}#aaaaaaaa", setup(&(fp, key), &(zfp, zkey)));
    let line = check_text(c, &bad, Network::Mainnet).unwrap_err();
    assert!(
        line.as_str()
            .starts_with("The descriptor checksum is wrong")
    );
}

/// A WIF key of the published WIF example (the private key 0C28FCA3…, compressed): a secret.
const WIF: &str = "KwdMAjGmerYanjeui5SHS7JkmpZvVipYvB2LJGU1ZxJwYvP98617";

/// Invariant: A setup text that holds a WIF key among its keys or is a seed's words is refused as a private key, and a setup of another network than the one in use is refused with its line; the same setup on its own network is read.
/// Regression: A descriptor carrying a WIF key, or words scanned as a setup, is read and drawn back; a testnet setup is shown as a mainnet wallet.
/// Owner: app
#[test]
fn a_setup_with_a_wif_key_words_or_another_network_is_refused() {
    let c = test_compute();
    let (_, fp, key) = held(ABOUT, "");
    let wif = format!("wsh(sortedmulti(1,{WIF},[{fp}/{PATH}]{key}/0/*))");
    let line = check_text(c, &wif, Network::Mainnet).unwrap_err();
    assert_eq!(line.as_str(), faraday_strings::EN.mscheck_private);
    let line = check_text(c, ABOUT, Network::Mainnet).unwrap_err();
    assert_eq!(line.as_str(), faraday_strings::EN.mscheck_private);
    let (_, zfp, zkey) = held(ZOO, "");
    let two = setup(&(fp, key), &(zfp, zkey));
    assert!(check_text(c, &two, Network::Mainnet).is_ok());
    let line = check_text(c, &two, Network::Testnet).unwrap_err();
    assert_eq!(
        line.as_str(),
        faraday_strings::EN.seed_check_compare_network
    );
}

/// Invariant: A key ticked on the Result of a setup that is a wallet loaded here is that key of the wallet, where the wallet's keys stand in another order too; once the wallet is taken out of the session a tick is the setup's own and goes to no wallet.
/// Regression: The ticks were taken by their place, so a key nobody had compared read as checked in a wallet loaded with its keys in another order, and a tick after a wallet was taken out could act on the wallet now at its place (main f1129cc72).
/// Owner: app
#[test]
fn a_tick_goes_to_the_same_key_of_the_wallet_and_to_none_once_it_is_out() {
    let (_, a_fp, a_key) = held(ABOUT, "");
    let (_, b_fp, b_key) = held(ZOO, "");
    let (a, b) = ((a_fp, a_key), (b_fp, b_key));
    // A wallet has its receive and change branches.
    let setup = |a: &(String, String), b: &(String, String)| {
        setup(a, b).replace("/0/*", "/<0;1>/*")
    };
    let other = TestWallet {
        id: "other",
        name: "Other",
        descriptor: setup(&(held(THIRD, "").1, held(THIRD, "").2), &b),
        cosigner: None,
        fee: 0,
    };
    let reversed = TestWallet {
        id: "reversed",
        name: "Reversed",
        descriptor: setup(&b, &a),
        ..other.clone()
    };
    let with = TestView::device().with_loaded_wallet(reversed);
    let without = TestView::device().with_loaded_wallet(other);
    let mut f = Flow::new(Keys::on(Network::Mainnet, true), true, false);
    f.begun = true;
    crate::update::setup_text(&mut f, &setup(&a, &b), Text::of("setup"), &with.ctx());
    let tick = |f: &mut Flow, v: &TestView| {
        seen(StepFlow::own(f, Own::Press(Press::Tick(0)), &v.ctx())).outs
    };
    // The setup's first key is the wallet's second.
    assert!(matches!(
        tick(&mut f, &with).as_slice(),
        [Out::TickKey { key: 1, .. }]
    ));
    assert!(tick(&mut f, &without).is_empty());
    assert_eq!(f.shown_ticks(&without.ctx().view), [true, false]);
}

//! The wallet of several seeds with no description, shaped by hand.

use faraday_bip::keys::{Fingerprint, MultisigScriptType, Network};
use faraday_kernel::session::{FileKind, WalletSource};
use faraday_kernel::{ScanFor, StepFlow};
use faraday_keys::Spec;
use faraday_port::event::Key;
use faraday_strings::{EN, fill};
use faraday_text::Text;

use super::loaded_seeds_on;
use super::opens::{Desk, one_seed};
use crate::{Form, Out, Own, State, Step};

/// A desk whose session holds two seeds of the envelope, the form open on What do you have?, and
/// a third key's account key, as a cosigner writes it.
fn shaping() -> (Desk, State, Vec<Fingerprint>, Text) {
    let (mut desk, _) = one_seed();
    let three = loaded_seeds_on(Network::Testnet, 3);
    let c = faraday_app_test::test_compute();
    let spec = Spec::Multisig(MultisigScriptType::NativeSegwit, 0);
    let third = three
        .key_text(c, 2, &spec)
        .expect("three seeds")
        .expect("an account key");
    desk.held.keys = loaded_seeds_on(Network::Testnet, 2);
    let seeds: Vec<Fingerprint> = desk.held.keys.all().map(|k| k.fingerprint).collect();
    let mut flow = desk.holding();
    for seed in &seeds {
        let own = Own::Came {
            seed: *seed,
            scanned: false,
        };
        let _ = desk.send(&mut flow, own);
    }
    let _ = desk.press(&mut flow, EN.spend_backup_i_can_t_find);
    (desk, flow, seeds, third)
}

/// Invariant: I can't find one opens the form with as many keys as seeds; with one key more it asks for the cosigner's account key, which its Scan fills, and Make the wallet holds the wallet of all three on the sheet that shows its keys, whose hold opens Check the money on it.
/// Regression: I can't find one drew nothing, so seeds with no description had no way on; or the scanned key was dropped.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn seeds_and_a_cosigners_key_make_the_wallet_shaped_by_hand() {
    let (mut desk, mut flow, seeds, third) = shaping();
    assert!(desk.draws(&flow, EN.seeds_make_the_wallet));
    desk.more_keys(&mut flow);
    let outs = desk.press(&mut flow, EN.seeds_make_the_wallet);
    assert!(outs.is_empty());
    assert!(desk.held.wallets.is_empty() && desk.sheet(&flow).is_none());
    let outs = desk.press(&mut flow, EN.seeds_scan);
    assert!(matches!(outs.as_slice(), [Out::Scan(ScanFor::Cosigner)]));
    let _ = desk.send(&mut flow, Own::KeyScanned(third));
    let _ = desk.press(&mut flow, EN.seeds_make_the_wallet);
    desk.hold(&mut flow);
    let [wallet] = desk.held.wallets.as_slice() else {
        panic!("the wallet shaped by hand opens");
    };
    assert_eq!(wallet.policy.quorum(), Some((2, 3)));
    assert!(matches!(wallet.source, WalletSource::TypedSeeds));
    let keys = wallet.policy.keys();
    let here = |fp: &Fingerprint| keys.iter().any(|k| k.fingerprint() == Some(*fp));
    assert!(seeds.iter().all(here));
    assert_eq!(flow.inner().at(), Step::Check);
}

/// Invariant: No money shows makes the next kind of wallet from the same signatures and keys, a cosigner's key with no seed here among them, in place of the one before.
/// Regression: The other kinds were made from the seeds held alone, so a wallet with a cosigner's key stayed on the first kind tried.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn the_next_kind_keeps_the_cosigners_key() {
    let (mut desk, mut flow, _, third) = shaping();
    desk.more_keys(&mut flow);
    let _ = desk.send(&mut flow, Own::KeyScanned(third));
    let _ = desk.press(&mut flow, EN.seeds_make_the_wallet);
    desk.hold(&mut flow);
    let first = desk.held.wallets[0].policy.same_text();
    let _ = desk.press(&mut flow, EN.spend_backup_no_money_shows);
    desk.hold(&mut flow);
    let [wallet] = desk.held.wallets.as_slice() else {
        panic!("the next kind takes the place of the first");
    };
    assert_ne!(wallet.policy.same_text(), first);
    assert_eq!(wallet.policy.keys().len(), 3);
}

/// Invariant: Cancel on the next kind's sheet leaves the kind before on Check the money, and No money shows offers that same next kind again.
/// Regression: The kind cancelled counted as tried, so the next press went past it and the wallet's own kind could be missed.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_kind_cancelled_on_its_sheet_is_offered_again() {
    let (mut desk, mut flow, _, _) = shaping();
    let _ = desk.press(&mut flow, EN.seeds_make_the_wallet);
    desk.hold(&mut flow);
    let first = desk.held.wallets[0].id;
    let _ = desk.press(&mut flow, EN.spend_backup_no_money_shows);
    let (_, cancel) = desk.sheet(&flow).expect("the next kind's sheet");
    let _ = desk.send(&mut flow, cancel.into());
    assert_eq!(flow.inner().wallet(), Some(first));
    let _ = desk.press(&mut flow, EN.spend_backup_no_money_shows);
    desk.hold(&mut flow);
    let [wallet] = desk.held.wallets.as_slice() else {
        panic!("the next kind takes the place of the first");
    };
    let script = wallet.policy.script_type();
    assert_eq!(script, faraday_bip::keys::ScriptType::Taproot);
}

/// Invariant: A path typed and taken with Enter is the one the keys are taken at, a text that is no path is said and makes no wallet, and Standard goes back to the kind's own.
/// Regression: Enter left the path in the field, or a path that does not read made a wallet at the standard one.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_typed_path_is_the_one_the_keys_are_taken_at() {
    let (mut desk, mut flow, _, _) = shaping();
    let shown = |desk: &Desk, flow: &State| desk.said(flow);
    let standard = shown(&desk, &flow);
    let typed = |desk: &mut Desk, flow: &mut State, last: char| {
        let _ = desk.press(flow, EN.seeds_custom_path);
        for key in [Key::Backspace, Key::Char(last), Key::Enter] {
            let _ = desk.send(flow, Own::Field(faraday_text_field::Msg::Key(key)));
        }
    };
    typed(&mut desk, &mut flow, 'x');
    let unread = shown(&desk, &flow);
    assert!(unread.iter().any(|t| t == "m/48'/1'/0'/2x"));
    assert!(unread.iter().any(|t| t == EN.seeds_type_a_derivation));
    let _ = desk.press(&mut flow, EN.seeds_make_the_wallet);
    assert!(desk.sheet(&flow).is_none());
    typed(&mut desk, &mut flow, '9');
    let other = shown(&desk, &flow);
    assert!(other.iter().any(|t| t == "m/48'/1'/0'/29"));
    assert!(!other.iter().any(|t| t == EN.seeds_type_a_derivation));
    let _ = desk.press(&mut flow, EN.seeds_standard);
    assert_eq!(shown(&desk, &flow), standard);
}

/// Invariant: A cosigner's key with no fingerprint and path is refused in words, scanned or from a file of Files, and so is a key the wallet has already; the form still waits for the key, and one with its origin fills it.
/// Regression: A bare xpub was taken with a guessed origin, or a seed's own key filled a cosigner's place.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_cosigners_key_with_no_origin_or_of_a_seed_here_is_refused() {
    let (mut desk, mut flow, _, third) = shaping();
    desk.more_keys(&mut flow);
    let bare = third.split_once(']').expect("an origin").1.to_owned();
    let _ = desk.send(&mut flow, Own::KeyScanned(Text::of(&bare)));
    assert!(desk.says(&flow, EN.restore_scan_no_origin));
    let file = desk.file("bare.txt", FileKind::Key, bare.as_bytes());
    let use_it = Text::fill(EN.seeds_use, &["bare.txt"]);
    let _ = desk.press(&mut flow, &use_it);
    assert!(desk.says(&flow, EN.restore_scan_no_origin), "{file:?}");
    let c = faraday_app_test::test_compute();
    let spec = Spec::Multisig(MultisigScriptType::NativeSegwit, 0);
    let own = desk.held.keys.key_text(c, 0, &spec);
    let own = own.expect("a seed").expect("an account key");
    let _ = desk.send(&mut flow, Own::KeyScanned(own));
    assert!(desk.says(&flow, EN.seeds_in_set));
    assert!(desk.draws(&flow, EN.seeds_scan), "the place still waits");
    let _ = desk.send(&mut flow, Own::KeyScanned(third));
    assert!(!desk.draws(&flow, EN.seeds_scan));
}

/// Invariant: The form asks a majority of its keys to sign, and goes on doing so as keys are added; a number the person chose stays, until fewer keys than that are left.
/// Regression: A key more left the signatures where they were, or changed the number chosen, or a key fewer left more signatures needed than there are keys.
/// Owner: app
#[test]
fn a_majority_signs_until_the_person_says_otherwise() {
    let (mut desk, mut flow, _, _) = shaping();
    let signs = |desk: &Desk, flow: &State| {
        (
            desk.count(flow, EN.seeds_signatures),
            desk.count(flow, EN.seeds_keys),
        )
    };
    let mut seen = vec![signs(&desk, &flow)];
    for press in [
        Form::Keys(true),
        Form::Keys(true),
        Form::Signatures(true),
        Form::Keys(true),
        Form::Keys(false),
        Form::Keys(false),
    ] {
        let _ = desk.send(&mut flow, Own::Shape(press));
        seen.push(signs(&desk, &flow));
    }
    let chosen = [(4, 4), (4, 5), (4, 4)];
    assert_eq!(seen[..3], [(2, 2), (2, 3), (3, 4)]);
    assert_eq!(seen[3..6], chosen);
    assert_eq!(seen[6], (2, 3), "fewer keys than the number chosen");
}

/// Invariant: Of a file of several account keys, the one at the form's own path fills the cosigner's place, wherever it stands in the file; a key of another network fills none and is said.
/// Regression: The first key of the file was taken, so the wallet was made with the cosigner's single-key account and none of its addresses were the wallet's; or a Mainnet key went into a test wallet.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_cosigners_file_gives_the_key_at_the_forms_path() {
    let (mut desk, mut flow, _, third) = shaping();
    desk.more_keys(&mut flow);
    let c = faraday_app_test::test_compute();
    let key = |network, spec: &Spec| {
        let keys = loaded_seeds_on(network, 3);
        let text = keys.key_text(c, 2, spec).expect("three seeds");
        text.expect("an account key")
    };
    let multisig = Spec::Multisig(MultisigScriptType::NativeSegwit, 0);
    let _ = desk.send(&mut flow, Own::KeyScanned(key(Network::Mainnet, &multisig)));
    assert!(desk.says(&flow, EN.restore_xpub_network));

    let single = Spec::Single(faraday_bip::keys::ScriptType::NativeSegwit, 0);
    let single = key(Network::Testnet, &single);
    let text = format!("{}\n{}\n", single.as_str(), third.as_str());
    let _ = desk.file("keys.txt", FileKind::Key, text.as_bytes());
    let _ = desk.press(&mut flow, &fill(EN.seeds_use, &["keys.txt"]));
    let _ = desk.press(&mut flow, EN.seeds_make_the_wallet);
    desk.hold(&mut flow);
    let keys = desk.held.wallets[0].policy.keys();
    assert!(keys.iter().any(|k| k.key_text() == third.as_str()));
}

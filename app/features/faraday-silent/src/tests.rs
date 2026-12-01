//! A silent payments record against the loaded keys, the page's refusals and what a lock wipes.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::silent_wallet::SilentWallet;
use faraday_kernel::{AtLock, Carried, Feature, FlowMsg, StepFlow};
use faraday_keys::Keys;
use faraday_testkit::test_seeds;

use crate::check::{RecordCheck, check_record, stepped};
use crate::{Own, Press, Refusal, Silent, Step};

fn keys_of(n: usize) -> Keys {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet);
    for s in test_seeds().into_iter().take(n) {
        assert!(keys.add_words(c, s.words, s.name, None).is_ok());
    }
    keys
}

/// The record key `place` of `keys` states, at account 0.
fn record_of(keys: &Keys, place: usize) -> SilentWallet {
    let r = keys
        .silent_receiver(test_compute(), place, 0)
        .expect("a receiver");
    SilentWallet {
        network: Network::Testnet,
        fingerprint: keys.info(place).expect("a key").fingerprint,
        account: 0,
        scan: r.scan_public_key(),
        spend: r.spend_public_key(),
        labels: 0,
    }
}

/// Invariant: A record whose key is loaded and gives its points is checked, and one whose points the key of its fingerprint does not give differs: it gets no receiver, so no address, scan key or record goes out for it.
/// Regression: A record was added unchecked with its address shown although the loaded key under its fingerprint gave other points.
/// Owner: app
#[test]
fn a_record_that_the_key_does_not_give_differs() {
    let c = test_compute();
    let keys = keys_of(2);
    let mut w = record_of(&keys, 0);
    let (check, r) = check_record(c, &keys, &w);
    assert_eq!(check, RecordCheck::Matches);
    assert!(r.is_some());
    // Key 0's fingerprint over key 1's points.
    let other = record_of(&keys, 1);
    w.scan = other.scan;
    w.spend = other.spend;
    let (check, r) = check_record(c, &keys, &w);
    assert_eq!(check, RecordCheck::Differs);
    assert!(r.is_none());
}

/// Invariant: A record under a fingerprint no loaded key has is unchecked when no loaded key gives its points, and differs when a loaded key of another fingerprint gives them.
/// Regression: A record under another fingerprint over a loaded key's points was added unchecked, with its address shown.
/// Owner: app
#[test]
fn a_record_under_another_fingerprint_over_a_loaded_keys_points_differs() {
    let c = test_compute();
    let keys = keys_of(2);
    let mut w = record_of(&keys, 1);
    w.fingerprint = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    assert_eq!(check_record(c, &keys, &w).0, RecordCheck::Differs);
    // The same record with only the first key loaded: nothing gives its points.
    let one = keys_of(1);
    assert_eq!(check_record(c, &one, &w).0, RecordCheck::Unchecked);
}

/// Invariant: From no label "+" is the first label not yet handed out, no label can pass the most there are, and "-" at none stays at none.
/// Regression: A label stepped past the count the record had handed out reused one a coordinator already held.
/// Owner: app
#[test]
fn the_label_steps_past_those_handed_out() {
    assert_eq!(stepped(0, 3, 1), 4);
    assert_eq!(stepped(0, 0, -1), 0);
    assert_eq!(stepped(20, 20, 1), 20);
    assert_eq!(stepped(5, 5, -1), 4);
}

fn started(view: &TestView) -> crate::State {
    let cx = view.ctx();
    <Silent as Feature>::start(&mut Carried::empty(), &cx).0
}

fn first_fp(view: &TestView) -> faraday_bip::keys::Fingerprint {
    view.ctx()
        .view
        .session
        .keys()
        .info(0)
        .expect("a key")
        .fingerprint
}

fn pick(state: &mut crate::State, view: &TestView, press: Press) {
    let cx = view.ctx();
    let _ = Silent::update(state, FlowMsg::Own(Own::Press(press)), &cx);
}

/// Invariant: Picking a loaded key opens its address page with the address of the key, and the first "+" shows the first label.
/// Regression: The page showed no address until a second press, since what it shows was worked out in drawing.
/// Owner: app
#[test]
fn a_key_picked_gives_its_address_and_labels() {
    let seed = test_seeds().into_iter().next().expect("a seed");
    let cx_view = TestView::device().with_key(seed);
    let mut state = started(&cx_view);
    pick(&mut state, &cx_view, Press::Key(first_fp(&cx_view)));
    assert_eq!(state.inner().at(), Step::Address);
    let plain = state.inner().shown().and_then(|s| s.address.clone());
    assert!(plain.is_some_and(|a| a.starts_with("sp1") || a.starts_with("tsp1")));
    pick(&mut state, &cx_view, Press::LabelUp);
    let labelled = state.inner().shown().and_then(|s| s.address.clone());
    assert!(labelled.is_some());
}

/// Invariant: In Practice the scan key does not go into a vault, and the press is refused with the practice words.
/// Regression: Silent payments' scan-key outputs were left out of Practice's refusals, so a secret could be taken away from a demo.
/// Owner: app
#[test]
fn practice_refuses_the_scan_key_to_a_vault() {
    let view = TestView::demo();
    let state = started(&view);
    let cx = view.ctx();
    let why = <Silent as Feature>::refuses(
        &state,
        &FlowMsg::Own(Own::Press(Press::ScanVault)),
        &cx.view,
    );
    assert!(matches!(
        why,
        Some(faraday_kernel::flow::FlowRefusal::Own(Refusal::Practice))
    ));
    let fx = seen(Silent::update(
        &mut { state },
        FlowMsg::Own(Own::Press(Press::ScanVault)),
        &cx,
    ));
    assert!(fx.changes.is_empty());
}

/// Invariant: The page holds nothing a lock must wipe once it shows an address: no receiver, scan key or typed secret is kept, only the key's fingerprint, a label count and the address.
/// Regression: The receiver, which holds the scan private key, was kept in the page's cache between frames.
/// Owner: app
#[test]
fn the_page_holds_no_secret_once_it_shows_an_address() {
    let seed = test_seeds().into_iter().next().expect("a seed");
    let view = TestView::device().with_key(seed);
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    pick(&mut state, &view, Press::LabelUp);
    assert!(state.inner().shown().is_some_and(|s| s.address.is_some()));
    assert!(!state.holds().any());
}

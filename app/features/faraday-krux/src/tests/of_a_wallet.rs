//! A code made of a loaded wallet's descriptor: what is sealed and checked, the id offered, and
//! the silent payments wallets that make none.

use faraday_app_test::{TestView, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::silent_wallet::SilentWallet;
use faraday_kernel::session::{Change, Done, KefId, SealFrom};
use faraday_kernel::{FlowMsg, WalletId};
use faraday_keys::Keys;
use faraday_port::bytes::Bytes;

use super::{
    CODE_20, Drawn, State, asked, at, button_press, drawn, fill, forward, give, on_make, opened,
    picked, press, send, unhex,
};
use crate::state::{Check, Said};
use crate::{Press, Slot, Source, Step};

/// The first wallet the view holds.
fn first() -> Source {
    Source::Wallet(WalletId::minted(0))
}

/// The Contents step with the wallet's row pressed, as the pick draws it.
fn picked_wallet(v: &TestView) -> State {
    let mut k = on_make(v);
    let _ = send(&mut k, v, FlowMsg::Back);
    assert_eq!(at(&k), Step::Contents);
    let row = picked(&k, v)
        .into_iter()
        .find_map(|(_, _, p)| p.filter(|p| *p == Press::Source(first())))
        .expect("the wallet's row takes a press");
    let _ = press(&mut k, v, row);
    k
}

/// The seal Make asks for, once the draw is answered.
fn seal_of(k: &mut State, v: &TestView) -> (KefId, Vec<u8>) {
    let (_, answer) = asked(forward(k, v));
    let fx = give(k, v, answer(Done::Draw(Ok(Bytes::new((1..=24).collect())))));
    let (change, sealed) = asked(fx);
    let Change::SealKef(seal) = change else {
        panic!("a seal")
    };
    let SealFrom::Plaintext(plain) = &seal.from else {
        panic!("a wallet is sealed as text")
    };
    let plain = plain.expose().to_vec();
    let _ = give(k, v, sealed(Done::SealKef(Ok(unhex(CODE_20)))));
    (seal.id, plain)
}

/// Invariant: A code of a loaded wallet seals its checksummed descriptor, and Check my code reads Checked when the code opens to that descriptor and to nothing else.
/// Regression: The seal takes the typed text left in the field, or Check my code compares a wallet's code with that text.
/// Owner: app
#[test]
fn a_wallets_code_holds_its_checksummed_descriptor() {
    let kit = faraday_testkit::kits().into_iter().next().expect("a kit");
    let v = TestView::device()
        .with_selftest_passed()
        .with_loaded_wallet(kit);
    let want = v
        .ctx()
        .view
        .session
        .wallets()
        .first()
        .expect("the wallet")
        .policy
        .to_descriptor_checksummed();
    let mut k = picked_wallet(&v);
    let _ = forward(&mut k, &v);
    let (_, plain) = seal_of(&mut k, &v);
    assert_eq!(plain, want.as_bytes());
    for (holds, says) in [("a text", Check::Other), (want.as_str(), Check::Checked)] {
        let _ = press(&mut k, &v, Press::CheckSkip);
        let check = button_press(&k, &v, faraday_strings::EN.kef_check_my_code);
        let _ = press(&mut k, &v, check);
        fill(&mut k, &v, Slot::Check, "one");
        let (_, answer) = asked(forward(&mut k, &v));
        let _ = give(&mut k, &v, answer(opened(holds.as_bytes())));
        assert!(k.inner().check == says, "{holds}");
    }
}

/// Invariant: The fingerprint of a wallet's one key, once chosen as the id, is not the id of what is made after: typing instead puts the random id back.
/// Regression: The wallet's fingerprint stays chosen and is printed on the code of a typed secret.
/// Owner: app
#[test]
fn a_wallets_fingerprint_is_no_id_of_a_typed_text() {
    let one = faraday_testkit::kits()
        .into_iter()
        .find(|k| {
            faraday_bip::policy::WalletPolicy::parse_any(test_compute(), &k.descriptor)
                .is_ok_and(|p| p.keys().len() == 1)
        })
        .expect("a wallet of one key");
    let v = TestView::device()
        .with_selftest_passed()
        .with_loaded_wallet(one);
    let mut k = picked_wallet(&v);
    let _ = forward(&mut k, &v);
    let by_fingerprint = button_press(&k, &v, faraday_strings::EN.kef_opt_id_fingerprint);
    let _ = press(&mut k, &v, by_fingerprint);
    let _ = send(&mut k, &v, FlowMsg::Back);
    assert_eq!(at(&k), Step::Contents);
    let typed = button_press(&k, &v, faraday_strings::EN.kef_tool_type);
    let _ = press(&mut k, &v, typed);
    let _ = forward(&mut k, &v);
    let (id, plain) = seal_of(&mut k, &v);
    assert_eq!(plain, b"a text");
    // The id's bytes are the draw's, after the 12 of the IV.
    assert!(matches!(id, KefId::Bytes(b) if b == (13..=20).collect::<Vec<u8>>()));
}

/// The record of the first test seed at account 0, stated for `account`.
fn silent(account: u32) -> SilentWallet {
    let mut keys = Keys::on(Network::Mainnet, true);
    let seed = faraday_app_test::test_seeds()[0];
    assert!(
        keys.add_words(test_compute(), seed.words, seed.name, None)
            .is_ok()
    );
    let r = keys
        .silent_receiver(test_compute(), 0, 0)
        .expect("a receiver");
    SilentWallet {
        network: Network::Mainnet,
        fingerprint: keys.info(0).expect("a key").fingerprint,
        account,
        scan: r.scan_public_key(),
        spend: r.spend_public_key(),
        labels: 0,
    }
}

/// Invariant: A silent payments wallet, whose descriptor is its address, makes no code while its key waits for its backup or a loaded key contradicts its record; with neither, it does.
/// Regression: The tool seals an address the device shows nowhere else, one not backed up or not the key's (main 97d73414f).
/// Owner: app
#[test]
fn a_silent_wallet_that_shows_no_address_makes_no_code() {
    let with = |account| {
        TestView::device()
            .with_selftest_passed()
            .with_key(faraday_app_test::test_seeds()[0])
            .with_silent_wallet(silent(account))
    };
    let pressed = |v: &TestView| {
        let mut k = on_make(v);
        let _ = send(&mut k, v, FlowMsg::Back);
        assert_eq!(at(&k), Step::Contents);
        let row = picked(&k, v)
            .into_iter()
            .find_map(|(_, _, p)| p.filter(|p| *p == Press::Source(first())));
        let offered = row.is_some();
        if let Some(row) = row {
            let _ = press(&mut k, v, row);
        }
        (offered, k.inner().source == first())
    };
    assert_eq!(pressed(&with(0)), (true, true));
    assert_eq!(pressed(&with(0).with_held_key()), (false, false), "waits");
    assert_eq!(pressed(&with(1)), (true, false), "contradicted");
}

/// Invariant: A silent payments wallet whose key began to wait for its backup after the pick makes no code at Make, and the card says there is no address to show.
/// Regression: The card says the wallet is no longer loaded, while it is.
/// Owner: app
#[test]
fn a_silent_wallet_held_since_the_pick_is_refused_by_its_reason() {
    let v = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_app_test::test_seeds()[0])
        .with_silent_wallet(silent(0));
    let mut k = picked_wallet(&v);
    let _ = forward(&mut k, &v);
    let (_, answer) = asked(forward(&mut k, &v));
    let fx = give(
        &mut k,
        &v.with_held_key(),
        answer(Done::Draw(Ok(Bytes::new((1..=24).collect())))),
    );
    assert!(fx.changes.is_empty());
    assert!(k.inner().said == Some(Said::NoAddress));
}

/// Invariant: A wallet removed after it was picked makes no code: Make seals nothing and the card says why, and Contents, with nothing else held, offers to type the text instead.
/// Regression: The descriptor kept from the pick is sealed for a wallet no longer loaded, or Contents draws nothing to go on with.
/// Owner: app
#[test]
fn a_wallet_gone_since_the_pick_is_not_sealed() {
    let kit = faraday_testkit::kits().into_iter().next().expect("a kit");
    let v = TestView::device()
        .with_selftest_passed()
        .with_loaded_wallet(kit);
    let mut k = picked_wallet(&v);
    let _ = forward(&mut k, &v);
    let (_, answer) = asked(forward(&mut k, &v));
    let gone = TestView::device().with_selftest_passed();
    let fx = give(
        &mut k,
        &gone,
        answer(Done::Draw(Ok(Bytes::new((1..=24).collect())))),
    );
    assert!(fx.changes.is_empty());
    assert!(k.inner().said == Some(Said::NoWallet));
    assert!(drawn(&k, &gone).iter().any(|d| matches!(d, Drawn::Lost(_))));
    let _ = send(&mut k, &gone, FlowMsg::Back);
    assert_eq!(at(&k), Step::Contents);
    let typed = button_press(&k, &gone, faraday_strings::EN.kef_tool_type);
    let _ = press(&mut k, &gone, typed);
    assert!(drawn(&k, &gone).contains(&Drawn::Pass), "the text's field");
}

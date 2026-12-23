//! What the wallet is made of: a cosigner's key at its own account and path, the paths Check
//! states, a codex32 set, the keys ticked on the sheet. Every press is a drawn one.

use super::elsewhere::noted;
use super::run::{Run, begun, card, dialog, onward, reply, send};
use super::scan_slot::{change, said};
use super::*;
use crate::SharesMade;
use faraday_kernel::route;

/// The rows Your choices draws under Keys, by their names: a cosigner's is its key's text.
fn rows(f: &Run, tv: &TestView, s: &Session) -> Vec<String> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        f.inner()
            .rows_under(Step::Keys, &c.view, show)
            .into_iter()
            .map(|row| match row.name {
                faraday_kernel::Line::Fixed(t) => t.to_string(),
                faraday_kernel::Line::Filled(t) => t.as_str().to_string(),
            })
            .collect()
    })
}

/// A 2-of-2 multisig on Keys.
fn two_keys(tv: &TestView, s: &Session) -> Run {
    let mut f = begun(&cx(tv, s));
    let _ = card(&mut f, tv, s, Press::Kind(NewKind::Multi.index()));
    let _ = card(&mut f, tv, s, Press::N(-1));
    let _ = onward(&mut f, tv, s);
    f
}

/// `text` scanned for slot `slot`: whether the session was asked to follow it, and answered `Same`.
fn scanned(f: &mut Run, c: &Ctx<'_>, slot: u8, text: &str) -> bool {
    let own = FlowMsg::Own(Own::Offered(slot, Text::of(text)));
    let mut fx = seen(route::<MakeWallet>(f, own, c));
    if fx.changes.is_empty() {
        return false;
    }
    let _ = reply(
        f,
        c,
        &mut fx,
        session_done(Done::Follow(Ok(Followed::Same))),
    );
    true
}

/// The wallet Make the wallet gives the session, answered as wallet 0.
fn make(f: &mut Run, tv: &TestView, s: &Session) -> WalletPolicy {
    let mut fx = onward(f, tv, s);
    let added = Done::AddWallet(Ok(WalletId::minted(0)));
    let change = reply(f, &cx(tv, s), &mut fx, session_done(added));
    let session::Change::AddWallet(add) = some_change(&change) else {
        panic!("the wallet is added");
    };
    add.policy.clone()
}

/// The values of the facts the open card draws.
fn facts(f: &Run, tv: &TestView, s: &Session) -> Vec<String> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        f.inner()
            .card(&c.view, show)
            .0
            .into_iter()
            .filter_map(|b| match b {
                Block::Fact { value, .. } => Some(value.as_str().to_string()),
                _ => None,
            })
            .collect()
    })
}

/// Invariant: New wallet from a wallet with a cosigner's key leaves that key for later at the next account, where the cosigner's key is another, and its row says which key's xpub is needed at which account; back at the wallet's own account the key it holds stands in the slot again.
/// Regression: The cosigner's key at the old account is kept in the wallet at the new one, whose addresses the cosigner's own signer then never shows; or the row says only someone else later, so the cosigner is asked for no account.
/// Owner: app
#[test]
fn a_cosigners_key_stands_only_at_the_account_it_is_for() {
    let both = Session::of(&[0, 1]);
    let held = both.wallet(7, NewKind::Multi, &[0, 1], 2, 0);
    let (tv, s) = (view(), Session::of(&[0]).with_wallets(vec![held]));
    let mut f = begun(&cx(&tv, &s));
    let own = FlowMsg::Own(Own::From(WalletId::minted(7)));
    let _ = seen(route::<MakeWallet>(&mut f, own, &cx(&tv, &s)));
    let cosigner = both.text(1, NewKind::Multi, 0).as_str().to_string();
    let needs = faraday_strings::EN.create_needs_xpub_account;
    let waits = Text::fill(needs, &["2", "1"]).as_str().to_string();
    assert_eq!(rows(&f, &tv, &s)[1], waits, "account 1");
    let _ = send(&mut f, &cx(&tv, &s), FlowPress::Back);
    let _ = send(&mut f, &cx(&tv, &s), FlowPress::Own(Press::Account(-1)));
    assert_eq!(rows(&f, &tv, &s)[1], cosigner, "the wallet's own account");
    let _ = send(&mut f, &cx(&tv, &s), FlowPress::Own(Press::Account(1)));
    assert_eq!(rows(&f, &tv, &s)[1], waits, "account 1 again");
}

/// Invariant: BIP-87's path chosen for a multisig empties the slot of a cosigner's key at the kind's own path and takes one at BIP-87's alone, whose version names no other script; the wallet made has every key at m/87' and the account chosen, a held key's worked out there.
/// Regression: The path row changes what is drawn and not where the held keys are taken, or keeps a cosigner's key at the other path, so the wallet mixes two paths no other wallet makes it at.
/// Owner: app
#[test]
fn bip87_is_the_path_of_every_key_or_of_none() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let other = Session::of(&[1]);
    let bip48 = other.text(0, NewKind::Multi, 0);
    let spec = faraday_keys::Spec::Path("m/87'/0'/1'".parse().expect("a path"));
    let bip87 = other.keys.key_text(test_compute(), 0, &spec);
    let bip87 = bip87.expect("a key").expect("its text");
    let mut f = two_keys(&tv, &s);
    let _ = card(&mut f, &tv, &s, Press::SlotHere(0, s.fp(0)));
    assert!(!scanned(&mut f, &c, 1, &bip87), "not at BIP-48's path");
    assert!(scanned(&mut f, &c, 1, &bip48));
    let _ = send(&mut f, &c, FlowPress::Back);
    let _ = send(&mut f, &c, FlowPress::Own(Press::Account(1)));
    let _ = card(&mut f, &tv, &s, Press::PathChange);
    let _ = send(&mut f, &c, FlowPress::Own(Press::Path(true)));
    assert_eq!(rows(&f, &tv, &s).len(), 1, "the key at BIP-48's path goes");
    let _ = onward(&mut f, &tv, &s);
    assert!(!scanned(&mut f, &c, 1, &bip48), "not at BIP-87's path");
    // The path says no script; the version of a nested multisig's key does.
    let (origin, xpub) = bip87.split_once(']').expect("an origin");
    let nested = faraday_bip::slip132::Script::NestedMultisig;
    let ypub = faraday_bip::slip132::encode(xpub, nested).expect("a Ypub");
    let ypub = format!("{origin}]{}", ypub.as_str());
    assert!(!scanned(&mut f, &c, 1, &ypub), "another script's key");
    assert!(scanned(&mut f, &c, 1, &bip87));
    let policy = make(&mut f, &tv, &s);
    let paths: Vec<_> = policy
        .keys()
        .iter()
        .map(|k| k.path().map(ToString::to_string))
        .collect();
    assert_eq!(paths, vec![Some("87'/0'/1'".to_string()); 2]);
}

/// Invariant: A cosigner's key whose path is of another network's coin type than its xpub's, or whose version names another script than the slot's, or a descriptor's key at another path, fills no slot, alone or in a descriptor, and the step says why.
/// Regression: A zpub or a testnet path is taken for a multisig's slot since its purpose fits, so the wallet's addresses are not those of the cosigner's signer.
/// Owner: app
#[test]
fn a_key_of_another_coin_or_script_fills_no_slot() {
    // BIP-84's published account key.
    const ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let key = Session::of(&[1]).text(0, NewKind::Multi, 0);
    let coin = key.as_str().replacen("48h/0h", "48h/1h", 1);
    assert_ne!(coin, key.as_str());
    let script = format!("[73c5da0a/48h/0h/0h/2h]{ZPUB}");
    let nested = format!("sh(wsh(sortedmulti(1,{}/<0;1>/*)))", key.as_str());
    let coin_type = faraday_strings::EN.create_scan_coin.to_string();
    let not_for = |path: &str| {
        let words = faraday_strings::EN.create_scan_not_for;
        let head = words.split("{}").next().unwrap_or_default();
        format!("{head}{path} ")
    };
    let legacy = Session::of(&[1]).text(0, NewKind::Legacy, 0);
    let cases: [(String, String); 5] = [
        (
            format!("wsh(sortedmulti(1,{}/<0;1>/*))", legacy.as_str()),
            not_for("44h/0h/0h"),
        ),
        (coin.clone(), coin_type.clone()),
        (format!("wsh(sortedmulti(1,{coin}/<0;1>/*))"), coin_type),
        // The reader of the version refuses a zpub at a multisig's path before the slot's rule does.
        (script, String::new()),
        (nested, not_for("48h/0h/0h/2h")),
    ];
    for (i, (text, why)) in cases.into_iter().enumerate() {
        let mut f = two_keys(&tv, &s);
        assert!(!scanned(&mut f, &c, 0, &text), "case {i} is not followed");
        assert!(rows(&f, &tv, &s).is_empty(), "case {i} fills nothing");
        let said = said(&f, &tv, &s).expect("the step says why");
        assert!(
            said.starts_with(&why),
            "case {i} for its own reason: {said}"
        );
    }
}

/// Invariant: Check states one path when every key has it, and each key's fingerprint beside its own path where they differ.
/// Regression: Check states the first key's path for a wallet whose cosigner's key is at another account.
/// Owner: app
#[test]
fn check_states_each_keys_path_where_they_differ() {
    let (tv, s) = (view(), Session::of(&[0]));
    let other = Session::of(&[1]);
    for (account, one) in [(0, true), (3, false)] {
        let mut f = two_keys(&tv, &s);
        let _ = card(&mut f, &tv, &s, Press::SlotHere(0, s.fp(0)));
        let text = other.text(0, NewKind::Multi, account);
        assert!(scanned(&mut f, &cx(&tv, &s), 1, &text));
        let _ = make(&mut f, &tv, &s);
        let stated = facts(&f, &tv, &s).join("\n");
        for (fp, at) in [(s.fp(0), 0), (other.fp(0), account)] {
            let own = stated
                .lines()
                .any(|l| l.contains(&fp.to_string()) && l.contains(&format!("0'/{at}'/2'")));
            assert_eq!(own, !one, "{stated}");
        }
        assert_eq!(stated.lines().count(), if one { 1 } else { 2 }, "{stated}");
    }
}

/// Invariant: The key of a codex32 set made for a single key's slot fills it, makes the wallet at once, and Check names the set; a key whose set was written by hand does the same and names none; either fills nothing where the backup chosen is not codex32.
/// Regression: The key goes into a slot whose backup is words, or Check names the set of another key.
/// Owner: app
#[test]
fn a_codex32_sets_key_fills_the_slot_that_asked_for_it() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let set = |f: &Run| facts(f, &tv, &s).iter().any(|v| v.contains("cash"));
    for (taken, by_hand) in [(true, false), (true, true), (false, false), (false, true)] {
        let form = if taken { Form::Codex32 } else { Form::Words };
        let mut f = begun(&c);
        let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::NativeSegwit.index()));
        let _ = card(&mut f, &tv, &s, Press::Backup(form.code()));
        let own = if by_hand {
            Own::Codex32Typed(s.fp(0))
        } else {
            Own::Codex32Made(SharesMade {
                key: s.id(0),
                identifier: Text::of("cash"),
                k: 2,
                n: 3,
                length: 48,
            })
        };
        let fx = seen(route::<MakeWallet>(&mut f, FlowMsg::Own(own), &c));
        assert_eq!(rows(&f, &tv, &s).len(), usize::from(taken));
        assert_eq!(matches!(fx.thens.as_slice(), [FlowMsg::Forward]), taken);
        if taken {
            let _ = make(&mut f, &tv, &s);
            assert_eq!(StepFlow::at(f.inner()), Step::Check);
            assert_eq!(set(&f), !by_hand);
        }
    }
}

/// Invariant: The keys the person ticks on the confirmation sheet go with the wallet it adds, each by its own place, and the note counts only the keys nothing vouches for: neither held here nor ticked.
/// Regression: The ticks are lost at the hold, or stand for other keys than those ticked, so a key nobody compared is recorded as compared.
/// Owner: app
#[test]
fn the_keys_ticked_on_the_sheet_go_with_the_wallet() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let other = Session::of(&[1, 2]);
    let mut f = begun(&c);
    let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::Multi.index()));
    let _ = onward(&mut f, &tv, &s);
    let _ = card(&mut f, &tv, &s, Press::SlotHere(0, s.fp(0)));
    for k in 0..2u8 {
        let text = other.text(usize::from(k), NewKind::Multi, 0);
        assert!(scanned(&mut f, &c, k + 1, &text));
    }
    let mut fx = onward(&mut f, &tv, &s);
    let (change, answer) = changed(fx.changes.remove(0));
    let session::Change::AddWallet(add) = some_change(&change) else {
        panic!("the wallet is added");
    };
    let held = Done::AddWallet(Err(AddRefusal::Unconfirmed(Confirm {
        policy: add.policy.clone(),
        name: None,
        source: WalletSource::Made,
    })));
    let _ = seen(route::<MakeWallet>(
        &mut f,
        answer(session_done(held)).0,
        &c,
    ));
    // Key 2 is ticked and unticked; the held key's own tick is not the person's to give.
    for i in [2, 1, 1, 0] {
        let _ = send(&mut f, &c, FlowPress::Own(Press::Tick(i)));
    }
    let hold = dialog(&f, &tv, &s).and_then(|d| d.hold).expect("the hold");
    let mut fx = send(&mut f, &c, hold);
    let (_, answer) = changed(fx.changes.remove(0));
    let done = Done::ConfirmWallet(Ok(WalletId::minted(0)));
    let fx = seen(route::<MakeWallet>(
        &mut f,
        answer(session_done(done)).0,
        &c,
    ));
    let [
        Out::Ticked {
            wallet,
            from,
            ticks,
        },
    ] = fx.outs.as_slice()
    else {
        panic!("the ticks go up");
    };
    assert!(*wallet == WalletId::minted(0) && **from == add.policy);
    assert_eq!(ticks, &[false, false, true]);
    let one = faraday_present::confirm::added_words(&faraday_strings::EN, "", 1);
    assert_eq!(noted(&fx), one.as_str());
}

/// Invariant: A key removed from the session once the wallet is made leaves the wallet as it is; the wallet taken back, that key's slot is empty and the other keeps its key.
/// Regression: The slot still shows the key that is gone, and Make the wallet is refused with nothing to press.
/// Owner: app
#[test]
fn a_key_removed_after_the_make_leaves_its_slot_empty_once_taken_back() {
    let both = Session::of(&[0, 1]);
    let made = both.wallet(0, NewKind::Multi, &[0, 1], 2, 0);
    let (tv, s) = (view(), both.with_wallets(vec![made]));
    let mut f = two_keys(&tv, &s);
    for k in 0..2u8 {
        let _ = card(&mut f, &tv, &s, Press::SlotHere(k, s.fp(usize::from(k))));
    }
    let none = Session::of(&[0, 1]);
    let _ = make(&mut f, &tv, &none);
    let gone = faraday_kernel::shared::Changed::Session(session::Changed::KeyGone(s.id(1)));
    let fewer = Session::of(&[0]).with_wallets(vec![s.wallet(0, NewKind::Multi, &[0, 1], 2, 0)]);
    let c = cx(&tv, &fewer);
    let _ = seen(<MakeWallet as faraday_kernel::Feature>::notice(
        &mut f,
        &faraday_kernel::Notice::Shared(&gone),
        &c,
    ));
    assert_eq!(StepFlow::at(f.inner()), Step::Check);
    let mut fx = card(&mut f, &tv, &fewer, Press::TakeBack);
    let _ = reply(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::RemoveWallet(Ok(()))),
    );
    let _ = onward(&mut f, &tv, &fewer);
    assert_eq!(rows(&f, &tv, &fewer).len(), 1, "one key is left");
    let own = Press::SlotPick(0);
    let _ = send(&mut f, &c, FlowPress::Own(own));
    assert!(!drawn_presses(f.inner(), &tv, &fewer).contains(&Press::SlotPick(1)));
}

/// Invariant: "Discard this key?" over rolls keeps them at Keep going, the slot pressed not opened; a slot opened over a making with nothing in it asks nothing.
/// Regression: Another slot pressed by mistake drops the rolls at once, or Keep going drops them too.
/// Owner: app
#[test]
fn another_slot_opened_over_rolls_asks_first() {
    use faraday_key_making::Press as P;
    let (tv, s) = (view(), Session::of(&[]));
    let mut f = two_keys(&tv, &s);
    let _ = card(&mut f, &tv, &s, Press::SlotLater(0));
    let _ = card(&mut f, &tv, &s, Press::KeyOnCard(1));
    let _ = card(&mut f, &tv, &s, Press::Making(P::Words(12)));
    let _ = card(&mut f, &tv, &s, Press::Making(P::Typing(false)));
    let _ = card(&mut f, &tv, &s, Press::Making(P::Roll(2)));
    change(&mut f, &tv, &s, 0);
    let _ = card(&mut f, &tv, &s, Press::MakingKeep);
    let making = f
        .inner()
        .card
        .as_ref()
        .map(|k| (k.slot, k.making.progress().0));
    assert_eq!(making, Some((1, 1)), "the roll stands on Key 2");
    let _ = card(&mut f, &tv, &s, Press::Making(P::Undo));
    change(&mut f, &tv, &s, 0);
    assert!(!drawn_presses(f.inner(), &tv, &s).contains(&Press::MakingKeep));
}

/// Invariant: A key that leaves the session takes the making with it from a slot that is then no longer the one drawn: Key 2's rolls go, Key 1 stands a fresh making, and a digit typed is Key 1's.
/// Regression: Key 2's making is kept under a slot nobody sees and takes the digits typed for Key 1.
/// Owner: app
#[test]
fn a_key_gone_from_key_1_puts_away_the_making_on_key_2() {
    use faraday_key_making::Press as P;
    let (tv, s) = (view(), Session::of(&[0]));
    let mut f = two_keys(&tv, &s);
    for p in [
        Press::SlotHere(0, s.fp(0)),
        Press::KeyOnCard(1),
        Press::Making(P::Words(12)),
        Press::Making(P::Typing(false)),
        Press::Making(P::Roll(2)),
    ] {
        let _ = card(&mut f, &tv, &s, p);
    }
    let none = Session::of(&[]);
    let gone = faraday_kernel::shared::Changed::Session(session::Changed::KeyGone(s.id(0)));
    let _ = seen(<MakeWallet as faraday_kernel::Feature>::notice(
        &mut f,
        &faraday_kernel::Notice::Shared(&gone),
        &cx(&tv, &none),
    ));
    let making = |f: &Run| {
        let card = f.inner().card.as_ref();
        card.map(|k| (k.slot, k.making.progress().0))
    };
    assert_eq!(making(&f), Some((0, 0)));
    let _ = card(&mut f, &tv, &none, Press::Making(P::Words(12)));
    let digit = Own::Key(faraday_port::event::Key::Char('3'));
    let _ = seen(route::<MakeWallet>(
        &mut f,
        FlowMsg::Own(digit),
        &cx(&tv, &none),
    ));
    assert_eq!(making(&f), Some((0, 1)));
}

/// Invariant: The wallet made here and then removed from the session, on another page, opens its quorum again with the keys in their slots; another wallet removed changes nothing.
/// Regression: Check goes on naming a wallet that is gone, and Back up now begins on nothing.
/// Owner: app
#[test]
fn a_made_wallet_removed_elsewhere_is_no_longer_made() {
    let both = Session::of(&[0, 1]);
    let made = both.wallet(0, NewKind::Multi, &[0, 1], 2, 0);
    let (tv, s) = (view(), both.with_wallets(vec![made]));
    let mut f = two_keys(&tv, &s);
    for k in 0..2u8 {
        let _ = card(&mut f, &tv, &s, Press::SlotHere(k, s.fp(usize::from(k))));
    }
    let _ = make(&mut f, &tv, &Session::of(&[0, 1]));
    for (id, at) in [(1, Step::Check), (0, Step::Quorum)] {
        let gone = session::Changed::WalletGone(WalletId::minted(id));
        let gone = faraday_kernel::shared::Changed::Session(gone);
        let _ = seen(<MakeWallet as faraday_kernel::Feature>::notice(
            &mut f,
            &faraday_kernel::Notice::Shared(&gone),
            &cx(&tv, &s),
        ));
        assert_eq!(f.inner().at, at);
    }
    assert_eq!(rows(&f, &tv, &s).len(), 2);
}

/// Invariant: New wallet from a wallet at BIP-87's path says of a cosigner's key which xpub it needs, at BIP-87 and the account; from one at a path with no account (m/45') the cosigner's own key, which still fits, fills its slot, and another kind and back brings it again. Where the kind chosen has no account and the key does not fit it, none is named.
/// Regression: The row names the account and not BIP-87, so the cosigner gives the key at BIP-48, which the slot refuses; or it asks at an account of a path that has none, for the key the wallet already holds.
/// Owner: app
#[test]
fn a_waiting_cosigners_line_names_the_path_its_key_is_at() {
    let both = Session::of(&[0, 1]);
    let at = |path: &str, i: usize| {
        let spec = faraday_keys::Spec::Path(path.parse().expect("a path"));
        let text = both.keys.key_text(test_compute(), i, &spec);
        text.expect("a key").expect("its text")
    };
    let from = |kind: NewKind, path: &str| {
        let mut held = both.wallet(7, kind, &[0, 1], 2, 0);
        let texts = [at(path, 0), at(path, 1)];
        held.policy =
            WalletPolicy::parse_any(test_compute(), &kind.descriptor(2, &texts)).expect("a policy");
        let (tv, s) = (view(), Session::of(&[0]).with_wallets(vec![held]));
        let mut f = begun(&cx(&tv, &s));
        let own = FlowMsg::Own(Own::From(WalletId::minted(7)));
        let _ = seen(route::<MakeWallet>(&mut f, own, &cx(&tv, &s)));
        (tv, s, f)
    };
    let (tv, s, f) = from(NewKind::Multi, "m/87'/0'/0'");
    let needs = faraday_strings::EN.create_needs_xpub_bip87_account;
    assert_eq!(
        rows(&f, &tv, &s)[1],
        Text::fill(needs, &["2", "1"]).as_str()
    );

    let (tv, s, mut f) = from(NewKind::MultiLegacy, "m/45'");
    let cosigner = at("m/45'", 1);
    assert_eq!(rows(&f, &tv, &s)[1], cosigner.as_str());
    let choose = |(tv, s, f): (&TestView, &Session, &mut Run), kind: NewKind| {
        let _ = send(f, &cx(tv, s), FlowPress::Open(Step::Kind));
        if !drawn_presses(f.inner(), tv, s).contains(&Press::Kind(kind.index())) {
            let _ = card(f, tv, s, Press::MoreKinds);
        }
        let _ = card(f, tv, s, Press::Kind(kind.index()));
    };
    for kind in [NewKind::Multi, NewKind::MultiLegacy] {
        choose((&tv, &s, &mut f), kind);
    }
    assert_eq!(rows(&f, &tv, &s)[1], cosigner.as_str(), "back at m/45'");
    let (tv, s, mut f) = from(NewKind::Multi, "m/48'/0'/0'/2'");
    choose((&tv, &s, &mut f), NewKind::MultiLegacy);
    let someone = faraday_strings::EN.create_someone_else;
    assert_eq!(rows(&f, &tv, &s)[1], someone, "no account is named");
}

/// Invariant: A wallet begun to move another's money to keeps the kind and keys already chosen for it, and knows the wallet the money comes from.
/// Regression: Move the money on a wallet's chart wiped a wallet half made, the words of a key just made with it.
/// Owner: app
#[test]
fn a_move_of_the_money_keeps_the_wallet_being_made() {
    let both = Session::of(&[0, 1]);
    let held = both.wallet(7, NewKind::Multi, &[0, 1], 2, 0);
    let (tv, s) = (view(), Session::of(&[0]).with_wallets(vec![held]));
    let mut f = begun(&cx(&tv, &s));
    let from = FlowMsg::Own(Own::From(WalletId::minted(7)));
    let _ = seen(route::<MakeWallet>(&mut f, from, &cx(&tv, &s)));
    let before = rows(&f, &tv, &s);
    let from = FlowMsg::Own(Own::MoveFrom(WalletId::minted(7)));
    let _ = seen(route::<MakeWallet>(&mut f, from, &cx(&tv, &s)));
    assert_eq!(rows(&f, &tv, &s), before);
    assert_eq!(f.inner().draft.moving, Some(WalletId::minted(7)));
}

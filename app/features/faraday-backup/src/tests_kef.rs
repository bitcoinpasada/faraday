//! Back up's Krux code item, by what a person making a seed's code in a backup would notice: the
//! code made of the seed's words inside the key store, its picture and `.kef` file in the Outbox,
//! Check my code, and on Paper Scan my copy and Not on Paper.
//!
//! The item's presses are the drawn ones, routed as the runner routes them. The passphrase is
//! filled as the part's own fill (a typed key is no drawn hit); the items before it, whose cards
//! are not built, are marked by their own messages; and the scanned copy comes back as the wallets
//! area hands a scan's text to the backup (`Own::StringScanned`).

use faraday_app_test::{TestView, changed, with_show};
use faraday_kernel::session::{Change, Done, KefId, Placed, PlacedPair, SealFrom};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::{
    Carried, Ctx, Done as Answer, FactsChanged, Feature, FlowMsg, KeyId, Notice, ScanFor, StepFlow,
    WalletId,
};
use faraday_organisms::Offered;
use faraday_pass_field::Msg as PassMsg;
use faraday_plan::Item;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use crate::board::menu::Verb;
use crate::board::{BoardPress, Chip, Ready, Thing, Zone};
use crate::tests::{Pressing, Run, Seen, drawn, held, on, press_bar, press_drawn};
use crate::{BackUp, From, KefMsg, Out, Own, Press, Step};

/// A camera listed, so a drawn copy on Paper is scanned.
fn camera() -> faraday_port::camera::CameraInfo {
    faraday_port::camera::CameraInfo {
        id: faraday_port::camera::CameraId(faraday_port::Text::of("cam")),
        name: faraday_port::Text::of("Camera"),
    }
}

/// A code as the key store seals one: version 20, the id the words' fingerprint names.
pub(crate) fn code() -> Vec<u8> {
    faraday_codec::kef::wrap(b"73c5da0a", 20, 100_000, &[7u8; 64]).expect("a code")
}

pub(crate) fn route(state: &mut Run, cx: &Ctx<'_>, m: FlowMsg<Step, Own>) -> Seen {
    faraday_app_test::seen(faraday_kernel::route::<BackUp>(state, m, cx))
}

pub(crate) fn kef(state: &mut Run, cx: &Ctx<'_>, m: KefMsg) -> Seen {
    route(state, cx, FlowMsg::Own(Own::Kef(m)))
}

/// The one change `fx` asks, and the answer to it as the flow's message.
pub(crate) fn asked(mut fx: Seen) -> (Change, impl FnOnce(Done) -> FlowMsg<Step, Own> + use<>) {
    assert_eq!(fx.changes.len(), 1, "one change asked");
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(change) = any else {
        panic!("a session change")
    };
    (change, move |d| reply(Answer::Session(d)).0)
}

/// A paper-only plan with seed 0's Krux code on the first place's Paper, made into the
/// checklist, and every item before the code's marked done: the code's row is the one to open.
fn on_the_code(cx: &Ctx<'_>) -> Run {
    on_the_code_at(cx, Zone::Paper(0))
}

/// As [`on_the_code`], with seed 0's Krux code put in `zone` instead of on Paper.
fn on_the_code_at(cx: &Ctx<'_>, zone: Zone) -> Run {
    let (mut state, _) = <BackUp as Feature>::start(&mut Carried::empty(), cx);
    let _ = route(
        &mut state,
        cx,
        FlowMsg::Own(Own::Begin {
            wallet: WalletId::minted(0),
            from: From::Wallet,
        }),
    );
    for p in [
        BoardPress::Plan(Ready::PaperOnly),
        BoardPress::Customize,
        BoardPress::Menu(Chip::List(Thing::Seed(0))),
        BoardPress::MenuVerb(Verb::Kef),
        BoardPress::MenuTo(zone),
    ] {
        let _ = press_bar(&mut state, cx, Pressing::Own(Press::Board(Box::new(p))));
    }
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().at(), Step::Checklist);
    let rows: Vec<Item> = state.inner().rows().iter().map(|r| r.item).collect();
    let at = rows
        .iter()
        .position(|&i| i == Item::KefCode(0))
        .expect("the plan lists the Krux code");
    for &item in &rows[..at] {
        let own = match item {
            Item::Templates | Item::Envelopes => Own::Next(item),
            Item::Copy(seed) => Own::Copied { seed },
            Item::Passphrase(seed) => Own::Phrased { seed },
            other => panic!("an item before the code that this test cannot mark: {other:?}"),
        };
        let _ = route(&mut state, cx, FlowMsg::Own(own));
    }
    // The checklist's row of the code says it is not made.
    if state.inner().at() != Step::Checklist {
        let _ = press_bar(&mut state, cx, Pressing::Back);
    }
    let (texts, _) = drawn(&state, cx, false);
    assert!(texts.iter().any(|t| t == EN.item_title_not_made));
    let open = Pressing::Open(Step::Item(Item::KefCode(0)));
    let _ = press_drawn(&mut state, cx, false, open);
    assert_eq!(state.inner().at(), Step::Item(Item::KefCode(0)));
    state
}

/// The passphrase typed twice.
fn type_twice(state: &mut Run, cx: &Ctx<'_>, pass: &str) {
    let _ = kef(
        state,
        cx,
        KefMsg::Pass(PassMsg::FillFirst(SecretText::of(pass))),
    );
    let _ = kef(
        state,
        cx,
        KefMsg::Pass(PassMsg::FillAgain(SecretText::of(pass))),
    );
}

/// Make the code pressed, the draw answered and the seal asked: the seal's change and its answer.
pub(crate) fn sealing(
    state: &mut Run,
    cx: &Ctx<'_>,
) -> (Change, impl FnOnce(Done) -> FlowMsg<Step, Own> + use<>) {
    type_twice(state, cx, "correct horse");
    let (texts, _) = drawn(state, cx, false);
    assert!(
        texts.iter().any(|t| t == EN.kef_form_make),
        "Continue reads Make the code"
    );
    let (draw, answer) = asked(press_drawn(state, cx, false, Pressing::continue_hit()));
    assert!(matches!(draw, Change::Draw(_)), "the IV is drawn first");
    asked(route(
        state,
        cx,
        answer(Done::Draw(Ok(Bytes::new(vec![1; 16])))),
    ))
}

/// Whether the container draws the open step's Continue refused.
fn continue_refused(state: &Run, cx: &Ctx<'_>) -> bool {
    with_show(|show| {
        matches!(
            faraday_present::onward_button(state.inner(), &cx.view, show).map(|b| b.offered),
            Some(Offered::Refused(..))
        )
    })
}

/// The Continue is drawn refused; its press asks nothing, and its reason `why`, not drawn before,
/// stands on the page after it, at the pair's size and on the small panel.
fn refused_with(state: &mut Run, cx: &Ctx<'_>, why: &str) {
    assert!(continue_refused(state, cx), "Continue is drawn refused");
    let (before, _) = drawn(state, cx, false);
    assert!(
        !before.iter().any(|t| t == why),
        "{why} waits for the press"
    );
    let fx = press_drawn(state, cx, false, Pressing::continue_hit());
    assert!(fx.changes.is_empty(), "a refused Continue asks nothing");
    for compact in [false, true] {
        let (after, _) = drawn(state, cx, compact);
        assert!(after.iter().any(|t| t == why), "{why} is drawn");
    }
}

/// The code made, Check my code pressed.
fn open_check(state: &mut Run, cx: &Ctx<'_>) {
    let check = button(state, cx, EN.kef_check_my_code, Press::KefCheck);
    let _ = press_drawn(state, cx, false, check);
}

/// The code made, Check my code pressed and its passphrase typed.
fn checking(state: &mut Run, cx: &Ctx<'_>, pass: &str) {
    open_check(state, cx);
    let _ = kef(
        state,
        cx,
        KefMsg::CheckPass(PassMsg::FillFirst(SecretText::of(pass))),
    );
}

pub(crate) fn button(state: &Run, cx: &Ctx<'_>, label: &str, press: Press) -> Pressing {
    let (texts, hits) = drawn(state, cx, false);
    assert!(texts.iter().any(|t| t == label), "{label} is drawn");
    let p = Pressing::Own(press);
    assert!(hits.contains(&p), "{label} takes a press");
    p
}

/// Invariant: A seed's Krux code item seals the code from the seed's words inside the key store, its id their fingerprint, and puts the code's picture and `.kef` file in the Outbox through the session's put (no hold: a code is sealed, not a secret file), with a toast naming the picture; the row then reads Not checked.
/// Regression: The backup plan's Krux code made nothing (only its title), was made from words the feature held, or reached the Outbox without its file or as a secret file the session refuses.
/// Owner: app
#[test]
fn the_seeds_code_is_sealed_in_the_key_store_and_its_files_reach_the_outbox() {
    let view = TestView::device();
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let mut state = on_the_code(&cx);
    let (seal, answer) = sealing(&mut state, &cx);
    let Change::SealKef(seal) = seal else {
        panic!("the code is sealed")
    };
    assert!(matches!(seal.from, SealFrom::Key(k) if k == KeyId::minted(0)));
    assert!(matches!(seal.id, KefId::WordsFingerprint));
    assert_eq!(seal.passphrase.as_str(), "correct horse");
    let (put, saved) = asked(route(&mut state, &cx, answer(Done::SealKef(Ok(code())))));
    let Change::PutOutboxPairBeside(put) = put else {
        panic!("the code's pair is put in the Outbox")
    };
    assert!(put.file.0.as_str().ends_with(".kef"));
    assert_eq!(put.file.1.expose().as_slice(), code().as_slice());
    assert!(put.png.is_some(), "its picture goes too");
    assert!(
        put.admit
            == faraday_kernel::session::Admit::Public(faraday_kernel::session::PublicFile::Sealed),
        "an encrypted code is no secret file"
    );
    assert!(
        !state.inner().kef().typed(),
        "the passphrase is wiped once sealed"
    );
    let placed = |name: &str, n| Placed {
        file: faraday_kernel::FileId::minted(n),
        name: faraday_text::Text::of(name),
    };
    let fx = route(
        &mut state,
        &cx,
        saved(Done::PutOutboxPairBeside(Ok(PlacedPair {
            png: Some(placed("krux-v20-3733.png", 1)),
            file: placed("krux-v20-3733.kef", 2),
        }))),
    );
    assert_eq!(fx.notes.len(), 1, "a toast names the picture");
    let _ = press_bar(&mut state, &cx, Pressing::Back);
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.item_title_not_checked));
}

/// Invariant: Check my code opens the code under the passphrase typed again and compares it with the seed inside the key store; Checked with the code on Paper still waits for the drawn copy, Scan my copy asks the camera for a Krux code, and the copy that reads as these bytes ends the item, while another reads Not this code.
/// Regression: The item was done before the code was checked, Checked was said for a code of another seed, or a drawn copy that is not this code passed.
/// Owner: app
#[test]
fn check_my_code_and_the_scanned_copy_end_the_item() {
    let view = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let mut state = on_the_code(&cx);
    let (_, answer) = sealing(&mut state, &cx);
    let _ = route(&mut state, &cx, answer(Done::SealKef(Ok(code()))));
    let check = button(&state, &cx, EN.kef_check_my_code, Press::KefCheck);
    let _ = press_drawn(&mut state, &cx, false, check);
    let _ = kef(
        &mut state,
        &cx,
        KefMsg::CheckPass(PassMsg::FillFirst(SecretText::of("correct horse"))),
    );
    // The Continue compares: a code of another seed reads so and the item stays.
    let (compare, answer) = asked(press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::continue_hit(),
    ));
    let Change::CheckKef(compare) = compare else {
        panic!("the code is compared in the key store")
    };
    assert_eq!(compare.key, KeyId::minted(0));
    let _ = route(&mut state, &cx, answer(Done::CheckKef(Ok(false))));
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.check_made_other_seed));
    let (_, answer) = asked(press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::continue_hit(),
    ));
    let _ = route(&mut state, &cx, answer(Done::CheckKef(Ok(true))));
    let done = |state: &Run| {
        state
            .inner()
            .rows()
            .iter()
            .any(|r| r.item == Item::KefCode(0) && r.done)
    };
    assert!(!done(&state), "the drawn copy on Paper is still to scan");
    let scan = button(&state, &cx, EN.kef_scan_my_copy, Press::KefScan);
    let fx = press_drawn(&mut state, &cx, false, scan);
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Scan(ScanFor::CheckCopy)]
    ));
    let _ = route(
        &mut state,
        &cx,
        FlowMsg::Own(Own::StringScanned(SecretText::of("not a code"))),
    );
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.kef_not_this_code));
    assert!(!done(&state));
    let text = faraday_codec::kef::base43_encode(&code());
    let _ = route(
        &mut state,
        &cx,
        FlowMsg::Own(Own::StringScanned(SecretText::of(&text))),
    );
    assert!(done(&state), "checked and its drawn copy scanned");
}

/// Invariant: Not on Paper takes the code off Paper, so a checked code with no drawn copy left ends the item; Scan my copy is drawn only while the code is on Paper.
/// Regression: Not on Paper left the item waiting for a scan of a copy no longer planned.
/// Owner: app
#[test]
fn not_on_paper_ends_a_checked_item_without_a_scan() {
    let view = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let mut state = on_the_code(&cx);
    let (_, answer) = sealing(&mut state, &cx);
    let _ = route(&mut state, &cx, answer(Done::SealKef(Ok(code()))));
    let check = button(&state, &cx, EN.kef_check_my_code, Press::KefCheck);
    let _ = press_drawn(&mut state, &cx, false, check);
    let _ = kef(
        &mut state,
        &cx,
        KefMsg::CheckPass(PassMsg::FillFirst(SecretText::of("correct horse"))),
    );
    let (_, answer) = asked(press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::continue_hit(),
    ));
    let _ = route(&mut state, &cx, answer(Done::CheckKef(Ok(true))));
    let off = button(&state, &cx, EN.kef_not_on_paper, Press::KefNotOnPaper);
    let _ = press_drawn(&mut state, &cx, false, off);
    assert!(
        !state
            .inner()
            .rows()
            .iter()
            .any(|r| r.item == Item::KefCode(0))
            || state
                .inner()
                .rows()
                .iter()
                .any(|r| r.item == Item::KefCode(0) && r.done),
        "no copy on Paper waits for a scan"
    );
    let (_, hits) = drawn(&state, &cx, false);
    assert!(!hits.contains(&Pressing::Own(Press::KefScan)));
}

/// Invariant: The passphrase typed for the code is wiped by a stick arriving, by Back to the checklist and by a lock, and a seal answered after Back is dropped: no code is kept and nothing goes to the Outbox.
/// Regression: The typed passphrase stayed in the backup's state after the item was left, or a late seal put a code in the Outbox for an item no longer open.
/// Owner: app
#[test]
fn the_typed_passphrase_goes_at_a_stick_back_and_a_lock_and_a_late_seal_is_dropped() {
    let view = TestView::device();
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let mut state = on_the_code(&cx);
    type_twice(&mut state, &cx, "correct horse");
    assert!(state.inner().kef().typed());
    let stick = TestView::device().with_stick_attached();
    let stick_cx = on(&stick, &held);
    let _ = faraday_app_test::seen(<BackUp as Feature>::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &stick_cx,
    ));
    assert!(!state.inner().kef().typed(), "a stick wipes it");

    let (_, answer) = sealing(&mut state, &cx);
    let _ = press_bar(&mut state, &cx, Pressing::Back);
    assert_eq!(state.inner().at(), Step::Checklist);
    assert!(!state.inner().kef().typed(), "Back wipes it");
    let late = route(&mut state, &cx, answer(Done::SealKef(Ok(code()))));
    assert!(late.changes.is_empty(), "nothing goes to the Outbox");
    assert!(state.inner().kef().code(0).is_none());

    let mut state = on_the_code(&cx);
    type_twice(&mut state, &cx, "correct horse");
    faraday_kernel::AtLock::at_lock(&mut state);
    assert!(!state.inner().kef().typed(), "a lock wipes it");
}

/// Invariant: Make the code with a stick in, with the two passphrases typed differently or none typed, and Check with no passphrase typed or a stick in, are refused by the container's Continue with its reason at the foot, and nothing is drawn, sealed or opened.
/// Regression: The item's Continue was live and its press drew the reason in the card as a lost line, or, on Check, did nothing at all.
/// Owner: app
#[test]
fn make_and_check_are_refused_at_the_foot_with_their_reason() {
    let view = TestView::device();
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let stick = TestView::device().with_stick_attached();
    let stick_cx = on(&stick, &held);
    let mut state = on_the_code(&cx);
    let _ = kef(
        &mut state,
        &cx,
        KefMsg::Pass(PassMsg::FillFirst(SecretText::of("correct horse"))),
    );
    let _ = kef(
        &mut state,
        &cx,
        KefMsg::Pass(PassMsg::FillAgain(SecretText::of("correct horsf"))),
    );
    assert!(continue_refused(&state, &cx), "two passphrases that differ");
    let fx = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert!(fx.changes.is_empty(), "no code is made of them");

    let mut state = on_the_code(&cx);
    refused_with(&mut state, &cx, EN.kef_refuse_passphrase);

    let mut state = on_the_code(&cx);
    type_twice(&mut state, &cx, "correct horse");
    refused_with(&mut state, &stick_cx, EN.read_need_no_stick);

    let mut state = on_the_code(&cx);
    let (_, answer) = sealing(&mut state, &cx);
    let _ = route(&mut state, &cx, answer(Done::SealKef(Ok(code()))));
    open_check(&mut state, &cx);
    refused_with(&mut state, &cx, EN.seed_read_type_passphrase);
    let _ = kef(
        &mut state,
        &cx,
        KefMsg::CheckPass(PassMsg::FillFirst(SecretText::of("correct horse"))),
    );
    refused_with(&mut state, &stick_cx, EN.read_need_no_stick);
}

/// Invariant: Leaving the page keeps the passphrases typed on the Krux code item, and a seal or an open under way, until a lock: on return the item makes the code with them, a seal's answer makes its code and an open's answer checks it; a lock wipes them. Skip wipes Check my code's passphrase.
/// Regression: The typed passphrase was gone when the person came back to the backup, a seal or an open under way was stopped by a page left and never came back, the passphrase outlived a lock, or Skip kept Check my code's passphrase.
/// Owner: app
#[test]
fn leaving_the_page_keeps_the_passphrase_and_a_seal_until_a_lock_and_skip_wipes_the_check() {
    let view = TestView::device();
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let leave = |state: &mut Run| {
        faraday_app_test::seen(<BackUp as Feature>::notice(state, &Notice::Left, &cx))
    };
    let make = |state: &Run| {
        let (texts, _) = drawn(state, &cx, false);
        texts.iter().any(|t| t == EN.kef_form_make)
    };

    // Typed and left: back on the item, the passphrase is kept and Make the code takes it; a
    // lock wipes it.
    let mut state = on_the_code(&cx);
    type_twice(&mut state, &cx, "correct horse");
    let _ = leave(&mut state);
    assert_eq!(state.inner().at(), Step::Item(Item::KefCode(0)));
    assert!(make(&state), "Continue reads Make the code");
    assert!(
        !continue_refused(&state, &cx),
        "the passphrase typed is kept"
    );
    faraday_kernel::AtLock::at_lock(&mut state);
    assert!(
        !faraday_kernel::AtLock::holds(&state).typed,
        "a lock wipes it"
    );

    // Left while the seal runs: nothing is stopped, and its answer makes the code.
    let mut state = on_the_code(&cx);
    let (_, answer) = sealing(&mut state, &cx);
    assert!(leave(&mut state).changes.is_empty(), "no stop is asked");
    let _ = route(&mut state, &cx, answer(Done::SealKef(Ok(code()))));
    assert!(!make(&state), "the code is made");

    // Skip, then Check my code again: its field is empty.
    let mut state = on_the_code(&cx);
    let (_, answer) = sealing(&mut state, &cx);
    let _ = route(&mut state, &cx, answer(Done::SealKef(Ok(code()))));
    checking(&mut state, &cx, "correct horse");
    let skip = button(&state, &cx, EN.krux_check_skip, Press::KefSkip);
    let _ = press_drawn(&mut state, &cx, false, skip);
    open_check(&mut state, &cx);
    refused_with(&mut state, &cx, EN.seed_read_type_passphrase);

    // Left while the code opens: the open goes on and its answer checks the code.
    let _ = kef(
        &mut state,
        &cx,
        KefMsg::CheckPass(PassMsg::FillFirst(SecretText::of("correct horse"))),
    );
    let (_, answer) = asked(press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::continue_hit(),
    ));
    assert!(leave(&mut state).changes.is_empty(), "no stop is asked");
    let _ = route(&mut state, &cx, answer(Done::CheckKef(Ok(true))));
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == EN.kef_checked),
        "the code is checked"
    );
}

/// Invariant: A seed's Krux code planned on a stick and not on Paper has no drawn copy to scan, so the code checked ends its item.
/// Regression: The item waited for a scan of a drawn copy that the plan does not make.
/// Owner: app
#[test]
fn a_checked_code_kept_on_a_stick_alone_ends_the_item() {
    let view = TestView::device();
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let mut state = on_the_code_at(&cx, Zone::NewStick(0));
    let (_, answer) = sealing(&mut state, &cx);
    let _ = route(&mut state, &cx, answer(Done::SealKef(Ok(code()))));
    let (_, hits) = drawn(&state, &cx, false);
    assert!(
        !hits.contains(&Pressing::Own(Press::KefScan)),
        "no copy on Paper"
    );
    checking(&mut state, &cx, "correct horse");
    let (_, answer) = asked(press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::continue_hit(),
    ));
    let _ = route(&mut state, &cx, answer(Done::CheckKef(Ok(true))));
    assert!(
        state
            .inner()
            .rows()
            .iter()
            .any(|r| r.item == Item::KefCode(0) && r.done),
        "checked, the item is done"
    );
}

//! The copy item's body, by what a person copying a seed by hand would notice: the seed shown
//! behind the device check and gone once the item is left or the device locks, and Check my copy
//! typed back, naming the first word that differs and marking the item done on a match.

use faraday_app_test::TestView;
use faraday_kernel::{AtLock, Ctx, FlowMsg};
use faraday_plan::Item;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::FlowPress;
use faraday_strings::EN;

use crate::board::{BoardPress, Thing, Zone};
use crate::tests::{Pressing, Run, drawn, held, on, press_bar, press_drawn};
use crate::{Out, Own, Press};

/// The test seed's word, twenty-four times over.
const WORD: &str = "bacon";

/// A backup of the test wallet with its checklist made, the templates' item passed by its own
/// Done, so the copy item is the card open.
fn on_the_copy(cx: &Ctx<'_>) -> Run {
    on_the_copy_with(cx, &[])
}

/// As [`on_the_copy`], the board's `presses` pressed on the plan first.
fn on_the_copy_with(cx: &Ctx<'_>, presses: &[BoardPress]) -> Run {
    use faraday_kernel::Feature;
    let (mut state, _) =
        <crate::BackUp as Feature>::start(&mut faraday_kernel::Carried::empty(), cx);
    let begin = FlowMsg::Own(Own::Begin {
        wallet: faraday_kernel::WalletId::minted(0),
        from: crate::From::Wallet,
    });
    let _ = <crate::BackUp as Feature>::update(&mut state, begin, cx);
    for p in presses {
        let _ = press_drawn(&mut state, cx, false, board(*p));
    }
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    let _ = press_drawn(&mut state, cx, false, own(Press::Open(Item::Templates)));
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().open_copy(), Some(crate::copy::Of::Words(0)));
    state
}

fn own(p: Press) -> Pressing {
    FlowPress::Own(p)
}

fn board(p: BoardPress) -> Pressing {
    own(Press::Board(Box::new(p)))
}

/// The plan's presses that copy the test seed as words and as a SeedQR at its one place.
const WITH_SEEDQR: [BoardPress; 2] = [
    BoardPress::Customize,
    BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1),
];

/// Whether the page draws the SeedQR's grid to copy by hand.
fn grid_drawn(state: &Run, cx: &Ctx<'_>) -> bool {
    drawn(state, cx, false)
        .1
        .contains(&own(Press::CopyRows(true)))
}

/// Whether the page draws the seed's word.
fn seed_drawn(state: &Run, cx: &Ctx<'_>) -> bool {
    drawn(state, cx, false).0.iter().any(|t| t == WORD)
}

/// Show the seed pressed, and the device check's answer to it, as the composite routes it.
fn show(state: &mut Run, cx: &Ctx<'_>) {
    let fx = press_drawn(state, cx, false, own(Press::CopyShow));
    let gate = match fx.outs.as_slice() {
        [Out::Reveal(gate)] => *gate,
        _ => panic!("Show the seed asks the device check"),
    };
    let _ = faraday_kernel::route::<crate::BackUp>(state, FlowMsg::Own(Own::Cleared(gate)), cx);
}

/// One key typed into the check, from the computer's keyboard.
fn key(state: &mut Run, cx: &Ctx<'_>, key: Key) {
    let _ = press_bar(
        state,
        cx,
        own(Press::CopyKey(Typed {
            key,
            by: KeyBy::Hardware,
        })),
    );
}

fn typed(state: &mut Run, cx: &Ctx<'_>, text: &str) {
    for ch in text.chars() {
        key(state, cx, Key::Char(ch));
    }
}

/// Invariant: The copy item's seed shows only once the device check clears Show the seed, and is gone when the item is left by Back, at Hide the seed and at a lock.
/// Regression: The seed was drawn at the press with no device check, or stayed in the backup's state after its item was closed or the device locked.
/// Owner: app
#[test]
fn the_seed_shows_after_the_device_check_and_goes_when_the_item_is_left_or_locked() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy(&cx);
    let fx = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    let [Out::Reveal(gate)] = fx.outs.as_slice() else {
        panic!("Show the seed asks the device check");
    };
    let gate = *gate;
    assert!(
        !seed_drawn(&state, &cx),
        "nothing shows before the check clears it"
    );
    let answer = |state: &mut Run| {
        let _ =
            faraday_kernel::route::<crate::BackUp>(state, FlowMsg::Own(Own::Cleared(gate)), &cx);
    };
    answer(&mut state);
    assert!(seed_drawn(&state, &cx), "the cleared press shows the seed");
    assert!(
        AtLock::holds(&state).typed,
        "the seed on show is a secret held"
    );

    // Hide the seed: the same button.
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    assert!(!seed_drawn(&state, &cx), "Hide the seed hides it");
    assert!(!AtLock::holds(&state).typed, "and keeps nothing of it");

    // Back leaves the item: open again, nothing is on show.
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    answer(&mut state);
    assert!(seed_drawn(&state, &cx));
    let _ = press_bar(&mut state, &cx, FlowPress::Back);
    assert!(
        !AtLock::holds(&state).typed,
        "leaving the item drops the seed"
    );
    let _ = press_drawn(&mut state, &cx, false, own(Press::Open(Item::Copy(0))));
    assert!(
        !seed_drawn(&state, &cx),
        "the item opens again with the seed hidden"
    );

    // A lock.
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    answer(&mut state);
    assert!(seed_drawn(&state, &cx));
    AtLock::at_lock(&mut state);
    assert!(!AtLock::holds(&state).typed, "a lock drops the seed");
}

/// Invariant: Check my copy hides the seed and takes the words typed back; a copy that differs names the first word that differs and leaves the item to do, and the matching copy, its last word taken by Enter, marks the item done.
/// Regression: The copy item had no check, so Continue could not pass it, or a copy was marked done without its words being compared with the seed.
/// Owner: app
#[test]
fn check_my_copy_names_the_word_that_differs_and_a_match_marks_the_item_done() {
    check_my_copy(TestView::device());
}

/// Invariant: In Faraday Demo, Check my copy names the first word that differs and the matching copy marks the item done, as on the device.
/// Regression: The copy check was wired for the device's view alone, so Demo's copy item could not be passed.
/// Owner: app
#[test]
fn check_my_copy_works_the_same_in_demo() {
    check_my_copy(TestView::demo());
}

fn check_my_copy(view: TestView) {
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy(&cx);
    show(&mut state, &cx);
    assert!(seed_drawn(&state, &cx));
    // The foot is Check my copy, the item's next action.
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.item_action_check_my));
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert!(!seed_drawn(&state, &cx), "the check hides the seed");

    let wrong = format!("{} about ", [WORD; 23].join(" "));
    typed(&mut state, &cx, &wrong);
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == "Word 24 differs from the seed"),
        "the first word that differs is named: {texts:?}"
    );
    assert!(
        !state.inner().rows()[1].done,
        "a copy that differs is not done"
    );

    // The words before it stay: the last is typed again and taken by Enter.
    typed(&mut state, &cx, WORD);
    key(&mut state, &cx, Key::Enter);
    assert!(
        state.inner().rows()[1].done,
        "the matching copy marks the item done"
    );
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.copy_check_your_copy));
    assert!(
        !AtLock::holds(&state).typed,
        "nothing typed is kept after the match"
    );
}

/// Invariant: Where the plan copies the seed as a SeedQR, the copy item offers Standard and Compact SeedQR and draws the grid to copy only once the device check clears Show the seed; Hide, leaving the item and a lock each take the grid away with the words.
/// Regression: The SeedQR, which is the seed, was drawn before the device check, or stayed in the backup's state after the seed was hidden, the item left or the device locked.
/// Owner: app
#[test]
fn the_seedqr_grid_shows_with_the_seed_and_goes_with_it() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy_with(&cx, &WITH_SEEDQR);
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.backup_compact_seedqr));
    assert!(!grid_drawn(&state, &cx), "no grid before the device check");
    show(&mut state, &cx);
    assert!(grid_drawn(&state, &cx), "the cleared press draws the grid");
    // Compact makes the code again; still drawn.
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyCompact(true)));
    assert!(grid_drawn(&state, &cx));

    // Hide the seed hides the grid too.
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    assert!(
        !grid_drawn(&state, &cx),
        "Hide the seed takes the grid away"
    );
    assert!(!AtLock::holds(&state).typed, "and keeps nothing of it");

    // Back leaves the item.
    show(&mut state, &cx);
    assert!(grid_drawn(&state, &cx));
    let _ = press_bar(&mut state, &cx, FlowPress::Back);
    assert!(
        !AtLock::holds(&state).typed,
        "leaving the item drops the grid"
    );
    let _ = press_drawn(&mut state, &cx, false, own(Press::Open(Item::Copy(0))));
    assert!(!grid_drawn(&state, &cx));

    // A lock.
    show(&mut state, &cx);
    assert!(grid_drawn(&state, &cx));
    AtLock::at_lock(&mut state);
    assert!(!AtLock::holds(&state).typed, "a lock drops the grid");
}

/// The test seed's words as a Standard SeedQR reads them: four digits a word.
fn seedqr_digits(word: &str) -> String {
    let n = faraday_bip::bip39::Language::English
        .index_of(word)
        .expect("an English word");
    format!("{n:04}").repeat(24)
}

/// A scan of the drawn SeedQR, read as the camera gives it, routed as the composite routes it.
fn scanned(state: &mut Run, cx: &Ctx<'_>, digits: &str) {
    let fx = press_drawn(state, cx, false, own(Press::CopyScan));
    assert!(
        matches!(fx.outs.as_slice(), [Out::Scan(_)]),
        "Scan my copy opens the camera"
    );
    let text = faraday_text::secret::SecretText::of(digits);
    let _ =
        faraday_kernel::route::<crate::BackUp>(state, FlowMsg::Own(Own::StringScanned(text)), cx);
}

/// Invariant: With a camera listed, a SeedQR copy is checked by Scan my copy: a scan of another seed names the first word that differs and counts the scans without a match, and the item is done only once the typed words and the scan have both matched.
/// Regression: A seed copied as words and a SeedQR was marked done on its typed words alone, with the drawn SeedQR never checked.
/// Owner: app
#[test]
fn a_seedqr_copy_is_done_only_once_its_scan_matches_too() {
    let view = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy_with(&cx, &WITH_SEEDQR);
    scanned(&mut state, &cx, &seedqr_digits("abandon"));
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == "Word 1 differs from the seed"),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "1 scans without a match"),
        "{texts:?}"
    );
    // The words typed back match, but the SeedQR is not checked yet.
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, &[WORD; 24].join(" "));
    key(&mut state, &cx, Key::Enter);
    assert!(
        !state.inner().rows()[1].done,
        "the SeedQR copy is still to check"
    );
    scanned(&mut state, &cx, &seedqr_digits(WORD));
    assert!(
        state.inner().rows()[1].done,
        "both forms matched: the item is done"
    );
    let (_, hits) = drawn(&state, &cx, false);
    assert!(
        !hits.contains(&own(Press::CopyScan)),
        "a matched scan is not offered again"
    );
}

/// Invariant: Keep the words only on a SeedQR copy's item takes the seed's SeedQR off the plan: the scan is no longer asked, and the typed words alone mark the item done.
/// Regression: A SeedQR copy that would not scan left the copy item with no way to be done.
/// Owner: app
#[test]
fn keep_the_words_only_drops_the_seedqr_check() {
    let view = TestView::device().with_cameras(vec![camera()]);
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy_with(&cx, &WITH_SEEDQR);
    for _ in 0..3 {
        scanned(&mut state, &cx, &seedqr_digits("abandon"));
    }
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == "3 scans without a match"),
        "{texts:?}"
    );
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyKeepWords));
    let (_, hits) = drawn(&state, &cx, false);
    assert!(
        !hits.contains(&own(Press::CopyScan)),
        "no scan is asked once the words are kept"
    );
    assert!(
        !hits.contains(&own(Press::CopyCompact(true))),
        "the SeedQR block is gone"
    );
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, &[WORD; 24].join(" "));
    key(&mut state, &cx, Key::Enter);
    assert!(
        state.inner().rows()[1].done,
        "the words alone now mark the item done"
    );
}

fn camera() -> faraday_port::camera::CameraInfo {
    faraday_port::camera::CameraInfo {
        id: faraday_port::camera::CameraId(faraday_port::Text::of("cam")),
        name: faraday_port::Text::of("Camera"),
    }
}

/// Invariant: The Templates item names the blank templates to print from Faraday Starter, by form, word count and copy, so the person prints the right sheets before copying by hand.
/// Regression: The Templates item opened to a title and Done, with nothing saying what to print or where.
/// Owner: app
#[test]
fn the_templates_item_names_what_to_print_from_the_starter() {
    use faraday_kernel::Feature;
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) =
        <crate::BackUp as Feature>::start(&mut faraday_kernel::Carried::empty(), &cx);
    let begin = FlowMsg::Own(Own::Begin {
        wallet: faraday_kernel::WalletId::minted(0),
        from: crate::From::Wallet,
    });
    let _ = <crate::BackUp as Feature>::update(&mut state, begin, &cx);
    for p in WITH_SEEDQR {
        let _ = press_drawn(&mut state, &cx, false, board(p));
    }
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let _ = press_drawn(&mut state, &cx, false, own(Press::Open(Item::Templates)));
    let (texts, _) = drawn(&state, &cx, false);
    let line = "Print 1 from Faraday Starter: Blank templates, BIP-39 words, 24 words, Both";
    assert!(texts.iter().any(|t| t == line), "{texts:?}");
}

/// Invariant: A match of a seed whose words the plan keeps at more than one place asks Which copy was this?, one button a place, and the answer closes the question.
/// Regression: With two copies of the seed, a match did not say which copy it checked, so the other copy was taken for checked too.
/// Owner: app
#[test]
fn a_match_with_two_copies_asks_which_copy_it_was() {
    use crate::board::Chip;
    use crate::board::menu::Verb;
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_copy_with(
        &cx,
        &[
            BoardPress::Customize,
            BoardPress::Menu(Chip::Placed(Zone::Paper(0), Thing::Seed(0))),
            BoardPress::MenuVerb(Verb::Copy),
            BoardPress::MenuTo(Zone::Paper(1)),
        ],
    );
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    typed(&mut state, &cx, &[WORD; 24].join(" "));
    key(&mut state, &cx, Key::Enter);
    let (texts, hits) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == EN.copy_check_which_copy),
        "{texts:?}"
    );
    assert!(hits.contains(&own(Press::CopyWhich(0))));
    assert!(hits.contains(&own(Press::CopyWhich(1))));
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyWhich(1)));
    let (texts, _) = drawn(&state, &cx, false);
    assert!(!texts.iter().any(|t| t == EN.copy_check_which_copy));
    assert!(
        state.inner().marks().which.contains(&(0, 1)),
        "the answer is kept"
    );
}

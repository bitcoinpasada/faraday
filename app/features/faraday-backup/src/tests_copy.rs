//! The copy item's body, by what a person copying a seed by hand would notice: the seed shown
//! behind the device check and gone once the item is left or the device locks, and Check my copy
//! typed back, naming the first word that differs and marking the item done on a match.

use faraday_app_test::TestView;
use faraday_kernel::{AtLock, Ctx, FlowMsg};
use faraday_plan::Item;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::FlowPress;
use faraday_strings::EN;

use crate::tests::{Pressing, Run, drawn, held, on, press_bar, press_drawn};
use crate::{Out, Own, Press};

/// The test seed's word, twenty-four times over.
const WORD: &str = "bacon";

/// A backup of the test wallet with its checklist made, the templates' item passed by its own
/// Done, so the copy item is the card open.
fn on_the_copy(cx: &Ctx<'_>) -> Run {
    use faraday_kernel::Feature;
    let (mut state, _) = <crate::BackUp as Feature>::start(&mut faraday_kernel::Carried::empty(), cx);
    let begin = FlowMsg::Own(Own::Begin {
        wallet: faraday_kernel::WalletId::minted(0),
        from: crate::From::Wallet,
    });
    let _ = <crate::BackUp as Feature>::update(&mut state, begin, cx);
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    let _ = press_drawn(&mut state, cx, false, own(Press::Open(Item::Templates)));
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().open_copy(), Some(crate::copy::Of::Words(0)));
    state
}

fn own(p: Press) -> Pressing {
    FlowPress::Own(p)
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
    assert!(!seed_drawn(&state, &cx), "nothing shows before the check clears it");
    let answer = |state: &mut Run| {
        let _ = faraday_kernel::route::<crate::BackUp>(
            state,
            FlowMsg::Own(Own::Cleared(gate)),
            &cx,
        );
    };
    answer(&mut state);
    assert!(seed_drawn(&state, &cx), "the cleared press shows the seed");
    assert!(AtLock::holds(&state).typed, "the seed on show is a secret held");

    // Hide the seed: the same button.
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    assert!(!seed_drawn(&state, &cx), "Hide the seed hides it");
    assert!(!AtLock::holds(&state).typed, "and keeps nothing of it");

    // Back leaves the item: open again, nothing is on show.
    let _ = press_drawn(&mut state, &cx, false, own(Press::CopyShow));
    answer(&mut state);
    assert!(seed_drawn(&state, &cx));
    let _ = press_bar(&mut state, &cx, FlowPress::Back);
    assert!(!AtLock::holds(&state).typed, "leaving the item drops the seed");
    let _ = press_drawn(&mut state, &cx, false, own(Press::Open(Item::Copy(0))));
    assert!(!seed_drawn(&state, &cx), "the item opens again with the seed hidden");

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
    assert!(!state.inner().rows()[1].done, "a copy that differs is not done");

    // The words before it stay: the last is typed again and taken by Enter.
    typed(&mut state, &cx, WORD);
    key(&mut state, &cx, Key::Enter);
    assert!(state.inner().rows()[1].done, "the matching copy marks the item done");
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.copy_check_your_copy));
    assert!(!AtLock::holds(&state).typed, "nothing typed is kept after the match");
}

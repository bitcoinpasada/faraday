//! Generate with dice on Make a new vault, through the composite that hosts the randomness
//! feature's entry: the rolls go to it, its words into the passphrase, and it goes with the form.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Ctx, Feature, Top};
use faraday_port::event::Key;
use faraday_present::FlowPress;
use faraday_randomness::Pad;
use faraday_vault_list::CreatePress;

use super::start;
use crate::{Msg, Press, State, Vaults};

/// Gives `msg` and every message it leads to; whether the Pull sheet was asked for.
fn drive(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> bool {
    let mut asked = false;
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        asked |= fx.outs.iter().any(|o| matches!(o, Top::PullAsked));
        queue.extend(fx.thens);
    }
    asked
}

fn create(p: CreatePress) -> Msg {
    Msg::from(Press::List(faraday_vault_list::Press::Flow(
        FlowPress::Own(p),
    )))
}

/// `key` typed in the rolls' box, as its route brings it.
fn typed(key: Key) -> Pad {
    Pad::Key(faraday_port::event::Typed {
        key,
        by: faraday_port::event::KeyBy::Hardware,
    })
}

/// Make a new vault with Generate with dice pressed.
fn rolling(cx: &Ctx<'_>, view: &TestView) -> State {
    let mut state = start(view);
    for msg in [
        Msg::from(Press::List(faraday_vault_list::Press::Create)),
        create(CreatePress::Dice(0)),
    ] {
        let _ = drive(&mut state, msg, cx);
    }
    state
}

fn rolls(state: &State) -> usize {
    state.dice.entry().0.rolls().len()
}

/// The bits of the passphrase, known only while it is the words the dice made, typed twice alike.
fn bits(state: &State) -> Option<f32> {
    state.list.inner().form().and_then(|f| f.phrase_bits(0, ""))
}

/// Invariant: Generate with dice takes a roll from its pad and from the keyboard, and Enter, as Use, fills both boxes of the passphrase with the words the rolls made and puts the entry away.
/// Regression: no page opened the entry, so the rolls went nowhere and their words into no passphrase.
/// Owner: app
#[test]
fn rolled_words_become_the_passphrase() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = rolling(&cx, &view);
    for n in 0..30 {
        let msg = if n % 2 == 0 {
            create(CreatePress::Pad(Pad::Face(1)))
        } else {
            create(CreatePress::Pad(typed(Key::Char('1'))))
        };
        let _ = drive(&mut state, msg, &cx);
    }
    assert_eq!(rolls(&state), 30);
    assert!(bits(&state).is_none());
    let enter = create(CreatePress::Pad(typed(Key::Enter)));
    let _ = drive(&mut state, enter, &cx);
    assert!(
        bits(&state).is_some_and(|b| b > 77.0),
        "six words of the long list"
    );
    assert!(!state.dice.entry().0.is_open() && !state.list.inner().dice_open());
}

/// Invariant: with a stick in, the open dice entry takes no roll, by its pad or the keyboard, a press on it asks for the stick out, and the roll is not made once the stick goes; the words made before it came leave with the passphrase.
/// Regression: the entry took rolls, the passphrase they make, with a stick in.
/// Owner: app
#[test]
fn no_roll_is_taken_with_a_stick_in() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut state = rolling(&cx, &view);
    let _ = drive(&mut state, create(CreatePress::Pad(Pad::Face(1))), &cx);
    assert!(drive(
        &mut state,
        create(CreatePress::Pad(Pad::Face(2))),
        &stick.ctx()
    ));
    let three = create(CreatePress::Pad(typed(Key::Char('3'))));
    let _ = drive(&mut state, three, &stick.ctx());
    let _ = drive(&mut state, Msg::StickOut, &cx);
    assert_eq!(rolls(&state), 1, "the roll before the stick came");
    for _ in 0..4 {
        let _ = drive(&mut state, create(CreatePress::Pad(Pad::Face(1))), &cx);
    }
    let _ = drive(&mut state, create(CreatePress::Pad(Pad::Use)), &cx);
    assert!(state.holds().typed);
    state.stick_arrived();
    assert!(!state.holds().typed && bits(&state).is_none());
}

/// Invariant: the rolls are typed secrets while the entry is open, and Cancel of Make a new vault wipes them with the form.
/// Regression: the rolls outlived the form, so they were held with nothing on screen to say so (main 22eff8941).
/// Owner: app
#[test]
fn the_rolls_go_with_the_form() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = rolling(&cx, &view);
    let _ = drive(&mut state, create(CreatePress::Pad(Pad::Face(1))), &cx);
    assert!(state.holds().typed);
    for p in [FlowPress::Cancel, FlowPress::CancelSure] {
        let _ = drive(
            &mut state,
            Msg::from(Press::List(faraday_vault_list::Press::Flow(p))),
            &cx,
        );
    }
    assert!(!state.list.inner().creating());
    assert!(!state.holds().typed && !state.dice.entry().0.is_open());
}

//! Generate with dice on the Krux tool, through the composite that hosts the randomness feature's
//! entry: its rolls live only as long as the card they are for.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Carried, Ctx, FactsChanged, Feature, FlowMsg, Notice};
use faraday_krux::{Own, Press, Slot, Source, Step};
use faraday_pass_field::Msg as Pass;
use faraday_port::event::Key;
use faraday_randomness::Pad;
use faraday_text::secret::SecretText;

use crate::{Keys, Msg, State};

/// Gives `msg` and every message it leads to; what goes up is not this file's.
fn drive(state: &mut State, msg: Msg, cx: &Ctx<'_>) {
    let _ = super::settle(state, msg, cx);
}

fn own(own: Own) -> Msg {
    Msg::Krux(FlowMsg::Own(own))
}

/// A 1 typed in the rolls' box, as its route brings it.
fn one() -> Pad {
    Pad::Key(faraday_port::event::Typed {
        key: Key::Char('1'),
        by: faraday_port::event::KeyBy::Hardware,
    })
}

/// The Krux tool's Make card with Generate with dice pressed and three rolls in.
fn rolling(cx: &Ctx<'_>) -> State {
    let mut state = Keys::start(&mut Carried::empty(), cx).0;
    let text = Pass::Fill(SecretText::of("a text"));
    for msg in [
        Msg::Krux(FlowMsg::Forward),
        own(Own::from(Press::Source(Source::Typed))),
        own(Own::Pass(Slot::Text, text)),
        Msg::Krux(FlowMsg::Forward),
        own(Own::from(Press::Dice)),
        own(Own::from(Press::Pad(Pad::Face(1)))),
        own(Own::from(Press::Pad(one()))),
        own(Own::from(Press::Pad(one()))),
    ] {
        drive(&mut state, msg, cx);
    }
    assert!(state.krux.inner().step() == Step::Make);
    assert_eq!(state.krux_dice.entry().0.rolls().len(), 3);
    state
}

/// Invariant: The Krux tool's rolls are a typed secret for as long as its dice entry is open, and are wiped with it by a stick put in, by the tool's Cancel once Discard is pressed, and by a lock, after which the card has its passphrase again.
/// Regression: The rolls outlive the card they were made on, held with nothing on the screen to say so.
/// Owner: app
#[test]
fn the_krux_tools_rolls_go_with_its_card() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let gone = |state: &State, why: &str| {
        assert!(!state.krux_dice.entry().0.is_open(), "{why}: the entry");
        assert!(!state.krux_dice.holds().typed, "{why}: the rolls");
        assert!(!state.krux.inner().dice_open(), "{why}: the card");
    };

    let mut state = rolling(&cx);
    assert!(state.krux_dice.holds().typed);
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let told = Notice::Facts(FactsChanged::Sticks);
    for msg in seen(Keys::notice(&mut state, &told, &stick.ctx())).thens {
        drive(&mut state, msg, &stick.ctx());
    }
    gone(&state, "a stick");

    let mut state = rolling(&cx);
    drive(&mut state, Msg::Krux(FlowMsg::Cancel), &cx);
    assert!(state.krux_dice.entry().0.is_open(), "Cancel asks first");
    drive(&mut state, Msg::Krux(FlowMsg::CancelSure), &cx);
    gone(&state, "Discard");

    let mut state = rolling(&cx);
    state.at_lock();
    gone(&state, "a lock");
}

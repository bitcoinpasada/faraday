//! Add randomness, the dice entry and the die as a person sees them: each press here is one the
//! presented screen draws.

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_kernel::session::{self, NoRandomness};
use faraday_kernel::{AnyChange, Done, FactsChanged, Feature, Notice, route};
use faraday_organisms::content::Block;
use faraday_organisms::{Look, Offered, PadModel};
use faraday_port::bytes::Bytes;
use faraday_present::Present;
use faraday_strings::EN;

use crate::{Msg, Offers, Out, Pad, Press, Randomness, State};
use faraday_dice::Act;

fn run(state: &mut State, view: &TestView, msg: Msg) -> Seen<Msg, Out> {
    seen(route::<Randomness>(state, msg, &view.ctx()))
}

/// The buttons the screen draws: label, chosen, what a press offers.
fn buttons(state: &State, view: &TestView) -> Vec<(String, bool, Offered<Press>)> {
    view.showing(|view, show| {
        let model = <Randomness as Present>::present(state, view, show);
        model
            .0
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Buttons(items) => Some(
                    items
                        .iter()
                        .map(|i| (i.label.as_str().to_owned(), i.chosen, i.offered.clone()))
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .flatten()
            .collect()
    })
}

/// Presses the button the screen labels `label`.
fn tap(state: &mut State, view: &TestView, label: &str) -> Seen<Msg, Out> {
    let found = buttons(state, view)
        .into_iter()
        .find(|(l, _, _)| l == label)
        .unwrap_or_else(|| panic!("no button {label} on the screen"));
    match found.2 {
        Offered::Yes(p) | Offered::Refused(p, _) => run(state, view, Msg::from(p)),
        Offered::No => panic!("{label} takes no press"),
    }
}

/// The card pad: each rank's and each suit's look and press.
type Keys = Vec<(Look, Press)>;

fn card_pad(state: &State, view: &TestView) -> (Keys, Keys) {
    view.showing(|view, show| {
        let model = <Randomness as Present>::present(state, view, show);
        model
            .0
            .0
            .iter()
            .find_map(|b| match b {
                Block::Pad(PadModel::Cards { ranks, suits, .. }) => Some((
                    ranks.iter().map(|f| (f.look, f.press.clone())).collect(),
                    suits.iter().map(|f| (f.look, f.press.clone())).collect(),
                )),
                _ => None,
            })
            .unwrap_or_default()
    })
}

fn pressed(state: &mut State, view: &TestView, p: Press) -> Seen<Msg, Out> {
    run(state, view, Msg::from(p))
}

/// Invariant: A suit key takes no press until a rank is picked, and a card already drawn from the deck is dimmed.
/// Regression: Every suit was drawn live, and a card drawn twice was only found by its note after the press.
/// Owner: app
#[test]
fn a_suit_waits_for_a_rank_and_a_drawn_card_is_dimmed() {
    let view = TestView::device();
    let mut state = State::new(Offers::default());
    let _ = tap(&mut state, &view, EN.own_source_cards);
    let (ranks, suits) = card_pad(&state, &view);
    assert!(suits.iter().all(|(look, _)| *look == Look::Disabled));
    let _ = pressed(&mut state, &view, ranks[0].1.clone());
    let (_, suits) = card_pad(&state, &view);
    assert!(suits.iter().all(|(look, _)| *look == Look::Secondary));
    let _ = pressed(&mut state, &view, suits[0].1.clone());
    // The same rank again: its first suit is gone, the others are not.
    let _ = pressed(&mut state, &view, ranks[0].1.clone());
    let (_, suits) = card_pad(&state, &view);
    assert_eq!(suits[0].0, Look::Disabled);
    assert_eq!(suits[1].0, Look::Secondary);
}

fn demo() -> TestView {
    TestView::demo().with_selftest_passed()
}

/// Invariant: The die lands as time passes: a roll's value is in the rolls at once, the die shows it tumbling, and the clock's tick ends the tumble on the face of the last value.
/// Regression: The tick was not wired, so the die tumbled for ever and never showed the face rolled.
/// Owner: app
#[test]
fn the_tick_lands_the_tumble_on_the_rolled_face() {
    let view = demo();
    let mut state = State::new(Offers {
        pointer_keys: false,
        roller: true,
    });
    let _ = run(&mut state, &view, Msg::Press(Press::DiceOpen(0)));
    let mut s = run(
        &mut state,
        &view,
        Msg::from(Press::Dice(Pad::Roller(Act::Roll))),
    );
    let (any, reply) = changed(s.changes.remove(0));
    assert!(matches!(any, AnyChange::Session(session::Change::Draw(_))));
    // Byte 3 makes a 4.
    let mut bytes = vec![255u8; 32];
    bytes[31] = 3;
    let msg = reply(Done::Session(session::Done::Draw(Ok::<_, NoRandomness>(
        Bytes::new(bytes),
    ))))
    .0;
    let _ = run(&mut state, &view, msg);
    assert_eq!(rolls_of(&state), "4");
    assert!(state.dice.roller().active());
    let later = demo().with_now(60_000);
    let _ = seen(<Randomness as Feature>::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Time),
        &later.ctx(),
    ));
    assert!(!state.dice.roller().active());
    assert_eq!(state.dice.roller().shown(), 4);
}

fn rolls_of(state: &State) -> String {
    state.dice.rolls().to_string()
}

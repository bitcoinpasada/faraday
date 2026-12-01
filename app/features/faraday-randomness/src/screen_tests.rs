//! Add randomness, the dice entry and the die as a person sees them: each press here is one the
//! presented screen draws.

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_kernel::session::{self, NoRandomness};
use faraday_kernel::{AnyChange, Done, FactsChanged, Feature, Notice, route};
use faraday_organisms::content::Block;
use faraday_organisms::{Look, Offered, PadModel};
use faraday_port::Text;
use faraday_port::ask::AskId;
use faraday_port::bytes::Bytes;
use faraday_port::camera::{CameraId, CameraInfo, Started};
use faraday_present::Present;
use faraday_strings::EN;

use crate::roller::Act;
use crate::{Ask, Msg, Offers, Out, Pad, Press, Randomness, State, dice_entry_blocks};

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

/// The pad the screen draws, as a model's presses by kind.
fn dice_pad(state: &State, view: &TestView) -> Vec<(String, Press)> {
    view.showing(|view, show| {
        let model = <Randomness as Present>::present(state, view, show);
        model
            .0
            .0
            .iter()
            .find_map(|b| match b {
                Block::Pad(PadModel::Dice { faces, .. }) => Some(
                    faces
                        .iter()
                        .map(|f| (f.label.as_str().to_owned(), f.press.clone()))
                        .collect(),
                ),
                _ => None,
            })
            .unwrap_or_default()
    })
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

/// Invariant: Add is on the screen only once the batch holds an entry; pressing it hands the batch to the session and the screen then offers Done and Another in place of the sources.
/// Regression: Add was drawn over an empty batch, or the page still showed the pad after a batch was added.
/// Owner: app
#[test]
fn add_appears_with_the_first_roll_and_the_page_then_says_done() {
    let view = TestView::device();
    let mut state = State::new(Offers::default());
    let _ = tap(&mut state, &view, EN.own_source_dice);
    let _ = tap(&mut state, &view, EN.keygen_buttons);
    assert!(
        !buttons(&state, &view).iter().any(|(l, ..)| l == EN.own_add),
        "Add over an empty batch"
    );
    let three = dice_pad(&state, &view)
        .into_iter()
        .find(|(l, _)| l == "3")
        .map(|(_, p)| p)
        .expect("the pad has a 3");
    let _ = pressed(&mut state, &view, three);
    let added = tap(&mut state, &view, EN.own_add);
    assert_eq!(added.changes.len(), 1);
    let labels: Vec<String> = buttons(&state, &view)
        .into_iter()
        .map(|(l, ..)| l)
        .collect();
    assert!(labels.iter().any(|l| l == EN.app_done));
    assert!(labels.iter().any(|l| l == EN.silent_another));
    assert!(!labels.iter().any(|l| l == EN.own_source_dice));
}

fn cameras() -> Vec<CameraInfo> {
    vec![CameraInfo {
        id: CameraId(Text::of("cam")),
        name: Text::of("Camera"),
    }]
}

/// Invariant: The shutter takes no press until a camera picture is held; the Camera source is listed only where a camera exists.
/// Regression: The shutter was drawn live over a camera that had sent nothing, so Take a picture reported no picture.
/// Owner: app
#[test]
fn the_shutter_waits_for_a_picture_and_the_camera_source_for_a_camera() {
    let none = TestView::device();
    let state = State::new(Offers::default());
    assert!(
        !buttons(&state, &none)
            .iter()
            .any(|(l, ..)| l == EN.own_source_camera)
    );

    let view = TestView::device().with_cameras(cameras());
    let mut state = State::new(Offers::default());
    let _ = tap(&mut state, &view, EN.own_source_camera);
    let shutter = |s: &State| {
        buttons(s, &view)
            .into_iter()
            .find(|(l, ..)| l == EN.create_camera_shutter)
            .map(|(_, _, o)| o)
            .expect("the shutter is drawn")
    };
    assert!(matches!(shutter(&state), Offered::No));
    let stream = AskId {
        generation: 0,
        n: 7,
    };
    let _ = run(&mut state, &view, Msg::Camera(Ok(Started { stream })));
    let luma = Bytes::new((0..=255u8).cycle().take(1024).collect());
    let _ = run(&mut state, &view, Msg::Frame { stream, luma });
    assert!(matches!(shutter(&state), Offered::Yes(Press::Frame)));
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

fn ask() -> Ask<Press> {
    Ask {
        wrap: Press::Dice,
        on_rolls: Press::DiceOpen(0),
        roller: true,
        cost_bits: 0.0,
    }
}

/// The entry's blocks as the host would draw them: the buttons' labels with what they offer,
/// and the pad's presses.
type Drawn = (Vec<(String, Offered<Press>)>, Vec<(String, Press)>);

fn entry(state: &State) -> Drawn {
    let blocks = dice_entry_blocks(&state.dice, state.focus, &ask());
    let mut buttons = Vec::new();
    let mut pad = Vec::new();
    for b in &blocks {
        match b {
            Block::Buttons(items) => buttons.extend(
                items
                    .iter()
                    .map(|i| (i.label.as_str().to_owned(), i.offered.clone())),
            ),
            Block::Pad(PadModel::Dice { faces, .. }) => pad.extend(
                faces
                    .iter()
                    .map(|f| (f.label.as_str().to_owned(), f.press.clone())),
            ),
            _ => {}
        }
    }
    (buttons, pad)
}

/// Invariant: The dice entry offers Use only once the rolls make a whole word, and Use then hands the host the words.
/// Regression: Use was drawn live over rolls short of a word, so a press gave an empty passphrase.
/// Owner: app
#[test]
fn use_these_words_is_offered_with_the_first_whole_word() {
    let view = demo();
    let mut state = State::new(Offers {
        pointer_keys: false,
        roller: true,
        ..Offers::default()
    });
    let _ = run(&mut state, &view, Msg::Press(Press::DiceOpen(4)));
    let use_offer = |s: &State| {
        entry(s)
            .0
            .into_iter()
            .find(|(l, _)| l == EN.vault_use_these_words)
            .map(|(_, o)| o)
            .expect("Use is drawn")
    };
    assert!(matches!(use_offer(&state), Offered::No));
    for _ in 0..5 {
        let two = entry(&state)
            .1
            .into_iter()
            .find(|(l, _)| l == "2")
            .map(|(_, p)| p)
            .expect("the pad has a 2");
        let _ = pressed(&mut state, &view, two);
    }
    let Offered::Yes(use_press) = use_offer(&state) else {
        panic!("Use is not offered over a whole word");
    };
    let s = pressed(&mut state, &view, use_press);
    assert!(matches!(s.outs.as_slice(), [Out::Used { tag: 4, .. }]));
    // The pad has a Backspace key beside the six faces.
    let _ = run(&mut state, &view, Msg::Press(Press::DiceOpen(4)));
    assert!(
        entry(&state)
            .1
            .iter()
            .any(|(_, p)| *p == Press::Dice(Pad::Face(0)))
    );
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
        ..Offers::default()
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

/// Invariant: The dice entry's strength line is in the good tone once the words reach 77 bits and in the plain tone before.
/// Regression: The strength line was always plain, so reaching the strong passphrase showed no sign.
/// Owner: app
#[test]
fn the_strength_line_turns_good_at_77_bits() {
    let view = demo();
    let mut state = State::new(Offers::default());
    let _ = run(&mut state, &view, Msg::Press(Press::DiceOpen(0)));
    let good = |s: &State| {
        dice_entry_blocks(&s.dice, s.focus, &ask())
            .iter()
            .any(|b| matches!(b, Block::Good(_)))
    };
    // Five words of the EFF long list are 64.6 bits, six 77.5.
    for _ in 0..25 {
        let _ = pressed(&mut state, &view, Press::Dice(Pad::Face(1)));
    }
    assert!(!good(&state));
    for _ in 0..5 {
        let _ = pressed(&mut state, &view, Press::Dice(Pad::Face(1)));
    }
    assert!(good(&state));
}

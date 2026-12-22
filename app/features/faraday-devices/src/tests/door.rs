//! The door for new input devices: how one is let in, what keeps it out, and what closes the
//! door for the session.

use super::*;
use crate::{CODE_LEN, ENTER_QUIET_MS};

const KEYBOARD: (bool, bool, bool) = (true, false, false);
const POINTER: (bool, bool, bool) = (false, true, false);
const TOUCH: (bool, bool, bool) = (false, false, true);

/// The code [`drawn`]'s bytes give.
const CODE: &str = "acdefh";

/// What the adapter was told of device `id`: let in, kept out, or nothing.
fn decision(r: &Seen<Msg, Out>, id: u32) -> Option<bool> {
    r.orders.iter().find_map(|o| match o {
        Order::DecideInput { id: i, believed } if i.0 == id => Some(*believed),
        _ => None,
    })
}

/// Device `id` types `text`; what it was decided on the way.
fn types(state: &mut State, id: u32, text: &str) -> Option<bool> {
    text.chars().fold(None, |was, ch| {
        was.or(decision(&run(state, Msg::Typed { id, ch }), id))
    })
}

fn hit(state: &mut State, id: u32, hit: Hit) -> Seen<Msg, Out> {
    run(state, Msg::Hit { id, hit })
}

fn target(state: &mut State, id: u32, step: u8) -> Option<bool> {
    decision(&hit(state, id, Hit::Target { step, of: 3 }), id)
}

/// Device `id` plugged in and used, its sheet drawn with a target.
fn on_show(state: &mut State, id: u32, kinds: (bool, bool, bool)) {
    admit(state, id, kinds);
    let _ = run(state, Msg::Tapped { id });
    let _ = run(state, Msg::Aimed(true));
}

/// A new device of these kinds announced: whether it is kept out as it arrives.
fn refused(state: &mut State, id: u32, kinds: (bool, bool, bool)) -> bool {
    let r = run(state, new_input(id, kinds));
    decision(&r, id) == Some(false) && r.changes.is_empty()
}

fn trust(state: &mut State, pointer: bool, keyboard: bool) -> Seen<Msg, Out> {
    run(state, Msg::Trust { pointer, keyboard })
}

/// Invariant: A person who mistypes the code can type it again at once, in capitals too: the last six letters count, whatever came before them.
/// Regression: One wrong letter shifts every try after it, so a person is kept out by their own keyboard.
/// Owner: app
#[test]
fn a_code_typed_after_a_slip_lets_the_keyboard_in() {
    let mut state = state_on(&machine());
    keyboard(&mut state, 1);
    assert_eq!(types(&mut state, 1, "acdz"), None);
    assert_eq!(types(&mut state, 1, &CODE.to_ascii_uppercase()), Some(true));
}

/// Invariant: The boxes marked as typed are the longest start of the code the last letters make, so a wrong letter takes them back to what still counts.
/// Regression: The boxes count letters typed, so they fill while the keyboard is not let in.
/// Owner: app
#[test]
fn the_boxes_marked_are_what_still_counts_of_the_code() {
    let mut state = state_on(&machine());
    // The code starts "acac", so an ending may be a start again.
    let id = 1;
    let _ = run(&mut state, new_input(id, KEYBOARD));
    let bytes = Bytes::new([0, 1, 0, 1, 2, 3].into_iter().chain(0..64).collect());
    let _ = run(
        &mut state,
        Msg::Drawn {
            id,
            bytes: Ok(bytes),
        },
    );
    let mut marks = Vec::new();
    for ch in "acacaz".chars() {
        let _ = run(&mut state, Msg::Typed { id, ch });
        marks.push(state.inputs().shown().map(|d| d.marked()));
    }
    assert_eq!(marks, [1, 2, 3, 4, 3, 0].map(Some));
}

/// Invariant: A device's code and its targets' places come from the session's randomness, and once it has them no later answer changes them.
/// Regression: Every keyboard gets one code, or the code changes under the person typing it.
/// Owner: app
#[test]
fn the_code_and_the_places_come_from_the_first_draw() {
    let of = |state: &State| {
        let d = state.inputs().shown().unwrap();
        (d.code().map(str::to_string), d.spot())
    };
    let mut state = state_on(&machine());
    keyboard(&mut state, 1);
    let _ = run(&mut state, Msg::Used(1));
    let first = of(&state);
    let other = || Bytes::new((100..170).collect());
    let again = Msg::Drawn {
        id: 1,
        bytes: Ok(other()),
    };
    let _ = run(&mut state, again);
    assert!(of(&state) == first);

    let mut state = state_on(&machine());
    let _ = run(&mut state, new_input(1, KEYBOARD));
    let bytes = Ok(other());
    let _ = run(&mut state, Msg::Drawn { id: 1, bytes });
    let _ = run(&mut state, Msg::Used(1));
    let second = of(&state);
    let across = |spot: Option<(u16, u16)>| spot.map(|(x, _)| x);
    let down = |spot: Option<(u16, u16)>| spot.map(|(_, y)| y);
    assert!(second.0 != first.0);
    assert!(across(second.1) != across(first.1) && down(second.1) != down(first.1));
    assert_eq!(second.0.map(|c| c.len()), Some(CODE_LEN));
}

/// Invariant: Letters of keyboards unplugged before their last try count for the session (F202): once three kept-out keyboards' worth have been typed, the one typing is kept out and the door is closed.
/// Regression: A keyboard that unplugs itself before its eighteenth letter guesses for ever.
/// Owner: app
#[test]
fn letters_of_unplugged_keyboards_count_for_the_session() {
    let mut state = state_on(&machine());
    let mut left = WRONG_LETTERS_LIMIT;
    let mut id = 0;
    while left > 17 {
        id += 1;
        keyboard(&mut state, id);
        assert_eq!(types(&mut state, id, &"z".repeat(17)), None);
        let _ = run(&mut state, Msg::Gone(id));
        left -= 17;
    }
    keyboard(&mut state, 9);
    assert_eq!(types(&mut state, 9, &"z".repeat(left - 1)), None);
    assert!(!state.inputs().closed());
    assert_eq!(types(&mut state, 9, "z"), Some(false));
    assert!(refused(&mut state, 10, KEYBOARD));
}

/// Invariant: Nine presses beside a target close the door for the session, whichever devices made them and though each was unplugged before its third: every device waiting on a target is kept out, and new touchscreens and keyboards are as they arrive.
/// Regression: A touchscreen that unplugs itself after two misses tries for ever, or one already waiting keeps its targets after the door closed.
/// Owner: app
#[test]
fn nine_presses_beside_close_the_door_for_every_device() {
    let mut state = state_on(&machine());
    for id in 1..5 {
        on_show(&mut state, id, TOUCH);
        for _ in 0..2 {
            assert_eq!(decision(&hit(&mut state, id, Hit::Beside), id), None);
        }
        let _ = run(&mut state, Msg::Gone(id));
    }
    on_show(&mut state, 5, TOUCH);
    admit(&mut state, 6, TOUCH);
    assert!(!state.inputs().closed());
    let r = hit(&mut state, 5, Hit::Beside);
    assert_eq!(
        (decision(&r, 5), decision(&r, 6)),
        (Some(false), Some(false))
    );
    assert!(!state.input_up());
    assert!(refused(&mut state, 7, TOUCH) && refused(&mut state, 8, KEYBOARD));
}

/// Invariant: Three devices kept out close the door for the session, whatever their kinds, and one already waiting on a target is kept out with the third.
/// Regression: Keyboards and touchscreens are counted apart, so a device that is both in turn gets twice the tries.
/// Owner: app
#[test]
fn three_devices_kept_out_close_the_door() {
    let mut state = state_on(&machine());
    keyboard(&mut state, 1);
    assert_eq!(types(&mut state, 1, &"z".repeat(18)), Some(false));
    on_show(&mut state, 2, TOUCH);
    for _ in 0..3 {
        let _ = hit(&mut state, 2, Hit::Beside);
    }
    assert!(!state.inputs().closed());
    keyboard(&mut state, 3);
    admit(&mut state, 4, TOUCH);
    assert_eq!(types(&mut state, 3, &"z".repeat(17)), None);
    let r = run(&mut state, Msg::Typed { id: 3, ch: 'z' });
    assert_eq!(
        (decision(&r, 3), decision(&r, 4)),
        (Some(false), Some(false))
    );
    assert!(refused(&mut state, 5, KEYBOARD) && refused(&mut state, 6, TOUCH));
}

/// Invariant: A device that types is let in by its code alone, though it also points or takes touches and nothing else can: its sheet offers Ignore this device only, and no press on a target counts.
/// Regression: A keyboard with a touchpad is let in by targets or by Use this pointer, and types what it likes.
/// Owner: app
#[test]
fn a_device_that_types_is_let_in_by_its_code_alone() {
    for kinds in [(true, true, false), (true, false, true)] {
        let mut state = state_on(&machine());
        let _ = trust(&mut state, false, false);
        on_show(&mut state, 1, kinds);
        let (_, foot) = sheet_of(&state, 1024, 600);
        assert_eq!(foot, [faraday_strings::EN.new_input_ignore_button]);
        for step in 0..3 {
            assert_eq!(target(&mut state, 1, step), None);
            let press = Press::Target { id: 1, step, of: 3 };
            assert_eq!(decision(&run(&mut state, Msg::Press(press)), 1), None);
        }
        assert_eq!(types(&mut state, 1, CODE), Some(true));
    }
}

/// Invariant: A device let in is trusted at once, before the adapter says so: after a keyboard, Enter lets a lone pointer in; after a pointer, the next one waits for it and no longer lets itself in by targets.
/// Regression: A second pointer lets itself in while the person holds a trusted one.
/// Owner: app
#[test]
fn a_device_let_in_is_trusted_at_once() {
    let mut state = state_on(&machine());
    let _ = trust(&mut state, false, false);
    keyboard(&mut state, 1);
    assert_eq!(types(&mut state, 1, CODE), Some(true));
    on_show(&mut state, 2, POINTER);
    let _ = at(&mut state, Msg::OnTop(true), 0, 0);
    let r = at(&mut state, Msg::SheetKey { enter: true }, 20_000, 0);
    assert_eq!(decision(&r, 2), Some(true));

    on_show(&mut state, 3, POINTER);
    for step in 0..3 {
        assert_eq!(target(&mut state, 3, step), None);
    }
    let r = run(&mut state, Msg::Press(Press::Use(3)));
    assert_eq!(decision(&r, 3), Some(true));
}

/// Invariant: With the door closed a new mouse still waits for the trusted pointer to let it in; once nothing trusted can point it would be let in by targets, so it is kept out.
/// Regression: Unplugging the trusted mouse after the door closed gives a waiting device targets again.
/// Owner: app
#[test]
fn with_the_door_closed_a_mouse_waits_only_for_a_trusted_pointer() {
    let mut state = state_on(&machine());
    let _ = trust(&mut state, true, true);
    for id in 1..4 {
        keyboard(&mut state, id);
        assert_eq!(types(&mut state, id, &"z".repeat(18)), Some(false));
    }
    assert!(!refused(&mut state, 5, POINTER));
    let r = trust(&mut state, false, true);
    assert_eq!(decision(&r, 5), Some(false));
    assert!(refused(&mut state, 6, POINTER));
}

/// Invariant: A device the person ignores is kept out until it is unplugged and does not count toward closing the door.
/// Regression: A person who ignores three of their own devices can add no keyboard until Faraday starts again.
/// Owner: app
#[test]
fn devices_a_person_ignores_do_not_close_the_door() {
    let mut state = state_on(&machine());
    for id in 1..5 {
        keyboard(&mut state, id);
        let r = run(&mut state, Msg::Press(Press::Ignore(id)));
        assert_eq!(decision(&r, id), Some(false));
    }
    assert!(!refused(&mut state, 9, KEYBOARD));
    assert_eq!(types(&mut state, 1, CODE), None);
    assert!(state.inputs().ignored().iter().any(|(id, _)| *id == 1));
    let _ = run(&mut state, Msg::Gone(1));
    assert!(state.inputs().ignored().iter().all(|(id, _)| *id != 1));
}

/// Invariant: Devices are shown in the order they first acted, one at a time: a silent one never is, one that acts meanwhile waits, and its sheet follows when the first is decided, the sheet staying up until none is left.
/// Regression: A device that acts later takes the sheet from under the person typing the first one's code.
/// Owner: app
#[test]
fn devices_are_shown_in_the_order_they_acted() {
    let shown = |state: &State| state.inputs().shown().map(|d| d.id);
    let mut state = state_on(&machine());
    for id in 1..4 {
        keyboard(&mut state, id);
    }
    assert_eq!((shown(&state), state.input_up()), (None, false));
    let _ = run(&mut state, Msg::Used(3));
    let _ = run(&mut state, Msg::Used(1));
    let _ = run(&mut state, Msg::Used(3));
    assert_eq!(shown(&state), Some(3));
    let r = run(&mut state, Msg::Gone(3));
    assert_eq!(shown(&state), Some(1));
    assert!(r.outs.is_empty() && state.input_up());
    let r = run(&mut state, Msg::Press(Press::Ignore(1)));
    assert!(matches!(
        r.outs.as_slice(),
        [Out::Away(FrameSheet::NewInput)]
    ));
    assert!(!state.input_up());
}

/// Invariant: A held device's presses count only on its own sheet, and a target drawn for one device is none for the next: until the next one's own is drawn, its presses beside count for nothing.
/// Regression: A touchscreen is kept out for presses made while another's sheet showed, or before its own target was drawn.
/// Owner: app
#[test]
fn a_press_counts_only_on_the_devices_own_sheet() {
    let mut state = state_on(&machine());
    on_show(&mut state, 1, TOUCH);
    admit(&mut state, 2, TOUCH);
    // Its first press falls on the other's sheet: it waits its turn from there.
    for _ in 0..4 {
        let _ = hit(&mut state, 2, Hit::Beside);
    }
    for step in 0..3 {
        assert_eq!(target(&mut state, 2, step), None);
    }
    let _ = run(&mut state, Msg::Gone(1));
    assert_eq!(state.inputs().shown().map(|d| d.id), Some(2));
    for _ in 0..4 {
        let _ = hit(&mut state, 2, Hit::Beside);
    }
    assert!(state.inputs().is_held(2));
    assert_eq!(state.inputs().carry().beside, 0);
}

/// Invariant: A trusted press on a target lets in the device whose sheet shows it, and nothing else: not a keyboard, which has its code, nor a device waiting behind it.
/// Regression: A press on a target drawn before the sheet changed lets in a device the person was not asked about.
/// Owner: app
#[test]
fn a_trusted_press_on_a_target_lets_in_only_the_device_on_show() {
    let press = |id| Msg::Press(Press::Target { id, step: 0, of: 3 });
    let mut state = state_on(&machine());
    on_show(&mut state, 1, KEYBOARD);
    on_show(&mut state, 2, TOUCH);
    for id in [1, 2] {
        assert_eq!(decision(&run(&mut state, press(id)), id), None);
    }
    // The first touchscreen's turn: a press for one waiting behind it lets neither in.
    let _ = run(&mut state, Msg::Gone(1));
    on_show(&mut state, 3, TOUCH);
    let r = run(&mut state, press(3));
    assert_eq!((decision(&r, 2), decision(&r, 3)), (None, None));
    assert_eq!(decision(&run(&mut state, press(2)), 2), Some(true));
}

/// Invariant: The adapter's arrow aims at a pointer let in by targets while its sheet is up, never at a touchscreen, and goes when the pointer is decided or a trusted pointer comes.
/// Regression: A lone mouse has no arrow to aim at its target with, or the arrow stays after it is decided.
/// Owner: app
#[test]
fn the_arrow_aims_only_while_a_lone_pointer_is_on_show() {
    let aims = |r: &Seen<Msg, Out>| {
        r.orders.iter().find_map(|o| match o {
            Order::AimInput(id) => Some(id.map(|i| i.0)),
            _ => None,
        })
    };
    let mut state = state_on(&machine());
    let _ = trust(&mut state, false, true);
    admit(&mut state, 1, TOUCH);
    assert_eq!(aims(&run(&mut state, Msg::Used(1))), None);
    admit(&mut state, 2, POINTER);
    let _ = run(&mut state, Msg::Used(2));
    assert_eq!(aims(&run(&mut state, Msg::Gone(1))), Some(Some(2)));
    assert_eq!(aims(&trust(&mut state, true, true)), Some(None));
    assert_eq!(aims(&trust(&mut state, false, true)), Some(Some(2)));
    let r = run(&mut state, Msg::Press(Press::Ignore(2)));
    assert_eq!(aims(&r), Some(None));
}

/// Runs `msg` at `now`, the key before it at `prev`.
fn at(state: &mut State, msg: Msg, now: u64, prev: u64) -> Seen<Msg, Out> {
    let view = TestView::device().with_now(now);
    let mut cx = view.ctx();
    cx.view.clock.prev_key_ms = prev;
    seen(route::<Devices>(state, msg, &cx))
}

/// Invariant: Enter on a trusted keyboard lets a lone pointer in, as its sheet says, only when the sheet has been on top and the keyboard quiet for the whole wait; every key starts the wait again, a sheet over it ends it, and a key other than Enter lets nothing in.
/// Regression: An Enter meant for the page as the sheet came up, or for the sheet over it, lets an unknown pointer in.
/// Owner: app
#[test]
fn a_quiet_enter_lets_a_lone_pointer_in() {
    const Q: u64 = ENTER_QUIET_MS;
    let enter = || Msg::SheetKey { enter: true };
    let lone = |kinds| {
        let mut state = state_on(&machine());
        let _ = trust(&mut state, false, true);
        admit(&mut state, 1, kinds);
        let _ = at(&mut state, Msg::Tapped { id: 1 }, 1_000, 0);
        let _ = at(&mut state, Msg::OnTop(true), 5_000, 0);
        state
    };
    let lets_in = |state: &mut State, msg, now, prev| decision(&at(state, msg, now, prev), 1);

    let mut state = lone(POINTER);
    // Too soon after the sheet came on top, and again after that Enter.
    assert_eq!(lets_in(&mut state, enter(), 5_000 + Q - 1, 0), None);
    assert_eq!(lets_in(&mut state, enter(), 5_000 + Q + 1, 0), None);
    // Soon after a key something else took.
    assert_eq!(lets_in(&mut state, enter(), 20_000, 20_000 - Q + 1), None);
    let letter = Msg::SheetKey { enter: false };
    assert_eq!(lets_in(&mut state, letter, 30_000, 0), None);
    // Another sheet over it: nothing, and the wait starts again after it.
    let _ = at(&mut state, Msg::OnTop(false), 40_000, 0);
    assert_eq!(lets_in(&mut state, enter(), 50_000, 0), None);
    let _ = at(&mut state, Msg::OnTop(true), 60_000, 0);
    assert_eq!(lets_in(&mut state, enter(), 60_000 + Q - 1, 0), None);
    let said = faraday_strings::EN.new_input_enter_also;
    assert!(sheet_of(&state, 1024, 600).0.iter().any(|s| s == said));
    assert_eq!(lets_in(&mut state, enter(), 70_000, 70_000 - Q), Some(true));

    // With no trusted keyboard the sheet does not say it, and nothing takes it.
    let mut state = lone(POINTER);
    let _ = at(
        &mut state,
        Msg::Trust {
            pointer: false,
            keyboard: false,
        },
        5_000,
        0,
    );
    assert!(sheet_of(&state, 1024, 600).0.iter().all(|s| s != said));
    assert_eq!(lets_in(&mut state, enter(), 20_000, 0), None);

    // A touchscreen's sheet neither says it nor takes it.
    let mut state = lone(TOUCH);
    assert!(sheet_of(&state, 1024, 600).0.iter().all(|s| s != said));
    assert_eq!(lets_in(&mut state, enter(), 20_000, 0), None);
}

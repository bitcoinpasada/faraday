//! A place's name, typed on its card: only while a vault is open, by a press on the name, kept by
//! Enter and dropped by Escape.

use faraday_app_test::{Hit, TestView, seen};
use faraday_kernel::{Ctx, StepFlow};
use faraday_organisms::content::{Block, Organism};
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::{FlowPress, ShowFlow};

use crate::tests::{Run, begun_run, on, tell};
use crate::tests_plan::{held_of, saved_answers, shelf, wallets};
use crate::{Own, Press, Step};

type Drawn = Vec<Hit<FlowPress<Step, Press>>>;

/// What the board draws now, as hits.
fn drawn(cx: &Ctx<'_>, state: &Run) -> Drawn {
    faraday_app_test::with_show(|show| {
        let blocks = state.inner().card(&cx.view, show).0;
        faraday_app_test::hits_of((2400, 6000), |ui| {
            for b in &blocks {
                if let Block::Part(Organism::Board(m)) = b {
                    faraday_organisms::board::draw(m, ui, (16.0, 16.0, 2200.0));
                }
            }
        })
    })
}

/// Presses the drawn hit of `press`, as a person does.
fn press(cx: &Ctx<'_>, state: &mut Run, press: Press) {
    let hits = drawn(cx, state);
    assert!(
        hits.iter()
            .any(|h| h.press == FlowPress::Own(press.clone())),
        "the board draws the control"
    );
    drop(tell(state, cx, Own::from(press)));
}

/// A key typed while the name's box is the keyboard's place: the field the board drew routes it,
/// as the runtime does, and the press it names is what the flow is sent.
fn key(cx: &Ctx<'_>, state: &mut Run, k: Key) {
    let typed = Typed {
        key: k,
        by: KeyBy::Hardware,
    };
    let routed = faraday_app_test::with_show(|show| {
        let blocks = state.inner().card(&cx.view, show).0;
        let mut keys = None;
        faraday_app_test::hits_of((2400, 6000), |ui| {
            for b in &blocks {
                if let Block::Part(Organism::Board(m)) = b {
                    faraday_organisms::board::draw(m, ui, (16.0, 16.0, 2200.0));
                }
            }
            keys = ui.focus_keys().cloned();
        });
        keys.and_then(|f| f.press(typed))
    });
    let Some(FlowPress::Own(p)) = routed else {
        panic!("the open name's field takes the key");
    };
    drop(tell(state, cx, Own::from(p)));
}

fn rename_drawn(cx: &Ctx<'_>, state: &Run) -> bool {
    drawn(cx, state)
        .iter()
        .any(|h| h.press == FlowPress::Own(Press::Rename(0)))
}

/// Invariant: A place's name is typed by a press on its name while a vault is open, kept by Enter into the card's name and the plan's names, and dropped by Escape; with no vault open the name is not a control.
/// Regression: The names were kept but never typable, so a place stayed "Place 1" whatever the person wanted, or the name was typable with no vault to keep it.
/// Owner: app
#[test]
fn a_place_is_named_by_a_press_on_its_name_while_a_vault_is_open() {
    let (policy, _) = wallets();
    let saved = saved_answers(&policy, false);
    let held = held_of(&policy);

    let shut = TestView::device().with_selftest_passed();
    let cx = on(&shut, &held);
    let state = begun_run(&cx);
    assert!(
        !rename_drawn(&cx, &state),
        "no vault open: the name is no control"
    );

    let open = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf(&policy, &saved)));
    let cx = on(&open, &held);
    let mut state = begun_run(&cx);
    assert!(
        rename_drawn(&cx, &state),
        "a vault open: the name is a control"
    );
    press(&cx, &mut state, Press::Rename(0));
    for c in "Safe".chars() {
        key(&cx, &mut state, Key::Char(c));
    }
    key(&cx, &mut state, Key::Escape);
    assert!(
        state.inner().names().first().is_none_or(String::is_empty),
        "Escape drops what was typed"
    );
    press(&cx, &mut state, Press::Rename(0));
    for c in "Safe".chars() {
        key(&cx, &mut state, Key::Char(c));
    }
    key(&cx, &mut state, Key::Enter);
    assert_eq!(
        state.inner().names().first().map(String::as_str),
        Some("Safe")
    );
    assert_eq!(
        state.inner().view().map(|v| v.places[0].name.as_str()),
        Some("Safe")
    );
    assert!(rename_drawn(&cx, &state), "the name can be typed again");
}

//! The vault area's one gate for a stick in (`stick`): a press that loads a key, opens a form of
//! secrets or makes a key asks for the Pull sheet, does nothing, and carries on once the stick is
//! out. Each starts as the page's own press does, `Msg::from(Press)`.

use faraday_app_test::{Seen, TestView, seen, test_compute};
use faraday_bip::bip39::Language;
use faraday_kernel::{Ctx, Feature, Top};
use faraday_keys::vault::VaultId;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::{kept_open_for_tests, start};
use crate::{Msg, Out, Press, State, Vaults};

const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                     abandon abandon about";

/// Gives `msg` and every message it leads to; all that came of them.
fn drive(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Vec<Seen<Msg, Out>> {
    let mut all = Vec::new();
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let mut fx = seen(Vaults::update(state, m, cx));
        queue.extend(fx.thens.drain(..));
        all.push(fx);
    }
    all
}

/// One open vault that holds a seed, its contents shown.
fn with_a_seed(cx: &Ctx<'_>, state: &mut State) -> VaultId {
    let id = kept_open_for_tests(state, "a.kdbx", 7, 1);
    let words = faraday_keys::words::parse(test_compute(), Language::English, WORDS)
        .unwrap_or_else(|_| unreachable!());
    let payload = faraday_vault::records::words_payload(&words);
    let _ = state
        .open
        .store
        .insert(id, Record::new(kind::KEY).with(field::KEY, &payload));
    let _ = drive(
        state,
        Msg::Contents(faraday_vault_contents::Msg::Open(id, Text::of("a.kdbx"))),
        cx,
    );
    id
}

/// `press` made with a stick in asks for the Pull sheet and does nothing else; what came of it
/// once the stick is out.
fn waited(state: &mut State, press: Press, clean: &Ctx<'_>) -> Vec<Seen<Msg, Out>> {
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let held = drive(state, Msg::from(press), &stick.ctx());
    let [fx] = held.as_slice() else {
        panic!("the press leads to nothing")
    };
    assert!(matches!(fx.outs.as_slice(), [Top::PullAsked]));
    assert!(fx.jobs.is_empty() && fx.changes.is_empty() && fx.asks.is_empty());
    drive(state, Msg::StickOut, clean)
}

/// Invariant: the Load sheet's Load, pressed with a stick in, asks for the stick out and loads nothing; with the stick out the load goes on by itself.
/// Regression: Load with a stick in was refused in a line, or loaded a key with the stick in, and was pressed again once it was out.
/// Owner: app
#[test]
fn load_pressed_with_a_stick_in_waits_and_carries_on() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = with_a_seed(&cx, &mut state);
    let _ = drive(
        &mut state,
        Msg::Contents(faraday_vault_contents::Msg::Offer(id)),
        &cx,
    );
    let after = waited(
        &mut state,
        Press::Contents(faraday_vault_contents::Press::LoadTicked),
        &cx,
    );
    assert_eq!(
        after.iter().map(|fx| fx.jobs.len()).sum::<usize>(),
        1,
        "the keys are worked out"
    );
}

/// Invariant: Create a vault's Generate with dice, pressed with a stick in, asks for the stick out and opens nothing.
/// Regression: the gate read a press of Create as the list's own, which no press of Create ever is, so nothing of Create waited.
/// Owner: app
#[test]
fn generate_with_dice_pressed_with_a_stick_in_waits() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let _ = drive(
        &mut state,
        Msg::from(Press::List(faraday_vault_list::Press::Create)),
        &cx,
    );
    let _ = waited(
        &mut state,
        Press::List(faraday_vault_list::Press::Flow(
            faraday_present::FlowPress::Own(faraday_vault_list::CreatePress::Dice(0)),
        )),
        &cx,
    );
}

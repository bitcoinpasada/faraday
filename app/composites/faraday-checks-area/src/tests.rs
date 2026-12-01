//! What the Check page draws and what a press on a tile or in the backup menu does.

use faraday_app_test::{TestView, hits_of, seen, with_show};
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Carried, Ctx, Feature, Tool};

use crate::{Backup, Body, Checks, Msg, Out, Over, Page, Press, Refusal, State, body, over};

fn started(cx: &Ctx<'_>) -> State {
    Checks::start(&mut Carried::empty(), cx).0
}

/// Every press the Check page draws.
fn drawn(state: &State, cx: &Ctx<'_>) -> Vec<Press> {
    with_show(|show| {
        let model = body(state, Page::Check, &cx.view, show);
        hits_of((1000, 30000), |ui| {
            <Body<'_> as faraday_present::Drawn<Press>>::draw(&model, ui);
        })
        .into_iter()
        .map(|hit| hit.press)
        .collect()
    })
}

/// Every press the backup menu draws; empty while it is shut.
fn menu_drawn(state: &State, cx: &Ctx<'_>) -> Vec<Press> {
    with_show(|show| {
        let sheets = over(state, &cx.view, show);
        let mut all = Vec::new();
        for (_, sheet) in &sheets {
            all.extend(
                hits_of((1000, 30000), |ui| {
                    <Over<'_> as faraday_present::Drawn<Press>>::draw(sheet, ui);
                })
                .into_iter()
                .map(|hit| hit.press),
            );
        }
        all
    })
}

fn send(state: &mut State, cx: &Ctx<'_>, press: Press) -> Vec<Out> {
    seen(Checks::update(state, Msg::from(press), cx)).outs
}

/// Invariant: The Check page draws a tile for each row whose tool is built and for no other, and each opens the tool it names.
/// Regression: A row of a tool that is not built drew a tile that opened nothing, or a built row was left out.
/// Owner: app
#[test]
fn only_the_rows_of_built_tools_are_drawn_and_each_opens_its_tool() {
    let view = TestView::device().with_inbox_file("hello.txt", FileKind::Message);
    let cx = view.ctx();
    let mut state = started(&cx);
    let presses = drawn(&state, &cx);
    for tool in [
        Tool::Decode,
        Tool::NewKey,
        Tool::CheckMessage,
        Tool::Bip85,
        Tool::ConvertXpub,
    ] {
        assert!(presses.contains(&Press::Check(tool)));
        assert!(matches!(
            send(&mut state, &cx, Press::Check(tool)).as_slice(),
            [Out::Go(t)] if *t == tool
        ));
    }
    assert!(presses.contains(&Press::Backup));
    for tool in [
        Tool::SeedCheck,
        Tool::MultisigCheck,
        Tool::CheckAddress,
        Tool::SignerCheck,
        Tool::NonceCheck,
    ] {
        assert!(!presses.contains(&Press::Check(tool)));
    }
}

/// Invariant: Check a signed message with no message file and no sample is refused with the line that says to copy one, and opens once a message file is held.
/// Regression: The tile opened Check a signed message with nothing to check.
/// Owner: app
#[test]
fn check_a_signed_message_needs_a_message_to_check() {
    let view = TestView::device();
    let cx = view.ctx();
    let state = started(&cx);
    let msg = Msg::from(Press::Check(Tool::CheckMessage));
    assert!(matches!(
        Checks::refuses(&state, &msg, &cx.view),
        Some(Refusal::CopySigned)
    ));
    let view = TestView::device().with_inbox_file("hello.txt", FileKind::Message);
    let cx = view.ctx();
    assert!(Checks::refuses(&state, &msg, &cx.view).is_none());
}

/// Invariant: Check a backup opens a menu of SeedQR and codex32 first and SLIP-39, Seed XOR and Krux under Other forms, and nothing else; a form closes the menu and opens its tool.
/// Regression: The menu offered Words, an xprv or a hex seed, or a form's press left the menu open.
/// Owner: app
#[test]
fn the_backup_menu_offers_only_the_forms_main_lists() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    assert!(menu_drawn(&state, &cx).is_empty());
    assert!(send(&mut state, &cx, Press::Backup).is_empty());
    let shown = menu_drawn(&state, &cx);
    for form in Backup::UP_FRONT {
        assert!(shown.contains(&Press::Form(form)));
    }
    for form in Backup::OTHER {
        assert!(!shown.contains(&Press::Form(form)));
    }
    assert!(shown.contains(&Press::Other));
    assert!(send(&mut state, &cx, Press::Other).is_empty());
    let shown = menu_drawn(&state, &cx);
    for form in Backup::OTHER {
        assert!(shown.contains(&Press::Form(form)));
    }
    let outs = send(&mut state, &cx, Press::Form(Backup::Xor));
    assert!(matches!(outs.as_slice(), [Out::Go(Tool::SeedXor)]));
    assert!(menu_drawn(&state, &cx).is_empty());
}

/// Invariant: Cancel puts the menu away, Other forms opens and closes its rows, and a press of the menu that comes after it was put away does nothing.
/// Regression: A form pressed from a menu already shut opened its tool.
/// Owner: app
#[test]
fn a_late_press_of_a_shut_menu_does_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let _ = send(&mut state, &cx, Press::Backup);
    let _ = send(&mut state, &cx, Press::Other);
    let _ = send(&mut state, &cx, Press::Other);
    assert!(!menu_drawn(&state, &cx).contains(&Press::Form(Backup::Slip39)));
    let _ = send(&mut state, &cx, Press::Cancel);
    assert!(menu_drawn(&state, &cx).is_empty());
    assert!(send(&mut state, &cx, Press::Form(Backup::SeedQr)).is_empty());
    assert!(send(&mut state, &cx, Press::Other).is_empty());
    assert!(menu_drawn(&state, &cx).is_empty());
}

/// Invariant: Leaving the page puts the menu away, and a lock holds nothing of the page.
/// Regression: The menu was still up when the page was opened again.
/// Owner: app
#[test]
fn leaving_the_page_puts_the_menu_away() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = started(&cx);
    let _ = send(&mut state, &cx, Press::Backup);
    let _ = Checks::notice(&mut state, &faraday_kernel::Notice::Left, &cx);
    assert!(menu_drawn(&state, &cx).is_empty());
    assert!(!state.holds().typed);
}

//! Back up's board on the small panel, from a wallet made by presses to the list behind Add.
//!
//! Each test makes a wallet by its presses, so each takes over a second.

use faraday_backup::board::{BoardPress, Ready, Thing, Zone};
use faraday_fixture_adapters::Scripted;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;

use super::{Run, back_up, back_ups_plan_at, has};
use crate::{AppPress, Press};

/// A press of the board, as the flow's container carries it.
fn board(p: BoardPress) -> Press {
    back_up(FlowPress::Own(faraday_backup::Press::Board(Box::new(p))))
}

/// Whether a box of the board is drawn: a press on one places what is held.
fn zones_drawn(run: &Run) -> bool {
    run.runtime.hits().iter().any(|h| {
        matches!(
            &h.press,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Backup(FlowPress::Own(faraday_backup::Press::Board(b)))
            ))) if matches!(**b, BoardPress::Zone(_))
        )
    })
}

/// The small panel, a new wallet's plan opened for changes: Add is drawn, the boxes stand.
fn customised() -> Run {
    let mut run = back_ups_plan_at((480, 640, 286));
    run.touch(&board(BoardPress::Customize));
    run.rest();
    assert!(
        has(&run, &board(BoardPress::OpenList)),
        "Add is drawn at the top of the customised board"
    );
    assert!(zones_drawn(&run), "the board's boxes are drawn");
    run
}

/// Invariant: On the small panel the customised board draws its list only behind Add: a press on Add shows the list in place of the boxes with a way out, and the way out, Escape and Back each bring the boxes back.
/// Regression: Add opened a list no key or press could close, or Back left Back up's plan while the list was open.
/// Owner: app
#[test]
fn add_opens_the_list_and_every_way_out_closes_it() {
    let mut run = customised();
    let page = run.page();
    for way in ["the way out", "Escape", "Back"] {
        run.touch(&board(BoardPress::OpenList));
        run.rest();
        assert!(!zones_drawn(&run), "the list stands in place of the boxes");
        // The way out is at the list's foot: reached by scrolling, as a person does.
        run.scroll_to(&board(BoardPress::CloseList));
        assert!(
            has(&run, &board(BoardPress::CloseList)),
            "Add shows the list with its way out"
        );
        match way {
            "Escape" => run.input(Input::Key(Key::Escape)),
            "Back" => run.input(Input::Back),
            _ => run.touch(&board(BoardPress::CloseList)),
        }
        run.rest();
        run.scroll_to(&board(BoardPress::OpenList));
        assert!(
            has(&run, &board(BoardPress::OpenList)),
            "{way} brings the board back"
        );
        assert!(zones_drawn(&run), "{way} shows the boxes again");
        assert_eq!(run.page(), page, "{way} does not leave Back up");
    }
}

/// The board press a hit carries, where it is one.
fn board_press_of(p: &Press) -> Option<&BoardPress> {
    match p {
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Backup(FlowPress::Own(faraday_backup::Press::Board(b))),
        ))) => Some(&**b),
        _ => None,
    }
}

/// Invariant: On the customised board Tab walks the keyboard's place on to a chip's dots, and Enter there opens that chip's menu.
/// Regression: The dots were drawn but no key reached them, so the board's menus could be opened by pointer only.
/// Owner: app
#[test]
fn tab_reaches_a_chips_dots_and_enter_opens_its_menu() {
    let mut run = customised();
    let on_dots = |run: &Run| {
        run.runtime
            .focused()
            .and_then(board_press_of)
            .is_some_and(|b| matches!(b, BoardPress::Menu(_)))
    };
    let mut tabs = 0;
    while !on_dots(&run) {
        assert!(tabs < 80, "Tab never reaches a chip's dots");
        run.input(Input::Key(Key::Tab));
        run.rest();
        tabs += 1;
    }
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(
        run.runtime.hits().iter().any(|h| matches!(
            board_press_of(&h.press),
            Some(BoardPress::MenuClose | BoardPress::MenuVerb(_))
        )),
        "Enter on the dots opens the chip's menu"
    );
}

/// Invariant: On the small panel Make a backup plan, pressed at the foot of the quick paper backup's card, opens the board at its top: the ready plans are drawn without scrolling, as a new plan opens it.
/// Regression: The board opened at the quick card's scroll, past its ready plans, showing only its foot.
/// Owner: app
#[test]
fn make_a_backup_plan_opens_the_board_at_its_top() {
    let run = back_ups_plan_at((480, 640, 286));
    assert!(
        has(&run, &board(BoardPress::Plan(Ready::PaperOnly))),
        "Paper only is drawn without scrolling"
    );
}

/// Invariant: On the smallest panel, a press at the side of a vault's × on the backup board takes that vault off its stick.
/// Regression: The × was as narrow as its mark, so a press beside the mark took the vault instead (main 438acd7fb).
/// Owner: app
#[test]
fn a_press_at_the_side_of_a_vaults_x_takes_it_off_its_stick() {
    let mut run = back_ups_plan_at((240, 320, 143));
    for p in [
        BoardPress::Plan(Ready::PaperAndVault),
        BoardPress::Customize,
    ] {
        run.touch(&board(p));
        run.rest();
    }
    let off = board(BoardPress::Off(Zone::Files(0, 0), Thing::Vault(0)));
    run.scroll_to(&off);
    let at = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.press == off)
        .expect("the vault's × is drawn")
        .rect;
    // 13 pixels are 20 dp at this panel's scale: past the mark, within a full press.
    let beside = faraday_port::values::Point {
        x: at.x + at.w / 2 - 13,
        y: at.y + at.h / 2,
    };
    run.fixtures.input(&[Scripted::Touch(beside)]);
    run.settle();
    run.rest();
    run.scroll_to(&off);
    assert!(!has(&run, &off), "the vault is off its stick");
}

//! Back up's board on the small panel: an entry of its list, which stands behind Add there.
//!
//! The test makes a wallet by its presses, so it takes over a second.

use faraday_backup::board::{BoardPress, Chip, Thing};
use faraday_present::FlowPress;

use super::{Run, back_up, back_ups_plan_at};
use crate::{AppPress, Press};

fn board(p: BoardPress) -> Press {
    back_up(FlowPress::Own(faraday_backup::Press::Board(Box::new(p))))
}

fn board_press_of(p: &Press) -> Option<&BoardPress> {
    match p {
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Backup(FlowPress::Own(faraday_backup::Press::Board(b))),
        ))) => Some(&**b),
        _ => None,
    }
}

fn customised(size: (u16, u16, u16)) -> Run {
    let mut run = back_ups_plan_at(size);
    run.touch(&board(BoardPress::Customize));
    run.rest();
    run
}

/// Invariant: On the small panel an entry of the board's list, shown by Add, opens its menu when pressed, which places it with no second press on a box.
/// Regression: The list's move beside the places took its entry's press away in the narrow column, or picked the entry up with no box in sight to put it in.
/// Owner: app
#[test]
fn the_list_entry_is_pressable_behind_add_on_the_small_panel() {
    let mut run = customised((480, 640, 286));
    run.touch(&board(BoardPress::OpenList));
    run.rest();
    run.touch(&board(BoardPress::Chip(Chip::List(Thing::Seed(0)))));
    run.rest();
    assert!(
        run.runtime.hits().iter().any(|h| matches!(
            board_press_of(&h.press),
            Some(BoardPress::MenuClose | BoardPress::MenuVerb(_))
        )),
        "the entry's menu is open"
    );
}

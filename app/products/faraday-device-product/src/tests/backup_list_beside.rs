//! Back up's board, its list of what can be placed: at the right of the places on a wide window,
//! behind Add where the window is narrow. Driven by drawn presses.

use faraday_backup::board::{BoardPress, Chip, Thing, Zone};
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

/// The rectangle of the control sending `p`.
fn rect_of(run: &Run, p: &BoardPress) -> Option<(i32, i32, i32, i32)> {
    run.runtime
        .hits()
        .iter()
        .find(|h| board_press_of(&h.press) == Some(p))
        .map(|h| (h.rect.x, h.rect.y, h.rect.w, h.rect.h))
}

fn customised(size: (u16, u16, u16)) -> Run {
    let mut run = back_ups_plan_at(size);
    run.touch(&board(BoardPress::Customize));
    run.rest();
    run
}

/// Invariant: On a wide window the board's list stands at the right of its places, its first entry drawn right of the first place's paper and no lower than it; pressing the entry picks the thing up (Cancel is drawn, which puts it down).
/// Regression: The list was drawn under the places and the checks, so on a wide window a scroll away from the places a thing was to go to.
/// Owner: app
#[test]
fn the_list_stands_beside_the_places_on_a_wide_window_and_its_entry_is_pressable() {
    let mut run = customised((1366, 768, 96));
    let seed = BoardPress::Chip(Chip::List(Thing::Seed(0)));
    let paper = rect_of(&run, &BoardPress::Zone(Zone::Paper(0))).expect("the first place's paper");
    let entry = rect_of(&run, &seed).expect("the list's first entry is drawn");
    assert!(
        entry.0 >= paper.0 + paper.2,
        "the entry stands right of the place's paper: {entry:?} {paper:?}"
    );
    assert!(
        entry.1 < paper.1 + paper.3,
        "the list starts level with the places"
    );
    run.touch(&board(seed));
    run.rest();
    assert!(
        rect_of(&run, &BoardPress::LetGo).is_some(),
        "the entry is held and can be put down"
    );
}

/// Invariant: On the small panel the list's entry is drawn only after Add and pressing it opens the menu that places it there.
/// Regression: The list's move beside the places drew it in the narrow column as well, or took its entry's press away there.
/// Owner: app
#[test]
fn the_list_entry_is_pressable_behind_add_on_the_small_panel() {
    let mut run = customised((480, 640, 286));
    let seed = BoardPress::Chip(Chip::List(Thing::Seed(0)));
    assert!(rect_of(&run, &seed).is_none(), "the list waits behind Add");
    run.touch(&board(BoardPress::OpenList));
    run.rest();
    run.touch(&board(seed));
    run.rest();
    assert!(
        run.runtime.hits().iter().any(|h| matches!(
            board_press_of(&h.press),
            Some(BoardPress::MenuClose | BoardPress::MenuVerb(_))
        )),
        "the entry's menu is open"
    );
}

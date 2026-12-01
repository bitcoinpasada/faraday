//! The read-only board's buttons: the ready plans first, then the software and Customize backup.

use faraday_strings::EN;

use super::{BoardPress, BoardView};

/// One button of the read-only board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadOnlyButton {
    /// What it reads.
    pub label: &'static str,
    /// The board is now this plan: drawn selected.
    pub selected: bool,
    /// What it does.
    pub press: BoardPress,
}

/// The buttons in the list's place while the board is read-only: a button for each ready plan,
/// the one the board is now drawn as selected, then **Add watch-only software** (or **Take off
/// watch-only software**) and **Customize backup**.
pub fn read_only_buttons(v: &BoardView) -> Vec<ReadOnlyButton> {
    let software = if v.software.is_some() {
        EN.board_take_off_watch
    } else {
        EN.board_add_watch_only
    };
    let mut out: Vec<ReadOnlyButton> = v
        .ready
        .iter()
        .map(|&(r, on)| ReadOnlyButton {
            label: r.label(),
            selected: on,
            press: BoardPress::Plan(r),
        })
        .collect();
    out.push(ReadOnlyButton {
        label: software,
        selected: false,
        press: BoardPress::Software,
    });
    out.push(ReadOnlyButton {
        label: EN.board_customize,
        selected: false,
        press: BoardPress::Customize,
    });
    out
}

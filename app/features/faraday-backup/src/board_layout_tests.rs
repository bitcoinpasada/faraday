//! The backup board's boxes and columns, by where a person would press them and what a window
//! of each width shows.

use faraday_app_test::{Hit, TestView, hit_at, hits_of, seen};
use faraday_kernel::{Ctx, StepFlow};
use faraday_present::FlowPress;

use crate::board::{BoardPress, Chip, Ready, Thing, Zone};
use crate::tests::{begun, held, on};
use crate::{BackUp, Own, Press, Step};

type Hits = Vec<Hit<FlowPress<Step, Press>>>;

fn wanted(p: BoardPress) -> FlowPress<Step, Press> {
    FlowPress::Own(Press::Board(Box::new(p)))
}

fn send(flow: &mut BackUp, cx: &Ctx<'_>, p: BoardPress) {
    assert!(flow.refuses(&Own::Board(p), &cx.view).is_none());
    let _ = seen(flow.own(Own::Board(p), cx));
}

/// What the board's organism draws on a window `size` pixels at 160 dpi, the board `board_w`
/// wide: its controls in the order drawn.
fn drawn(cx: &Ctx<'_>, flow: &BackUp, size: (u16, u16), board_w: f32) -> Hits {
    use faraday_organisms::content::{Block, Organism};
    use faraday_present::ShowFlow;
    faraday_app_test::with_show(|show| {
        let blocks = flow.card(&cx.view, show).0;
        hits_of(size, |ui| {
            for b in &blocks {
                if let Block::Part(Organism::Board(m)) = b {
                    faraday_organisms::board::draw(m, ui, (16.0, 16.0, board_w));
                }
            }
        })
    })
}

const NARROW: (u16, u16) = (480, 4000);
const WIDE: (u16, u16) = (2400, 3000);

/// The rectangles of every hit sending `p`.
fn rects(hits: &Hits, p: BoardPress) -> Vec<(i32, i32, i32, i32)> {
    hits.iter()
        .filter(|h| h.press == wanted(p))
        .map(|h| (h.rect.x, h.rect.y, h.rect.w, h.rect.h))
        .collect()
}

/// Invariant: On the drawn board, a press on a stick box outside the boxes in it keeps what is held on the stick as a file, and a press on the vault box seals it in the vault; the vault's box is not under the stick's.
/// Regression: The stick's box press was drawn after the vault's, so a press on a vault's empty space was taken by the stick and filed what a person meant to seal.
/// Owner: app
#[test]
fn a_press_on_the_stick_box_files_and_on_the_vault_box_seals() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    send(&mut flow, &cx, BoardPress::Plan(Ready::PaperAndVault));
    send(&mut flow, &cx, BoardPress::Customize);
    for (size, w) in [(NARROW, 448.0), (WIDE, 2200.0)] {
        let hits = drawn(&cx, &flow, size, w);
        let files = Zone::Files(0, 0);
        let vault = Zone::Vault(0, 0, 0);
        let stick = rects(&hits, BoardPress::Zone(files))
            .into_iter()
            .max_by_key(|r| r.2 * r.3)
            .expect("the stick box is drawn");
        let inside = rects(&hits, BoardPress::Zone(vault))
            .into_iter()
            .next()
            .expect("the vault box is drawn");
        // The stick's own corner, in its head, files; the vault's foot, in its padding, seals.
        let at = hit_at(&hits, stick.0 + 1, stick.1 + 1).map(|h| h.press.clone());
        assert!(
            at == Some(wanted(BoardPress::Zone(files))),
            "files at {size:?}"
        );
        let at = hit_at(&hits, inside.0 + inside.2 / 2, inside.1 + inside.3 - 2)
            .map(|h| h.press.clone());
        assert!(
            at == Some(wanted(BoardPress::Zone(vault))),
            "vault at {size:?}"
        );
    }
}

/// Invariant: On a wide window the places stand side by side in as many columns as the width holds; in the narrow column, one under another.
/// Regression: The board drew one column at every width, so a large window kept its places stacked and left the width empty.
/// Owner: app
#[test]
fn places_stand_in_columns_on_a_wide_window_and_stack_on_a_narrow_one() {
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    send(&mut flow, &cx, BoardPress::Customize);
    let top = |hits: &Hits, p: usize| {
        rects(hits, BoardPress::Zone(Zone::Paper(p)))
            .into_iter()
            .next()
            .map(|r| (r.0, r.1))
            .expect("a place's Paper is drawn")
    };
    let wide = drawn(&cx, &flow, WIDE, 2200.0);
    let (a, b, c) = (top(&wide, 0), top(&wide, 1), top(&wide, 2));
    assert!(a.0 < b.0 && b.0 < c.0, "three columns: {a:?} {b:?} {c:?}");
    assert!(a.1 == b.1 && b.1 == c.1, "in one row: {a:?} {b:?} {c:?}");
    let narrow = drawn(&cx, &flow, NARROW, 448.0);
    let (a, b, c) = (top(&narrow, 0), top(&narrow, 1), top(&narrow, 2));
    assert!(a.1 < b.1 && b.1 < c.1, "one column: {a:?} {b:?} {c:?}");
}

/// Invariant: In the narrow column the list of what can be placed stands behind Add: a chip of the list is drawn only once Add is pressed, and its way out brings the board back; on a wide window the list is drawn with the board.
/// Regression: The list was drawn under the places at every width and Add drew nothing, so the narrow column was a long scroll.
/// Owner: app
#[test]
fn the_narrow_column_keeps_the_list_behind_add() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    send(&mut flow, &cx, BoardPress::Customize);
    let seed = BoardPress::Chip(Chip::List(Thing::Seed(0)));
    let narrow = drawn(&cx, &flow, NARROW, 448.0);
    assert!(rects(&narrow, seed).is_empty());
    assert_eq!(rects(&narrow, BoardPress::OpenList).len(), 1);
    assert!(!rects(&drawn(&cx, &flow, WIDE, 2200.0), seed).is_empty());
    send(&mut flow, &cx, BoardPress::OpenList);
    let open = drawn(&cx, &flow, NARROW, 448.0);
    assert!(!rects(&open, seed).is_empty());
    assert!(rects(&open, BoardPress::Zone(Zone::Paper(0))).is_empty());
    send(&mut flow, &cx, BoardPress::CloseList);
    assert!(rects(&drawn(&cx, &flow, NARROW, 448.0), seed).is_empty());
}

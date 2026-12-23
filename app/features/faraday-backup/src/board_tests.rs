//! The backup board, by what a person arranging a wallet's plan would notice.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{WalletSource, WalletView};
use faraday_kernel::{AtLock, Ctx, StepFlow, WalletId};
use faraday_keys::Keys;
use faraday_plan::{Answers, At, Spot, What};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use crate::board::menu::{MenuRow, Verb};
use crate::board::{BoardPress, Chip, Ready, Thing, Zone, codex32, takes};
use crate::tests::{Held, begun, held, on};
use crate::{BackUp, Out, Own, PlanNow};

/// Presses `p` on the board, and how many lines it said. Past the lock the wallet's flow takes the
/// change it is sent.
fn press(flow: &mut BackUp, cx: &Ctx<'_>, p: BoardPress) -> usize {
    assert!(flow.refuses(&Own::Board(p), &cx.view).is_none());
    let fx = seen(flow.own(Own::Board(p), cx));
    for out in fx.outs {
        if let Out::PlanChanged { to, .. } = out {
            the_flow_keeps(flow, cx, *to);
        }
    }
    fx.notes.len()
}

/// The wallet's flow says its plan is `answers`.
fn the_flow_keeps(flow: &mut BackUp, cx: &Ctx<'_>, answers: Answers) {
    let wallet = cx.view.session.wallet(WalletId::minted(0));
    let now = PlanNow {
        checksum: Text::of(wallet.expect("the wallet").policy.checksum()),
        shape: flow.kept_shape().clone(),
        answers,
    };
    let _ = flow.own(Own::PlanNow(Box::new(now)), cx);
}

/// A backup begun with the board opened for changes.
fn opened(cx: &Ctx<'_>) -> BackUp {
    let mut flow = begun(cx);
    assert_eq!(press(&mut flow, cx, BoardPress::Customize), 0);
    flow
}

/// The controls the plan stage draws for the board, in the order they are drawn: the hits of a
/// frame of the board's organism, on a wide window (the list beside the places; the narrow
/// column's Add is `board_layout_tests`).
fn drawn(
    cx: &Ctx<'_>,
    flow: &BackUp,
) -> Vec<faraday_app_test::Hit<FlowPress<crate::Step, crate::Press>>> {
    use faraday_organisms::content::{Block, Organism};
    use faraday_present::ShowFlow;
    faraday_app_test::with_show(|show| {
        let blocks = flow.card(&cx.view, show).0;
        faraday_app_test::hits_of((2400, 6000), |ui| {
            for b in &blocks {
                if let Block::Part(Organism::Board(m)) = b {
                    faraday_organisms::board::draw(m, ui, (16.0, 16.0, 2200.0));
                }
            }
        })
    })
}

fn wanted(p: BoardPress) -> FlowPress<crate::Step, crate::Press> {
    FlowPress::Own(crate::Press::Board(Box::new(p)))
}

/// Whether the board draws a control that sends `p`.
fn drawn_press(cx: &Ctx<'_>, flow: &BackUp, p: BoardPress) -> bool {
    drawn(cx, flow).iter().any(|h| h.press == wanted(p))
}

/// Presses the control the board draws for `p`, at the middle of it as a finger would: the press
/// taken there must be `p`, and it is sent.
fn tap(flow: &mut BackUp, cx: &Ctx<'_>, p: BoardPress) -> usize {
    let hits = drawn(cx, flow);
    let Some(hit) = hits.iter().find(|h| h.press == wanted(p)) else {
        panic!("the board draws no control for {p:?}");
    };
    // The middle of the control, or where a finger on a box reaches the box between its chips.
    let (r, w) = (hit.rect, wanted(p));
    let lands =
        |x: i32, y: i32| faraday_app_test::hit_at(&hits, x, y).is_some_and(|h| h.press == w);
    let middle = (r.x + r.w / 2, r.y + r.h / 2);
    let reached = if lands(middle.0, middle.1) {
        true
    } else if matches!(p, BoardPress::Zone(_)) {
        (r.y..r.y + r.h)
            .step_by(2)
            .any(|y| (r.x..r.x + r.w).step_by(2).any(|x| lands(x, y)))
    } else {
        false
    };
    assert!(reached, "a press on the control of {p:?} lands elsewhere");
    press(flow, cx, p)
}

fn map(flow: &BackUp) -> Vec<Spot> {
    faraday_plan::stored_map(flow.shape(), flow.answers())
}

fn at_place(flow: &BackUp, p: usize) -> Vec<What> {
    faraday_plan::holds_at(&map(flow), At::Place(p))
}

fn lock(flow: &mut BackUp, cx: &Ctx<'_>, past: bool) {
    let _ = flow.own(Own::PastLock(past), cx);
    if past {
        let its = flow.answers().clone();
        the_flow_keeps(flow, cx, its);
    }
}

/// Invariant: The board shows the placement and takes no change until Customize backup: a press on + stick adds nothing, and after Customize it adds an empty stick.
/// Regression: The board took drops and + stick presses before Customize backup, so a plan chosen as it stood was edited by a stray press.
/// Owner: app
#[test]
fn the_board_takes_no_change_until_customize_backup() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert!(!flow.answers().custom);
    assert_eq!(
        press(&mut flow, &cx, BoardPress::Zone(Zone::NewStick(0))),
        0
    );
    assert!(flow.board().empty.is_empty());
    assert_eq!(press(&mut flow, &cx, BoardPress::Customize), 0);
    assert!(flow.answers().custom);
    assert_eq!(
        press(&mut flow, &cx, BoardPress::Zone(Zone::NewStick(0))),
        0
    );
    assert_eq!(flow.board().empty, vec![1]);
}

/// Invariant: A place is added only while there are fewer places than keys, and a single key keeps its one place.
/// Regression: Add place had no bound but the most the plan holds, so a single key got a second place that kept nothing.
/// Owner: app
#[test]
fn a_place_is_added_only_while_there_are_fewer_than_one_per_key() {
    let view = TestView::device();
    let single = held("Spending", true, 0);
    let cx = on(&view, &single);
    let mut flow = opened(&cx);
    press(&mut flow, &cx, BoardPress::AddPlace);
    assert_eq!(flow.answers().places, 1);
    assert!(!flow.view().is_some_and(|v| v.room));

    let three = held("Savings", true, 0);
    let cx = on(&view, &three);
    let mut flow = opened(&cx);
    assert_eq!(flow.answers().places, 3);
    press(&mut flow, &cx, BoardPress::AddPlace);
    assert_eq!(flow.answers().places, 3);
    // A place taken off with its seed asks first, then goes; one more is then room.
    press(&mut flow, &cx, BoardPress::RemovePlace(2));
    assert_eq!(flow.answers().places, 3);
    press(&mut flow, &cx, BoardPress::RemovePlace(2));
    assert_eq!(flow.answers().places, 2);
    assert!(flow.view().is_some_and(|v| v.room));
    press(&mut flow, &cx, BoardPress::AddPlace);
    assert_eq!(flow.answers().places, 3);
    press(&mut flow, &cx, BoardPress::AddPlace);
    assert_eq!(flow.answers().places, 3);
}

/// Invariant: A chip is picked up only where it can go: a seed whose key is not here is not picked up, and nothing is placed from it.
/// Regression: A cosigner's seed, whose key is not loaded, was picked up and placed on paper, a copy of words nobody here has.
/// Owner: app
#[test]
fn a_seed_whose_key_is_not_here_is_not_picked_up() {
    let view = TestView::device();
    let none = held("Spending", false, 0);
    let cx = on(&view, &none);
    let mut flow = opened(&cx);
    let before = flow.answers().clone();
    press(&mut flow, &cx, BoardPress::Chip(Chip::List(Thing::Seed(0))));
    assert_eq!(flow.board().held, None);
    press(&mut flow, &cx, BoardPress::Zone(Zone::Paper(0)));
    assert_eq!(*flow.answers(), before);
    let list = flow.view().map(|v| v.seeds.clone()).unwrap_or_default();
    assert!(list.iter().all(|e| e.dim && !e.menu));

    let loaded = held("Spending", true, 0);
    let cx = on(&view, &loaded);
    let mut flow = opened(&cx);
    press(&mut flow, &cx, BoardPress::Chip(Chip::List(Thing::Seed(0))));
    assert_eq!(flow.board().held, Some(Chip::List(Thing::Seed(0))));
}

/// Invariant: A press on a placed chip's x takes the chip off its box and one on a list chip then a box places it, each reached by pressing what the board draws.
/// Regression: A box's press was drawn over the chips in it, so a press on a seed's x on paper reached the box and the seed stayed.
/// Owner: app
#[test]
fn a_chip_taken_off_or_placed_changes_the_plan() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert_eq!(tap(&mut flow, &cx, BoardPress::Customize), 0);
    let seed = |w: &What| matches!(w, What::Written(c) if c.seed == 0);
    assert!(at_place(&flow, 0).iter().any(seed));
    tap(
        &mut flow,
        &cx,
        BoardPress::Off(Zone::Paper(0), Thing::Seed(0)),
    );
    assert!(!at_place(&flow, 0).iter().any(seed));
    // The seed is kept nowhere: the board says so, and the checklist is refused.
    assert!(flow.view().is_some_and(|v| !v.warnings.is_empty()));
    assert!(flow.refuses(&Own::Checklist, &cx.view).is_some());
    // Held from the list and put on the paper, it is back.
    tap(&mut flow, &cx, BoardPress::Chip(Chip::List(Thing::Seed(0))));
    tap(&mut flow, &cx, BoardPress::Zone(Zone::Paper(0)));
    assert!(at_place(&flow, 0).iter().any(seed));
    assert!(flow.refuses(&Own::Checklist, &cx.view).is_none());
}

/// Invariant: Every control of a placed chip (its name, x, dots and forms) takes the press at its middle, and a box takes one beside its chips.
/// Regression: A box's press was registered after the chips in it, so the last control drawn under a point was the box and no chip's x, dots or forms could be pressed.
/// Owner: app
#[test]
fn a_press_on_a_placed_chip_reaches_the_chip_and_not_its_box() {
    let view = TestView::device();
    let three = held("Savings", true, 0);
    let cx = on(&view, &three);
    let mut flow = begun(&cx);
    assert_eq!(tap(&mut flow, &cx, BoardPress::Customize), 0);
    let hits = drawn(&cx, &flow);
    let mut chips = 0;
    for h in &hits {
        let FlowPress::Own(crate::Press::Board(p)) = &h.press else {
            continue;
        };
        if matches!(
            **p,
            BoardPress::Off(..) | BoardPress::Form(..) | BoardPress::Chip(Chip::Placed(..))
        ) {
            chips += 1;
            let at =
                faraday_app_test::hit_at(&hits, h.rect.x + h.rect.w / 2, h.rect.y + h.rect.h / 2);
            assert!(
                at.map(|a| a.press.clone()) == Some(h.press.clone()),
                "a press on {p:?} lands on another control"
            );
        }
    }
    assert!(chips > 3);
}

/// Invariant: The last form of a chip on a zone stays on, and a form toggled on adds that form.
/// Regression: Turning off the only form of a seed on paper took the seed off the paper by a toggle, with no x pressed.
/// Owner: app
#[test]
fn the_last_form_of_a_chip_stays_on() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = opened(&cx);
    let forms = |flow: &BackUp| {
        flow.view()
            .and_then(|v| v.places.first().map(|c| c.paper.chips.clone()))
            .and_then(|chips| {
                chips
                    .into_iter()
                    .find(|c| c.chip == Chip::Placed(Zone::Paper(0), Thing::Seed(0)))
            })
            .map(|c| c.forms.iter().map(|(_, on)| *on).collect::<Vec<bool>>())
            .unwrap_or_default()
    };
    assert_eq!(forms(&flow), vec![true, false]);
    let toggle = |k: u8| BoardPress::Form(Zone::Paper(0), Thing::Seed(0), k);
    press(&mut flow, &cx, toggle(0));
    assert_eq!(forms(&flow), vec![true, false]);
    press(&mut flow, &cx, toggle(1));
    assert_eq!(forms(&flow), vec![true, true]);
    press(&mut flow, &cx, toggle(0));
    assert_eq!(forms(&flow), vec![false, true]);
}

/// Invariant: After the lock paper and files stay as made: a chip on them is not picked up, taken off or toggled, a press on them says why, and the plan is as it was; a vault's stick still changes.
/// Regression: A flow past its lock let a paper copy it had already written be taken off the plan.
/// Owner: app
#[test]
fn after_the_lock_paper_and_files_stay_as_made() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = opened(&cx);
    lock(&mut flow, &cx, true);
    let before = flow.answers().clone();
    let off = BoardPress::Off(Zone::Paper(0), Thing::Seed(0));
    assert_eq!(press(&mut flow, &cx, off), 1);
    assert_eq!(
        press(
            &mut flow,
            &cx,
            BoardPress::Chip(Chip::Placed(Zone::Paper(0), Thing::Seed(0)))
        ),
        1
    );
    assert_eq!(flow.board().held, None);
    assert_eq!(
        press(
            &mut flow,
            &cx,
            BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1)
        ),
        1
    );
    assert_eq!(press(&mut flow, &cx, BoardPress::Zone(Zone::Paper(0))), 1);
    assert_eq!(*flow.answers(), before);
    // The board's own empty stick is not a file: it is added before and after.
    assert_eq!(
        press(&mut flow, &cx, BoardPress::Zone(Zone::NewStick(0))),
        0
    );
    assert_eq!(flow.board().empty, vec![1]);
    // Unlocked again, the same press takes the copy off.
    lock(&mut flow, &cx, false);
    assert_eq!(press(&mut flow, &cx, off), 0);
    assert_ne!(*flow.answers(), before);
}

/// Invariant: After the lock a ready plan, the watch-only software and its x are refused with the line about the lock, and the software dropped on a zone is refused.
/// Regression: A ready plan chosen after the lock replaced the placement whose paper and files were already written.
/// Owner: app
#[test]
fn after_the_lock_a_ready_plan_and_the_software_are_refused() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    lock(&mut flow, &cx, true);
    let before = flow.answers().clone();
    for p in [BoardPress::Plan(Ready::PaperAndVault), BoardPress::Software] {
        assert_eq!(press(&mut flow, &cx, p), 1, "{p:?}");
    }
    assert_eq!(press(&mut flow, &cx, BoardPress::Customize), 0);
    for p in [
        BoardPress::Partials,
        BoardPress::RemoveSoftware,
        BoardPress::Chip(Chip::List(Thing::Software)),
    ] {
        assert_eq!(press(&mut flow, &cx, p), 1, "{p:?}");
    }
    assert_eq!(flow.answers().software, before.software);
    assert!(flow.view().is_some_and(|v| v.software_entry.is_none()));
}

/// Invariant: After the lock only the last place is taken off, a stick that carries a file is refused with the line about the lock, and one that carries a vault alone goes.
/// Regression: A place before another was taken off after the lock and renumbered sticks already written and named.
/// Owner: app
#[test]
fn after_the_lock_only_the_last_place_and_a_stick_of_a_vault_alone_go() {
    let view = TestView::device();
    let three = held("Savings", true, 0);
    let cx = on(&view, &three);
    let mut flow = opened(&cx);
    lock(&mut flow, &cx, true);
    // Only the last place draws an x.
    assert!(!drawn_press(&cx, &flow, BoardPress::RemovePlace(0)));
    assert!(!drawn_press(&cx, &flow, BoardPress::RemovePlace(1)));
    assert_eq!(tap(&mut flow, &cx, BoardPress::RemovePlace(2)), 0);
    assert_eq!(flow.answers().places, 3);
    tap(&mut flow, &cx, BoardPress::RemovePlaceSure(2));
    assert_eq!(flow.answers().places, 2);

    let one = held("Spending", true, 0);
    let cx = on(&view, &one);
    let mut flow = begun(&cx);
    tap(&mut flow, &cx, BoardPress::Plan(Ready::PaperAndVault));
    // The read-only board draws no x on a stick.
    assert!(!drawn_press(&cx, &flow, BoardPress::RemoveStick(0, 0)));
    tap(&mut flow, &cx, BoardPress::Customize);
    let sticks = |flow: &BackUp| faraday_plan::sticks_at(&map(flow), 0);
    assert_eq!(sticks(&flow), 1);
    // A file on the vault's stick, then the lock.
    tap(&mut flow, &cx, BoardPress::Chip(Chip::List(Thing::Whole)));
    tap(&mut flow, &cx, BoardPress::Zone(Zone::Files(0, 0)));
    assert!(faraday_plan::holds_at(&map(&flow), At::Stick(0, 0)).len() > 1);
    lock(&mut flow, &cx, true);
    assert!(!drawn_press(&cx, &flow, BoardPress::RemoveStick(0, 0)));
    assert_eq!(sticks(&flow), 1);
    // Without the file the stick carries its vault alone, and goes.
    lock(&mut flow, &cx, false);
    tap(
        &mut flow,
        &cx,
        BoardPress::Off(Zone::Files(0, 0), Thing::Whole),
    );
    lock(&mut flow, &cx, true);
    assert_eq!(tap(&mut flow, &cx, BoardPress::RemoveStick(0, 0)), 0);
    assert_eq!(sticks(&flow), 0);
}

/// Invariant: An empty stick added by + stick is the board's, not the plan's: a chip dropped on it makes the place's next stick and takes one empty stick away, and a stick left unused goes when the board is left.
/// Regression: Empty sticks stayed on the board after Make the checklist and counted as sticks the plan had.
/// Owner: app
#[test]
fn an_empty_stick_is_the_boards_until_something_is_put_on_it() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = opened(&cx);
    press(&mut flow, &cx, BoardPress::Zone(Zone::NewStick(0)));
    press(&mut flow, &cx, BoardPress::Zone(Zone::NewStick(0)));
    assert_eq!(flow.board().empty, vec![2]);
    assert_eq!(faraday_plan::sticks_at(&map(&flow), 0), 0);
    // The empty sticks are drawn after the plan's, numbered on.
    let labels = |flow: &BackUp| {
        flow.view()
            .map(|v| {
                v.places[0]
                    .sticks
                    .iter()
                    .map(|s| s.label.clone())
                    .collect::<Vec<Text>>()
            })
            .unwrap_or_default()
    };
    assert_eq!(labels(&flow).len(), 2);
    press(&mut flow, &cx, BoardPress::RemoveEmpty(0));
    assert_eq!(flow.board().empty, vec![1]);
    press(&mut flow, &cx, BoardPress::Chip(Chip::List(Thing::Whole)));
    press(&mut flow, &cx, BoardPress::Zone(Zone::Empty(0, 0)));
    assert_eq!(faraday_plan::sticks_at(&map(&flow), 0), 1);
    assert_eq!(flow.board().empty, vec![0]);
    press(&mut flow, &cx, BoardPress::Zone(Zone::NewStick(0)));
    assert!(flow.forward(&cx).is_ok());
    assert!(flow.board().empty.is_empty());
}

/// Invariant: A vault that holds something asks before it goes and is taken off by the Take off under its ask, a vault keeps a copy of the plan by its checkbox, a place that holds something asks before it goes, and a single place draws no x.
/// Regression: The x on a vault chip took off a vault holding the wallet's seed at the first press, and the board drew no x on a vault and no checkbox, so a vault once on the plan could neither go nor change what it keeps.
/// Owner: app
#[test]
fn a_vault_or_a_place_that_holds_something_asks_first() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    tap(&mut flow, &cx, BoardPress::Plan(Ready::PaperAndVault));
    let holds = |flow: &BackUp| !faraday_plan::holds_at(&map(flow), At::Vault(0)).is_empty();
    assert!(holds(&flow));
    tap(&mut flow, &cx, BoardPress::Customize);
    let keeps = |flow: &BackUp| {
        flow.view()
            .is_some_and(|v| v.vault_keeps == vec![(0, true)])
    };
    let before = keeps(&flow);
    tap(&mut flow, &cx, BoardPress::VaultKeeps(0));
    assert_ne!(keeps(&flow), before);
    tap(&mut flow, &cx, BoardPress::RemoveVault(0));
    assert_eq!(flow.board().removing, Some(0));
    assert!(flow.view().is_some_and(|v| v.vaults[0].holds.is_some()));
    assert!(holds(&flow));
    tap(&mut flow, &cx, BoardPress::RemoveVaultSure(0));
    assert!(!holds(&flow));
    assert_eq!(flow.board().removing, None);
    // A single place draws no x.
    assert!(!drawn_press(&cx, &flow, BoardPress::RemovePlace(0)));

    // A place with a seed on it asks, then goes by the Take off under its ask.
    let three = held_of_three();
    let cx = on(&view, &three);
    let mut flow = opened(&cx);
    tap(&mut flow, &cx, BoardPress::RemovePlace(0));
    assert_eq!(flow.board().removing_place, Some(0));
    assert_eq!(flow.answers().places, 3);
    tap(&mut flow, &cx, BoardPress::RemovePlaceSure(0));
    assert_eq!(flow.answers().places, 2);
}

fn held_of_three() -> Held {
    held("Savings", true, 0)
}

/// Invariant: A seed put at a place that brings it to the number of seeds a spend takes asks on a sheet, with the plan as it was for Take it off; Keep it leaves the drop.
/// Regression: A seed dropped at a place of a 2-of-3 wallet that then held two seeds raised no question, so one place could spend alone without being told.
/// Owner: app
#[test]
fn a_drop_that_lets_a_place_spend_asks_and_take_it_off_undoes_it() {
    let view = TestView::device();
    let three = held("Savings", true, 0);
    let cx = on(&view, &three);
    let mut flow = opened(&cx);
    let before = flow.answers().clone();
    tap(&mut flow, &cx, BoardPress::Chip(Chip::List(Thing::Seed(1))));
    tap(&mut flow, &cx, BoardPress::Zone(Zone::Paper(0)));
    let sees = flow.board().sees.clone();
    assert!(sees.as_ref().is_some_and(|s| s.spend));
    assert_ne!(*flow.answers(), before);
    tap(&mut flow, &cx, BoardPress::SeesUndo);
    assert_eq!(*flow.answers(), before);
    assert!(flow.board().sees.is_none());
    tap(&mut flow, &cx, BoardPress::Chip(Chip::List(Thing::Seed(1))));
    tap(&mut flow, &cx, BoardPress::Zone(Zone::Paper(0)));
    assert!(flow.board().sees.is_some());
    tap(&mut flow, &cx, BoardPress::SeesKeep);
    assert!(flow.board().sees.is_none());
    assert_ne!(*flow.answers(), before);
}

/// Invariant: The read-only board offers the ready plans first, marks the one it is, and offers none once it is opened for changes.
/// Regression: The ready plans stayed offered after Customize backup and a press on one replaced the placement just edited.
/// Owner: app
#[test]
fn the_ready_plans_are_offered_while_the_board_is_read_only() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    let ready = |flow: &BackUp| flow.view().map(|v| v.ready.clone()).unwrap_or_default();
    let names: Vec<Ready> = ready(&flow).iter().map(|&(r, _)| r).collect();
    assert_eq!(names, Ready::ALL.to_vec());
    tap(&mut flow, &cx, BoardPress::Plan(Ready::TwoVaults));
    assert!(!flow.answers().custom);
    assert!(ready(&flow).contains(&(Ready::TwoVaults, true)));
    assert!(ready(&flow).contains(&(Ready::PaperOnly, false)));
    tap(&mut flow, &cx, BoardPress::Plan(Ready::PaperOnly));
    assert!(ready(&flow).contains(&(Ready::PaperOnly, true)));
    assert!(ready(&flow).contains(&(Ready::TwoVaults, false)));
    tap(&mut flow, &cx, BoardPress::Customize);
    assert!(ready(&flow).is_empty());
    // Once opened, no ready plan is drawn to press.
    assert!(!drawn_press(&cx, &flow, BoardPress::Plan(Ready::PaperOnly)));
}

/// Invariant: The Krux row is offered for a 12 or 24 word English seed held here, before the lock, and not after it; a seed that cannot have a code reads the reason.
/// Regression: The Krux row was offered for a seed of 15 words, whose code cannot be made, and after the lock.
/// Owner: app
#[test]
fn the_krux_row_is_offered_only_for_a_12_or_24_word_english_seed_before_the_lock() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = opened(&cx);
    let rows = |flow: &BackUp| {
        flow.board()
            .menu
            .as_ref()
            .map(|m| m.rows.clone())
            .unwrap_or_default()
    };
    tap(&mut flow, &cx, BoardPress::Menu(Chip::List(Thing::Seed(0))));
    assert!(rows(&flow).contains(&MenuRow::Item(
        Text::of(EN.board_menu_kef),
        BoardPress::MenuVerb(Verb::Kef)
    )));
    // Choosing it lists the boxes a code goes to; one is chosen and the code is kept there.
    tap(&mut flow, &cx, BoardPress::MenuVerb(Verb::Kef));
    assert_eq!(
        flow.board().menu.as_ref().and_then(|m| m.verb),
        Some(Verb::Kef)
    );
    tap(&mut flow, &cx, BoardPress::MenuTo(Zone::Paper(0)));
    assert!(flow.board().menu.is_none());
    assert!(at_place(&flow, 0).iter().any(
        |w| matches!(w, faraday_plan::What::Written(c) if c.form == faraday_forms::Form::Krux)
    ));
    // After the lock the row is not there at all.
    lock(&mut flow, &cx, true);
    press(&mut flow, &cx, BoardPress::Menu(Chip::List(Thing::Seed(0))));
    assert!(rows(&flow).iter().all(|r| !matches!(
        r,
        MenuRow::Item(_, BoardPress::MenuVerb(Verb::Kef)) | MenuRow::Off(..)
    )));

    // A seed of 15 words reads the reason.
    let fifteen = fifteen_words();
    let cx = on(&view, &fifteen);
    let mut flow = opened(&cx);
    press(&mut flow, &cx, BoardPress::Menu(Chip::List(Thing::Seed(0))));
    assert!(rows(&flow).contains(&MenuRow::Off(
        Text::of(EN.board_menu_kef),
        Text::of(EN.kef_not_offered)
    )));
}

/// The first key of 15 words and its single-key wallet.
fn fifteen_words() -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon address";
    assert!(keys.add_words(c, words, "Fifteen", None).is_ok());
    let fp = keys.all().next().map(|k| k.fingerprint).expect("a key");
    let path = "m/84'/1'/0'";
    let derivation: faraday_bip::bitcoin::bip32::DerivationPath = path.parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &derivation).expect("an xpub");
    let descriptor = format!("wpkh([{fp}/84h/1h/0h]{xpub}/<0;1>/*)");
    let policy = WalletPolicy::parse_any(c, &descriptor).expect("a wallet");
    Held::of(
        keys,
        vec![WalletView {
            id: WalletId::minted(0),
            name: Text::of("Fifteen"),
            policy,
            source: WalletSource::Made,
            checked: true,
            network: Network::Testnet,
            ticks: Vec::new(),
        }],
    )
}

/// Invariant: A share has no Copy to in its menu, every placed chip has Take off, and Move to is offered only where a box takes the chip.
/// Regression: A share handed out by Faraday was copied by hand to a second place, leaving two places with the same share.
/// Owner: app
#[test]
fn a_share_is_moved_but_not_copied_and_a_chip_can_always_be_taken_off() {
    let view = TestView::device();
    let three = held("Savings", true, 0);
    let cx = on(&view, &three);
    let mut flow = opened(&cx);
    press(&mut flow, &cx, BoardPress::Partials);
    let shares: Vec<Thing> = at_place(&flow, 0)
        .into_iter()
        .flat_map(crate::board::things_of)
        .filter(|t| matches!(t, Thing::Share(_)))
        .collect();
    assert!(!shares.is_empty());
    let share = Chip::Placed(Zone::Paper(0), shares[0]);
    press(&mut flow, &cx, BoardPress::Menu(share));
    let presses = flow
        .board()
        .menu
        .as_ref()
        .map(|m| m.presses())
        .unwrap_or_default();
    assert!(presses.contains(&BoardPress::Off(Zone::Paper(0), shares[0])));
    assert!(!presses.contains(&BoardPress::MenuVerb(Verb::Copy)));
    // A seed's chip offers the copy.
    press(&mut flow, &cx, BoardPress::MenuClose);
    let seed = Chip::Placed(Zone::Paper(0), Thing::Seed(0));
    press(&mut flow, &cx, BoardPress::Menu(seed));
    let presses = flow
        .board()
        .menu
        .as_ref()
        .map(|m| m.presses())
        .unwrap_or_default();
    assert!(presses.contains(&BoardPress::MenuVerb(Verb::Copy)));
    assert!(presses.contains(&BoardPress::MenuVerb(Verb::Move)));
    // A press outside the menu closes it first.
    press(&mut flow, &cx, BoardPress::LetGo);
    assert!(flow.board().menu.is_none());
    // A menu choice that is not among its rows is not taken.
    press(&mut flow, &cx, BoardPress::Menu(seed));
    let before = flow.answers().clone();
    press(&mut flow, &cx, BoardPress::MenuTo(Zone::Scanned));
    assert_eq!(*flow.answers(), before);
    assert!(flow.board().menu.is_some());
}

/// Invariant: Which zone takes which chip: a seed only where its key is here (a vault takes one kept as shares), a passphrase with its seed, a share only for a splitting description, a vault's stick on a card or a stick and never in a vault, a code or a part never in a vault, the software only before the lock, and nothing on the list.
/// Regression: A vault took a Seed XOR part and a Krux code, records the vault does not keep.
/// Owner: app
#[test]
fn which_zone_takes_which_chip() {
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);
    let flow = begun(&cx);
    let shape = flow.shape();
    let v = Zone::Vault(0, 0, 0);
    assert!(takes(shape, Zone::Paper(0), Thing::Seed(0), false));
    assert!(!takes(shape, Zone::Paper(0), Thing::Seed(7), false));
    assert!(takes(shape, Zone::Paper(0), Thing::Share(0), false));
    assert!(!takes(shape, Zone::Paper(0), Thing::Share(3), false));
    assert!(takes(shape, Zone::Card(0), Thing::Vault(0), false));
    assert!(takes(shape, Zone::NewStick(0), Thing::Vault(0), true));
    assert!(!takes(shape, Zone::Paper(0), Thing::Vault(0), false));
    assert!(!takes(shape, v, Thing::Vault(0), false));
    assert!(takes(shape, v, Thing::Seed(0), false));
    assert!(takes(shape, v, Thing::Seed(0), true));
    assert!(!takes(shape, v, Thing::Kef(0), false));
    assert!(!takes(shape, v, Thing::Part(0, 0), false));
    assert!(takes(shape, Zone::Paper(0), Thing::Kef(0), false));
    assert!(!takes(shape, Zone::Paper(0), Thing::Kef(0), true));
    assert!(!takes(shape, Zone::Scanned, Thing::Seed(0), false));
    assert!(takes(shape, Zone::SoftStick, Thing::Whole, false));
    assert!(!takes(shape, Zone::SoftStick, Thing::Seed(0), false));
    assert!(!takes(shape, Zone::Scanned, Thing::Software, true));
    assert!(takes(shape, Zone::Scanned, Thing::Software, false));
    assert!(!takes(shape, Zone::List, Thing::Seed(0), false));
}

/// Invariant: A codex32 set whose threshold is 0 reads as the secret alone and raises none of the checks that count strings toward a threshold; a threshold of 2 or more does.
/// Regression: A set with the secret alone was warned of as a place that keeps enough strings to be the seed.
/// Owner: app
#[test]
fn a_codex32_set_of_the_secret_alone_raises_no_count_warnings() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let flow = begun(&cx);
    let shape = flow.shape().clone();
    let set = |k: u8, indices: Vec<usize>| Answers {
        codex32: vec![faraday_plan::codex32::C32 {
            seed: 0,
            k,
            length: 48,
            indices,
            identifier: *b"w0za",
            unknown: 0,
        }],
        ..Default::default()
    };
    let all_at_one_place = |a: &Answers| -> Vec<Spot> {
        let mut m = Vec::new();
        for j in a.codex32[0].indices.clone() {
            m = faraday_plan::with_added(&m, At::Place(0), What::codex32_share(0, j));
        }
        m
    };
    let alone = set(0, vec![faraday_plan::codex32::SECRET]);
    let two = set(2, vec![0, 1, 2]);
    let place = |p: usize| Text::of(&format!("Place {}", p + 1));
    let m = all_at_one_place(&alone);
    assert!(codex32::warnings(&shape, &alone, &m, &place).is_empty());
    let m = all_at_one_place(&two);
    let lines = codex32::warnings(&shape, &two, &m, &place);
    assert!(lines.iter().any(|l| l.as_str().contains("w0za")));
    let group = codex32::groups(&shape, &alone, &|t| crate::board::view::Entry {
        chip: Chip::List(t),
        name: Text::new(),
        count: Text::new(),
        dim: false,
        faint: false,
        holds: None,
        menu: false,
    });
    assert!(group[0].head.as_str().contains(EN.c32_secret_alone));
}

/// Invariant: A seed split into Seed XOR parts is a group in the list with a chip per part, each reading Not checked until its copy was typed back, and a part goes on paper only.
/// Regression: A part's chip showed no line, so a part not yet typed back read as kept.
/// Owner: app
#[test]
fn seed_xor_parts_are_a_group_of_chips_that_read_not_checked() {
    let view = TestView::device();
    let held = held("Spending", true, 2);
    let cx = on(&view, &held);
    let mut flow = opened(&cx);
    let board = flow.view().expect("a board").clone();
    assert_eq!(board.parts.len(), 1);
    let group = &board.parts[0];
    assert_eq!(group.strings.len(), 2);
    assert!(
        group
            .strings
            .iter()
            .all(|e| e.count.as_str().contains(EN.backups_not_checked))
    );
    // A part goes on paper and nowhere else.
    press(
        &mut flow,
        &cx,
        BoardPress::Menu(Chip::List(Thing::Part(0, 0))),
    );
    let rows = flow
        .board()
        .menu
        .as_ref()
        .map(|m| m.rows.clone())
        .unwrap_or_default();
    assert!(rows.iter().all(|r| match r {
        MenuRow::Item(_, BoardPress::MenuTo(z)) => matches!(z, Zone::Paper(_)),
        _ => true,
    }));
}

/// Invariant: Partial descriptions are offered for a description that splits (a `sortedmulti`, and Taproot's `tr(NUMS, sortedmulti_a)`, whose sheets Restore rebuilds); for a multisig that does not split (`multi`) the line says why, and after the lock they are not offered.
/// Regression: A Taproot multisig whose sheets rebuild it was not offered partial descriptions, though `main` splits it (main's wallet_backup::splits).
/// Owner: app
#[test]
fn partial_descriptions_are_offered_only_for_a_description_that_splits() {
    let view = TestView::device();
    let line = |name: &str, past: bool| {
        let held = held(name, true, 0);
        let cx = on(&view, &held);
        let mut flow = begun(&cx);
        lock(&mut flow, &cx, past);
        flow.view().and_then(|v| v.splits)
    };
    assert_eq!(line("Spending", false), None);
    assert_eq!(line("Savings", false), Some(None));
    assert_eq!(line("Savings", true), None);
    assert_eq!(line("Taproot multisig", false), Some(None));
    let multi = WalletPolicy::parse_any(
        test_compute(),
        "wsh(multi(2,[6738736c/48h/0h/0h/2h]xpub6FC1fXFP1GXLX5TKtcjHGT4q89SDRehkQLtbKJ2PzWcvbBHtyDsJPLtpLtkGqYNYZdVVAjRQ5kug9CsapegmmeRutpP7PW4u4wVF9JfkDhw/<0;1>/*,[b2b1f0cf/48h/0h/0h/2h]xpub6EWhjpPa6FqrcaPBuGBZRJVjzGJ1ZsMygRF26RwN932Vfkn1gyCiTbECVitBjRCkexEvetLdiqzTcYimmzYxyR1BZ79KNevgt61PDcukmC7/<0;1>/*))",
    )
    .expect("a multi wallet");
    assert_eq!(
        crate::board::lines::partials(Some(&multi), faraday_intake::rebuild::splits(&multi), false),
        Some(Some(EN.board_partials_not_offered))
    );
}

/// Invariant: A lock leaves nothing of the board: what is held, the menu, the empty sticks, the edits, the drawn board and the lock of the flow are gone.
/// Regression: A board's held chip and its edits survived a lock with the plan they were made to.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_of_the_board() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = opened(&cx);
    press(&mut flow, &cx, BoardPress::Zone(Zone::NewStick(0)));
    press(&mut flow, &cx, BoardPress::Chip(Chip::List(Thing::Seed(0))));
    press(
        &mut flow,
        &cx,
        BoardPress::Off(Zone::Paper(0), Thing::Seed(0)),
    );
    press(&mut flow, &cx, BoardPress::Menu(Chip::List(Thing::Whole)));
    lock(&mut flow, &cx, true);
    assert!(flow.board().menu.is_some() && flow.past_lock() && !flow.edits().is_empty());
    assert!(flow.view().is_some());
    flow.at_lock();
    assert_eq!(*flow.board(), crate::board::BoardState::default());
    assert!(flow.edits().is_empty() && flow.added().is_none());
    assert!(flow.view().is_none() && !flow.past_lock());
    assert!(!flow.holds().any());
}

/// What the plan stage draws of the board: each button's words and press, and the press of the
/// × of each chip on the first place's paper.
fn drawn_board(cx: &Ctx<'_>, flow: &BackUp) -> (Vec<(String, crate::Press)>, Vec<crate::Press>) {
    use faraday_organisms::content::{Block, Organism};
    use faraday_present::{FlowPress, ShowFlow};
    let own = |p: &FlowPress<crate::Step, crate::Press>| match p {
        FlowPress::Own(p) => Some(p.clone()),
        _ => None,
    };
    faraday_app_test::with_show(|show| {
        let blocks = flow.card(&cx.view, show).0;
        let mut buttons = Vec::new();
        let mut offs = Vec::new();
        for b in &blocks {
            if let Block::Part(Organism::Board(m)) = b {
                for x in &m.buttons {
                    if let Some(p) = own(&x.press) {
                        buttons.push((x.label.as_str().to_owned(), p));
                    }
                }
                if let Some(place) = m.places.first() {
                    offs.extend(
                        place
                            .paper
                            .chips
                            .iter()
                            .filter_map(|c| c.off.as_ref().and_then(own)),
                    );
                }
            }
        }
        (buttons, offs)
    })
}

/// Invariant: What the board draws is what a press takes: the read-only board draws Customize backup, and once opened the paper's seed chip draws a × that takes the seed off the paper.
/// Regression: The board's drawn model carried no presses, so the screen showed a plan with no way to open or change it.
/// Owner: app
#[test]
fn the_board_draws_the_buttons_and_chips_a_press_takes() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    let (buttons, offs) = drawn_board(&cx, &flow);
    assert!(offs.is_empty());
    let customize = buttons
        .iter()
        .find(|(label, _)| label == EN.board_customize)
        .map(|(_, p)| p.clone());
    let Some(customize) = customize else {
        panic!("the read-only board draws no Customize backup");
    };
    assert!(
        flow.refuses(&Own::from(customize.clone()), &cx.view)
            .is_none()
    );
    let _ = flow.own(Own::from(customize), &cx);
    assert!(flow.answers().custom);
    let (buttons, offs) = drawn_board(&cx, &flow);
    assert!(buttons.iter().all(|(label, _)| label != EN.board_customize));
    let seed_off = crate::Press::Board(Box::new(BoardPress::Off(Zone::Paper(0), Thing::Seed(0))));
    assert!(offs.contains(&seed_off));
    let _ = flow.own(Own::from(seed_off), &cx);
    assert!(
        !at_place(&flow, 0)
            .iter()
            .any(|w| matches!(w, What::Written(c) if c.seed == 0))
    );
}

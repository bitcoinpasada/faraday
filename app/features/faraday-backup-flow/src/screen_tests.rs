//! Backing up a key: what each card draws, and that every control drawn does what it says.

use faraday_app_test::{TestView, seen, with_show};
use faraday_kernel::{StepFlow, View};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_present::{FlowPress, ShowFlow};
use faraday_text::Text;

use crate::kind::{Kind, Step};
use crate::sticks::{Bound, Confirm};
use crate::{BackupFlow, Out, Own, Press, Refusal};

type P = FlowPress<Step, Press>;

fn bound() -> Bound {
    Bound {
        label: Text::of("USB1"),
        make: Default::default(),
        serial: None,
        listing: Vec::new(),
        vaults: Vec::new(),
        free: None,
        at: None,
        confirm: Confirm::Tap,
        picks: Vec::new(),
        declined: Vec::new(),
        boot: false,
    }
}

/// A flow at `step` with `n` places that keep vault 0.
fn flow(step: Step, n: usize) -> BackupFlow {
    let mut f = BackupFlow::new(Kind::Gpg);
    f.plan.places = vec![vec![0]; n];
    f.sync_slots();
    f.step = step;
    f
}

/// Every control a card draws, as what it offers.
fn offers(f: &BackupFlow, view: &View<'_>) -> Vec<Offered<P>> {
    let mut all = Vec::new();
    with_show(|show| {
        for block in f.card(view, show).0 {
            match block {
                Block::Buttons(bs) => all.extend(bs.into_iter().map(|b| b.offered)),
                Block::Rows(rs) => all.extend(rs.into_iter().map(|r| r.offered)),
                _ => {}
            }
        }
    });
    all
}

fn own_presses(f: &BackupFlow, view: &View<'_>) -> Vec<Press> {
    offers(f, view)
        .into_iter()
        .filter_map(|o| match o {
            Offered::Yes(FlowPress::Own(p)) => Some(p),
            _ => None,
        })
        .collect()
}

/// Invariant: Every press the Where card draws live changes the plan, at two places, at three, and with a place written.
/// Regression: A button was drawn whose press the flow ignores (Remove at the fewest places, Destroyed on a place not written), so a tap did nothing.
/// Owner: app
#[test]
fn every_live_press_on_the_where_card_changes_the_plan() {
    let v = TestView::device();
    let cx = v.ctx();
    for n in [2, 3] {
        let presses = own_presses(&flow(Step::Where, n), &cx.view);
        assert!(presses.len() >= 4, "the card draws its edits");
        for p in presses {
            let mut f = flow(Step::Where, n);
            let before = f.plan.clone();
            let _ = f.own(Own::from(p.clone()), &cx);
            let name = match &p {
                Press::AddPlace => "add".to_string(),
                Press::RemovePlace(a) => format!("remove{a}"),
                Press::Destroyed(a) => format!("destroyed{a}"),
                Press::PlaceVault(a, b) => format!("placevault{a},{b}"),
                Press::AlsoVault(a, b) => format!("also{a},{b}"),
                Press::Together(a) => format!("together{a}"),
                Press::PublicAt(a) => format!("public{a}"),
                Press::Want(a) => format!("want{a}"),
            };
            assert!(
                f.plan != before,
                "a press drawn live did nothing: {name} at {n}"
            );
        }
    }
    // A place written offers I destroyed this copy, which takes it out.
    let mut f = flow(Step::Where, 3);
    f.slots[0].written = Some(crate::Written {
        stick: Text::of("id"),
        label: Text::of("USB1"),
        serial: None,
        time: None,
        files: Vec::new(),
    });
    for p in own_presses(&f, &cx.view) {
        let mut g = flow(Step::Where, 3);
        g.slots[0].written = f.slots[0].written.clone();
        let before = g.plan.clone();
        let _ = g.own(Own::from(p), &cx);
        assert!(g.plan != before, "a press drawn live did nothing");
    }
}

/// Invariant: At the fewest places the Where card draws no Remove and Continue refused with the count; one more place and Continue is live.
/// Regression: Continue drawn live at one place of a key that cannot be made again.
/// Owner: app
#[test]
fn continue_on_where_is_refused_below_the_fewest_places() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = flow(Step::Where, 2);
    f.plan.places[1].clear();
    let offered = offers(&f, &cx.view);
    assert!(matches!(
        offered.last(),
        Some(Offered::Refused(FlowPress::Forward, _))
    ));
    assert!(matches!(f.forward(&cx), Err(Refusal::AtLeast(2))));
    let g = flow(Step::Where, 2);
    assert!(matches!(
        offers(&g, &cx.view).last(),
        Some(Offered::Yes(FlowPress::Forward))
    ));
}

/// Invariant: On Bring in the sticks a waiting stick's figure takes a press that makes the next stick its own, a checked figure takes none, and Continue is refused until every stick is read.
/// Regression: A checked figure drawn live (its sheet is not drawn), or Continue live with a stick waiting.
/// Owner: app
#[test]
fn a_waiting_figure_is_pressed_and_a_checked_one_is_not() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = flow(Step::Sticks, 2);
    f.slots[0].bound = Some(bound());
    let o = offers(&f, &cx.view);
    assert!(matches!(o[0], Offered::No));
    assert!(matches!(o[1], Offered::Yes(FlowPress::Own(Press::Want(1)))));
    assert!(matches!(o[2], Offered::Refused(FlowPress::Forward, _)));
    let _ = f.own(Own::from(Press::Want(1)), &cx);
    assert_eq!(f.live.want, Some(1));
    f.slots[1].bound = Some(bound());
    assert!(matches!(
        offers(&f, &cx.view).last(),
        Some(Offered::Yes(FlowPress::Forward))
    ));
}

/// Invariant: The Lock card's one press asks the session to lock and write.
/// Regression: The press moved the flow on without locking, so the key was written from an unlocked session.
/// Owner: app
#[test]
fn the_lock_card_asks_for_lock_and_write() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = flow(Step::Lock, 2);
    let o = offers(&f, &cx.view);
    assert!(matches!(o.as_slice(), [Offered::Yes(FlowPress::Forward)]));
    let fx = f.forward(&cx).ok().map(seen);
    assert!(matches!(
        fx.as_ref().map(|s| s.outs.as_slice()),
        Some([Out::LockAndWrite])
    ));
}

/// Invariant: The Vaults, Make and Write cards draw their Continue refused, as the flow refuses it, until the features that make a vault, make the key and write move the flow on.
/// Regression: A Continue drawn live on a card whose press only answers Waiting.
/// Owner: app
#[test]
fn the_cards_that_wait_for_another_feature_draw_continue_refused() {
    let v = TestView::device();
    let cx = v.ctx();
    for step in [Step::Vaults, Step::Make, Step::Write] {
        let mut f = flow(step, 2);
        assert!(matches!(
            offers(&f, &cx.view).last(),
            Some(Offered::Refused(FlowPress::Forward, _))
        ));
        assert!(matches!(f.forward(&cx), Err(Refusal::Waiting)));
    }
}

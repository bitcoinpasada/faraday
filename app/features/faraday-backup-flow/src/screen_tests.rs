//! Backing up a key: what each card draws, and that every control drawn does what it says.

use faraday_app_test::{TestView, seen, with_show};
use faraday_kernel::{Onward, StepFlow, View};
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
        // The container's Continue stands last, as it does on the screen.
        all.extend(faraday_present::onward_button(f, view, show).map(|b| b.offered));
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
            // A chip pressed is chosen to be placed: the plan waits for the stick pressed next.
            if let Press::Chip(v, on) = p {
                assert_eq!(f.live.chip, Some((v, on)), "a chip drawn live did nothing");
                continue;
            }
            let name = match &p {
                Press::AddPlace => "add".to_string(),
                Press::RemovePlace(a) => format!("remove{a}"),
                Press::Destroyed(a) => format!("destroyed{a}"),
                Press::PlaceVault(a, b) => format!("placevault{a},{b}"),
                Press::AlsoVault(a, b) => format!("also{a},{b}"),
                Press::Together(a) => format!("together{a}"),
                Press::PublicAt(a) => format!("public{a}"),
                Press::Want(a) => format!("want{a}"),
                Press::VaultExisting(a) => format!("existing{a}"),
                Press::Vaults(more) => format!("vaults{more}"),
                Press::Sticks(more) => format!("sticks{more}"),
                Press::PutOn(a, copy) => format!("puton{a},{copy}"),
                Press::TakeOff(a, b) => format!("takeoff{a},{b}"),
                Press::Chip(..) => "chip".to_string(),
                // Not drawn on Where: the sticks' and the other cards' presses.
                Press::AskLater(_)
                | Press::PutOff
                | Press::LaterCancel
                | Press::SheetClose
                | Press::ChangePlan
                | Press::UseAnother
                | Press::UseBoot(_)
                | Press::SaveBeside
                | Press::UseFile(..)
                | Press::Open(_)
                | Press::Pass(_)
                | Press::Unlock(_)
                | Press::NoPassphrase(_)
                | Press::CreateVault(..)
                | Press::BesideIt(_)
                | Press::AnotherStick(_)
                | Press::Keep(_)
                | Press::AddFromCopy
                | Press::PassKey(_)
                | Press::Entry(_)
                | Press::EntryAt(..)
                | Press::EntryKey(_)
                | Press::Term(_)
                | Press::Line
                | Press::LineAt(_)
                | Press::LineKey(_)
                | Press::NextLine
                | Press::LineAgain(_)
                | Press::ScanPaperkey
                | Press::ShowVault(_) => "not of Where".to_string(),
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
        let chip = matches!(p, Press::Chip(..));
        let _ = g.own(Own::from(p), &cx);
        assert!(
            g.plan != before || (chip && g.live.chip.is_some()),
            "a press drawn live did nothing"
        );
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
        Some(Offered::Refused(FlowPress::Forward(_), _))
    ));
    assert!(matches!(f.forward(&cx), Err(Refusal::AtLeast(2))));
    let g = flow(Step::Where, 2);
    assert!(matches!(
        offers(&g, &cx.view).last(),
        Some(Offered::Yes(FlowPress::Forward(_)))
    ));
}

/// Invariant: On Bring in the sticks a waiting stick's figure takes a press that makes the next stick its own, a checked figure takes the press that opens its sheet, and Continue is refused until every stick is read.
/// Regression: A checked figure took no press, so the stick read for a place could not be looked at, or Continue was live with a stick waiting.
/// Owner: app
#[test]
fn a_waiting_figure_makes_the_next_stick_its_own_and_a_checked_one_opens_its_sheet() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = flow(Step::Sticks, 2);
    f.slots[0].bound = Some(bound());
    let o = offers(&f, &cx.view);
    assert!(matches!(o[0], Offered::Yes(FlowPress::Own(Press::Want(0)))));
    assert!(matches!(o[1], Offered::Yes(FlowPress::Own(Press::Want(1)))));
    assert!(matches!(
        o.last(),
        Some(Offered::Refused(FlowPress::Forward(_), _))
    ));
    let _ = f.own(Own::from(Press::Want(1)), &cx);
    assert_eq!(f.live.want, Some(1));
    f.slots[1].bound = Some(bound());
    assert!(matches!(
        offers(&f, &cx.view).last(),
        Some(Offered::Yes(FlowPress::Forward(_)))
    ));
}

/// Invariant: The Lock card of the flow's own step draws **Lock and write** live and its press asks the lock, the step left for the carry to move on; the Lock card looked at again from the Write step draws no such press and its Continue asks nothing.
/// Regression: The press drawn refused while nothing could lock, or a Lock card looked at again locked a second time.
/// Owner: app
#[test]
fn lock_and_write_asks_the_lock_only_on_the_steps_own_card() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = flow(Step::Lock, 2);
    assert!(matches!(
        offers(&f, &cx.view).last(),
        Some(Offered::Yes(FlowPress::Forward(_)))
    ));
    let fx = f
        .forward(&cx)
        .unwrap_or_else(|_| panic!("Lock and write is taken"));
    assert!(matches!(seen(fx).outs.as_slice(), [Out::LockAndWrite]));
    assert_eq!(
        f.step,
        Step::Lock,
        "the carry moves the step on, not the press"
    );

    let mut f = flow(Step::Write, 2);
    assert!(f.open(Step::Lock));
    assert!(
        !offers(&f, &cx.view)
            .iter()
            .any(|o| matches!(o, Offered::Yes(FlowPress::Forward(_)))),
        "a Lock card looked at again draws no Lock and write"
    );
    assert!(matches!(f.forward(&cx), Err(Refusal::Waiting)));
}

/// Invariant: An earlier Bring in the sticks card, looked at again from a later step, draws no Continue and its figures take no press (only Change the plan, under every card, is live), and Continue there moves nothing.
/// Regression: Continue on that card was drawn live and set the step back to the one after the sticks, so a made key could no longer reach its Write card.
/// Owner: app
#[test]
fn an_earlier_sticks_card_does_not_move_the_flow_back() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = flow(Step::Write, 2);
    f.slots[0].bound = Some(bound());
    f.live.open = Some(Step::Sticks);
    let but_the_plan = |f: &BackupFlow| {
        offers(f, &cx.view)
            .into_iter()
            .filter(|o| !matches!(o, Offered::Yes(FlowPress::Own(Press::ChangePlan))))
            .all(|o| matches!(o, Offered::No))
    };
    assert!(but_the_plan(&f));
    f.slots[1].bound = Some(bound());
    assert!(but_the_plan(&f));
    assert!(f.forward(&cx).is_err());
    assert_eq!(f.step, Step::Write);
}

/// Invariant: While the session holds what was made or typed, Bring in the sticks draws only Change the plan and its Lock press, refused, and no figure or Continue.
/// Regression: The card drew its figures and Continue live in a session that was not clean, so a stick was brought in beside a held key.
/// Owner: app
#[test]
fn the_sticks_card_in_a_session_not_clean_offers_only_the_lock() {
    let v = TestView::device().with_unclean();
    let cx = v.ctx();
    let mut f = flow(Step::Sticks, 2);
    f.slots[0].bound = Some(bound());
    f.slots[1].bound = Some(bound());
    let o = offers(&f, &cx.view);
    assert!(matches!(
        o.as_slice(),
        [
            Offered::Yes(FlowPress::Own(Press::ChangePlan)),
            Offered::Refused(FlowPress::Forward(_), _)
        ]
    ));
    assert!(f.forward(&cx).is_err());
    assert_eq!(f.step, Step::Sticks);
}

/// Invariant: Once the key is made, a Where press that would leave it in no vault it was made in is drawn refused, and every press drawn live changes the plan.
/// Regression: Take off, Destroyed and a count drawn live while the flow declines them, so a tap did nothing.
/// Owner: app
#[test]
fn a_made_key_keeps_the_where_presses_that_would_lose_it_refused() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = flow(Step::Where, 3);
    f.plan.places = vec![vec![0], vec![1], vec![1]];
    f.plan.vaults.push(Default::default());
    f.sync_slots();
    f.made = true;
    f.made_in = vec![0];
    let all = offers(&f, &cx.view);
    let mut lost = Vec::new();
    for o in all {
        match o {
            Offered::Refused(FlowPress::Own(p), _) => lost.push(p),
            Offered::Yes(FlowPress::Own(p)) => {
                let mut g = flow(Step::Where, 3);
                g.plan = f.plan.clone();
                g.sync_slots();
                g.made = true;
                g.made_in = vec![0];
                let before = g.plan.clone();
                let chip = matches!(p, Press::Chip(..));
                let _ = g.own(Own::from(p), &cx);
                assert!(
                    g.plan != before || (chip && g.live.chip.is_some()),
                    "a press drawn live did nothing"
                );
            }
            _ => {}
        }
    }
    // Vault 0, the key's only vault, chosen on its stick: taking it off is refused; moving it is
    // not. Vault 1 on Stick 3 is also on Stick 4: taking it off is live.
    let lost_with = |chip: (usize, Option<usize>)| {
        let mut g = flow(Step::Where, 3);
        g.plan = f.plan.clone();
        g.sync_slots();
        g.made = true;
        g.made_in = vec![0];
        g.live.chip = Some(chip);
        offers(&g, &cx.view)
            .into_iter()
            .filter_map(|o| match o {
                Offered::Refused(FlowPress::Own(p), _) => Some(p),
                _ => None,
            })
            .collect::<Vec<Press>>()
    };
    assert!(lost_with((0, Some(0))).contains(&Press::TakeOff(0, 0)));
    assert!(!lost_with((0, Some(0))).contains(&Press::PutOn(1, false)));
    assert!(!lost_with((1, Some(1))).contains(&Press::TakeOff(1, 1)));
    assert!(
        lost.is_empty(),
        "nothing of the card as laid out loses the key"
    );
}

/// Invariant: The Vaults and Make cards draw their Continue refused, as the flow refuses it, until every vault the plan uses is open, and the Write card until the writing moves the flow on.
/// Regression: A Continue drawn live on a card whose press only answers a refusal.
/// Owner: app
#[test]
fn the_cards_that_wait_for_another_feature_draw_continue_refused() {
    let v = TestView::device();
    let cx = v.ctx();
    for step in [Step::Vaults, Step::Make, Step::Write] {
        let mut f = flow(step, 2);
        assert!(matches!(
            offers(&f, &cx.view).last(),
            Some(Offered::Refused(FlowPress::Forward(_), _))
        ));
        let refused = f.forward(&cx);
        if step == Step::Vaults || step == Step::Make {
            assert!(matches!(refused, Err(Refusal::UnlockFirst)));
        } else {
            assert!(matches!(refused, Err(Refusal::Waiting)));
        }
        assert_eq!(f.step, step, "Continue moved nothing");
    }
}

/// Invariant: In Practice the Make card of a GPG key or of Secure Boot keys draws its Make dimmed with Practice's refusal and a press on it makes nothing; a wallet's Make is not Practice's to refuse.
/// Regression: Practice refused the Secure Boot keys tile instead of Make (DEMO §4), or Make was refused only as waiting, so Practice would make the key once Make is wired.
/// Owner: app
#[test]
fn practice_refuses_make_for_a_gpg_key_and_secure_boot_keys() {
    let v = TestView::demo();
    let cx = v.ctx();
    for kind in [Kind::Gpg, Kind::SecureBoot] {
        let mut f = flow(Step::Make, 2);
        f.kind = kind;
        assert!(matches!(
            offers(&f, &cx.view).last(),
            Some(Offered::Refused(FlowPress::Forward(_), _))
        ));
        assert!(matches!(
            f.onward(&cx.view),
            Onward::Refused(Refusal::Practice)
        ));
        assert!(matches!(f.forward(&cx), Err(Refusal::Practice)), "{kind:?}");
        assert_eq!(f.step, Step::Make, "nothing made");
        assert!(f.subject.is_none(), "no key");
    }
    let mut f = flow(Step::Make, 2);
    f.kind = Kind::Wallet;
    assert!(!matches!(
        f.onward(&cx.view),
        Onward::Refused(Refusal::Practice)
    ));
    assert!(!matches!(f.forward(&cx), Err(Refusal::Practice)));
    // Outside Practice the Make card is not refused for Practice.
    let device = TestView::device();
    let dcx = device.ctx();
    let mut f = flow(Step::Make, 2);
    f.kind = Kind::SecureBoot;
    assert!(!matches!(f.forward(&dcx), Err(Refusal::Practice)));
}

/// Invariant: A vault of the plan with no file chosen draws the other choice, **An existing vault** or **A new vault**, and a press on it makes the vault the other and back; a vault with a file chosen or known draws no such press and takes none.
/// Regression: The Where card could only make new vaults, so a key could never go into a vault that exists, or the choice could be flipped after the vault was found.
/// Owner: app
#[test]
fn a_press_puts_a_vault_of_the_plan_into_an_existing_one_and_back() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = flow(Step::Where, 2);
    assert!(own_presses(&f, &cx.view).contains(&Press::VaultExisting(0)));
    let _ = f.own(Own::VaultExisting(0), &cx);
    assert!(f.plan.vaults[0].existing);
    let _ = f.own(Own::VaultExisting(0), &cx);
    assert!(!f.plan.vaults[0].existing);
    // A vault found has no choice left drawn.
    f.plan.vaults[0].salt = Some([1; 32]);
    assert!(!own_presses(&f, &cx.view).contains(&Press::VaultExisting(0)));
}

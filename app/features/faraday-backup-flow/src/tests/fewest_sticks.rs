//! A key that cannot be made again is kept on two sticks at least (`docs/BACKUP-FLOW.md` §13),
//! whichever card the person changes the plan from and goes on from.

use faraday_app_test::{Seen, TestView, seen, with_show};
use faraday_kernel::{Carried, Feature, Flow, FlowMsg, StepFlow, View, route};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_present::{FlowPress, ShowFlow};
use faraday_text::Text;

use super::stick_fixture::{BYTES, VAULT, at_write, sha};
use crate::kind::{Kind, Step};
use crate::sticks::{Subject, Written};
use crate::{BackupFlow, Own};

type Run = Flow<BackupFlow>;

fn send(f: &mut Run, v: &TestView, m: FlowMsg<Step, Own>) -> Seen<FlowMsg<Step, Own>, crate::Out> {
    seen(route::<BackupFlow>(f, m, &v.ctx()))
}

/// Whether the Sticks count's minus, the card's last, is drawn refused with its reason.
fn refused(f: &BackupFlow, view: &View<'_>) -> bool {
    let mut minus = false;
    with_show(|show| {
        for b in f.card(view, show).0 {
            if let Block::Stepper(s) = b {
                minus = matches!(s.minus, Offered::Refused(FlowPress::Own(_), _));
            }
        }
    });
    minus
}

/// Invariant: With a GPG key made and one of its two sticks written, no press on Sticks and vaults takes the other stick out of the plan: Sticks − is refused and says why, and the vault is not taken off that stick, so the backup still waits for its second copy.
/// Regression: The card's edits asked only that the key stay in a vault, so Sticks − dropped the stick not yet written, and the backup read as written to every place with one copy of the key.
/// Owner: app
#[test]
fn a_made_key_is_never_left_one_stick() {
    let v = TestView::device();
    let mut kept = at_write(2, BYTES, &[None, None]);
    kept.subject = Some(Subject {
        id: Text::of("AB12"),
        name: Text::of("Test"),
    });
    kept.slots[0].written = Some(Written {
        stick: Text::of("s1"),
        label: Text::of("PLACE1"),
        serial: Some(7),
        time: None,
        files: vec![(Text::of(VAULT), sha(BYTES))],
    });
    let mut carried = Carried::empty();
    StepFlow::carry(&mut kept, &mut carried);
    let (mut f, _) = <BackupFlow as Feature>::start(&mut carried, &v.ctx());

    let _ = send(&mut f, &v, FlowMsg::Own(Own::ChangePlan));
    for press in [
        vec![Own::Sticks(false)],
        vec![Own::Chip(0, Some(1)), Own::TakeOff(1, 0)],
    ] {
        for m in press {
            let _ = send(&mut f, &v, FlowMsg::Own(m));
        }
        let backup = f.inner().key_backup(Kind::Gpg, &[0xab, 0x12]);
        let backup = backup.expect("the key's backup");
        assert!(!backup.all, "the second copy is still asked for");
        assert_eq!((backup.written, backup.places), (1, 2));
    }
    assert!(refused(f.inner(), &v.ctx().view), "Sticks − says why");
}

/// Invariant: Before a GPG key is made, no card goes on with a plan of one stick, also where the plan was changed from a later card and that card opened again in Your choices.
/// Regression: Only the plan's own Continue counted the sticks, so with the count lowered from Bring in the sticks and that card opened again its Continue went on, and the key was made for one copy.
/// Owner: app
#[test]
fn no_card_goes_on_to_make_a_key_for_one_stick() {
    let v = TestView::device();
    let (mut f, _) = <BackupFlow as Feature>::start(&mut Carried::empty(), &v.ctx());
    let _ = send(&mut f, &v, FlowMsg::Forward);
    for k in 0..2 {
        let _ = send(&mut f, &v, FlowMsg::Own(Own::AskLater(k)));
        let _ = send(&mut f, &v, FlowMsg::Own(Own::PutOff));
    }
    let _ = send(&mut f, &v, FlowMsg::Own(Own::ChangePlan));
    let _ = send(&mut f, &v, FlowMsg::Own(Own::Sticks(false)));
    let _ = send(&mut f, &v, FlowMsg::Open(Step::Sticks));
    assert_eq!(f.inner().at(), Step::Sticks);
    let _ = send(&mut f, &v, FlowMsg::Forward);
    assert_eq!(f.inner().at(), Step::Sticks, "one stick is too few");
    // With the second stick back in the plan, and put off, the same press goes on.
    let _ = send(&mut f, &v, FlowMsg::Own(Own::ChangePlan));
    let _ = send(&mut f, &v, FlowMsg::Own(Own::Sticks(true)));
    let _ = send(&mut f, &v, FlowMsg::Open(Step::Sticks));
    let _ = send(&mut f, &v, FlowMsg::Own(Own::AskLater(1)));
    let _ = send(&mut f, &v, FlowMsg::Own(Own::PutOff));
    let _ = send(&mut f, &v, FlowMsg::Forward);
    assert_eq!(f.inner().at(), Step::Vaults);
}

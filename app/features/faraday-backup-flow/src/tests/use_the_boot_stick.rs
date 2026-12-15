//! **Use the boot stick** (`docs/STICK-SETUP.md` §3.3): one waiting stick of new vaults is the
//! boot stick's data partition, written and checked at the write step.

use faraday_app_test::{TestView, with_show};
use faraday_kernel::StepFlow;
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_present::{FlowPress, ShowFlow};

use super::stick_fixture::{BYTES, Fixture, VAULT, at_write, desk, forward};
use crate::kind::{Kind, Step};
use crate::{BackupFlow, Own, Press};

/// A view whose listed sticks are the boot stick's data partition.
fn with_boot(stick: &mut Fixture) -> TestView {
    let mut info = stick.info();
    info.boot = true;
    TestView::device()
        .with_outbox_vault(VAULT)
        .with_sticks(vec![info])
}

/// Invariant: With the boot stick in, a waiting stick of new vaults takes **Use the boot stick**: it reads Boot stick and is Stick 1, the others count on from 2, and no second stick takes it; without the boot stick in it is not drawn and its press changes nothing.
/// Regression: The boot stick could not be chosen, so a backup always needed one stick more than the person had; or two sticks were both the boot stick.
/// Owner: app
#[test]
fn one_waiting_stick_takes_the_boot_stick() {
    let mut boot = Fixture::fat("b1", "DATA", &[]);
    let v = with_boot(&mut boot);
    let cx = v.ctx();
    let mut f = BackupFlow::new(Kind::Gpg);
    f.step = Step::Sticks;
    let drawn = |f: &BackupFlow, view: &faraday_kernel::View<'_>| {
        let mut out = Vec::new();
        with_show(|show| {
            for b in f.card(view, show).0 {
                if let Block::Buttons(bs) = b {
                    out.extend(bs.into_iter().filter_map(|b| match b.offered {
                        Offered::Yes(FlowPress::Own(p @ Press::UseBoot(_))) => Some(p),
                        _ => None,
                    }));
                }
            }
        });
        out
    };
    assert_eq!(drawn(&f, &cx.view), vec![Press::UseBoot(0)]);
    let _ = f.own(Own::UseBoot(0), &cx);
    assert!(f.slots[0].boot);
    assert_eq!((f.stick_number(0), f.stick_number(1)), (1, 2));
    assert_eq!(f.own_sticks(), 1);
    // A second stick does not take it too.
    let _ = f.own(Own::UseBoot(1), &cx);
    assert!(!f.slots[1].boot);
    assert!(drawn(&f, &cx.view).is_empty());
    // Without the boot stick in, nothing is offered and the press does nothing.
    let plain = TestView::device();
    let pcx = plain.ctx();
    let mut g = BackupFlow::new(Kind::Gpg);
    g.step = Step::Sticks;
    assert!(drawn(&g, &pcx.view).is_empty());
    let _ = g.own(Own::UseBoot(0), &pcx);
    assert!(!g.slots[0].boot);
}

/// Invariant: At Write the stick chosen for the boot stick is written to the boot stick's data partition and checked, and nothing waits for the boot stick to be pulled; a stick not chosen for it never reads the boot stick.
/// Regression: The boot stick's choice was dropped at the write, so the stick chosen for it waited for a stick put in that the person never had.
/// Owner: app
#[test]
fn the_write_reads_the_boot_stick_for_its_slot() {
    let mut boot = Fixture::fat("b1", "DATA", &[]);
    let v = with_boot(&mut boot);
    let cx = v.ctx();
    let mut f = at_write(2, BYTES, &[None, None]);
    f.plan.vaults[0].existing = false;
    f.slots[0].boot = true;
    let mut d = desk(boot);
    d.notice(&mut f, &cx);
    let r = f.live.reading.as_ref().expect("the boot stick is read");
    assert_eq!((r.slot, r.boot), (0, true));
    // **This is Boot stick**: its write begins.
    assert!(forward(&mut d, &mut f, &cx));
    assert!(
        f.slots[0].written.is_some(),
        "the boot stick's slot is written"
    );
    assert!(f.slots[0].bound.as_ref().is_some_and(|b| b.boot));
    assert_eq!(d.stick.file(VAULT).as_deref(), Some(BYTES));
    assert!(f.slots[1].written.is_none());
    // The boot stick stays in: nothing waits for it to be pulled.
    assert!(f.live.reading.is_none());
    // A flow whose stick was not chosen for it leaves the boot stick alone.
    let mut other = Fixture::fat("b1", "DATA", &[]);
    let w = with_boot(&mut other);
    let wcx = w.ctx();
    let mut g = at_write(2, BYTES, &[None, None]);
    let mut e = desk(other);
    e.notice(&mut g, &wcx);
    assert!(g.live.reading.is_none());
}

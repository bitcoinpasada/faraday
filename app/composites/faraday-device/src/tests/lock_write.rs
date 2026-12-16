//! Finish's Lock and write through the composite: the visit keeps the write and Power asks the
//! lock, and a Lock sheet put away gives the write up.

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::shared::session::{Change, Done as SessionDone};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{Carried, Ctx, Feature, Holds, Loss, Losses, Route};
use faraday_port::bytes::Bytes;
use faraday_stick_visit::{WRITE_WAITING, WriteWait};
use faraday_text::Text;

use crate::{Device, Msg, State};

/// As the composite's `settle`, every file a message asks of the session given as `bytes`.
fn settle(state: &mut State, msg: Msg, cx: &Ctx<'_>) {
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = seen(Device::update(state, msg, cx));
        waiting.extend(fx.thens);
        for change in fx.changes {
            let (what, reply) = changed(change);
            assert!(matches!(what, AnyChange::Session(Change::TakeFile(_))));
            let bytes = Bytes::new(b"bytes".to_vec());
            waiting.push(reply(Done::Session(SessionDone::TakeFile(Ok(bytes)))).0);
        }
    }
}

/// Invariant: Lock and write over something a lock loses brings up the Lock sheet with the write kept, for the next lock to carry; Cancel there gives the write up, and so does Not now on the sheet of a stick put in over it.
/// Regression: The Lock sheet is Power's and the write is the visit's, so a cancelled Lock and write was carried by a later lock.
/// Owner: app
#[test]
fn a_lock_sheet_cancelled_gives_up_the_spends_write() {
    use faraday_power::{Msg as P, Press, Which};
    let view = TestView::device()
        .with_outbox_named("pay-final.txn")
        .with_holds(Holds {
            asks_first: Losses::one(Loss::new("test.loss", |s| s.flow_loss_key_nowhere)),
            ..Holds::NONE
        });
    let cx = view.ctx();
    let kept = |then: &[fn() -> Msg]| {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        let names = vec![Text::of("pay-final.txn")];
        let from = Some(Text::of("id:a"));
        let out = faraday_signing_area::Out::LockWrite(names, from);
        let Route::To(msg) = crate::update::signing_out(out) else {
            panic!("the out is a message of the device's");
        };
        settle(&mut state, msg, &cx);
        assert!(matches!(state.power().sheet(), Some(Which::LockAsk)));
        for msg in then {
            settle(&mut state, msg(), &cx);
        }
        let mut into = Carried::empty();
        Device::carry(&mut state, &mut into);
        into.take::<WriteWait>(WRITE_WAITING)
    };
    let away = || Msg::Power(P::Press(Press::Away));
    let stick = || Msg::StickWaits;
    assert!(kept(&[]).is_some_and(|w| w.spend && w.stick.as_deref() == Some("id:a")));
    assert!(kept(&[away]).is_none());
    assert!(
        kept(&[stick]).is_some(),
        "the stick's own sheet locks and writes"
    );
    assert!(kept(&[stick, away]).is_none());
    assert!(kept(&[stick, || Msg::StickPulled]).is_none());
}

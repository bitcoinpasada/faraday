//! The vault composite's answers to the changes it is given.

use faraday_app_test::{TestView, seen};
use faraday_kernel::vaults::{self, Change, Close, Put};
use faraday_kernel::{AnyChange, ChangeId, Done, Feature};
use faraday_vault::Record;

use crate::{Msg, State, Vaults};

fn start(view: &TestView) -> State {
    let mut carried = faraday_kernel::Carried::empty();
    Vaults::start(&mut carried, &view.ctx()).0
}

/// Invariant: the runtime's Close at a lock is answered at once with Done, whatever Create holds, so a lock runs to its end.
/// Regression: a lock waited at the seal for a vault owner that never answered, and the session's keys stayed.
/// Owner: app
#[test]
fn a_close_is_answered_at_once_with_a_form_open() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = start(&view);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::List(faraday_vault_list::Msg::Press(
            faraday_vault_list::Press::Create,
        )),
        &cx,
    ));
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Close(Close { seal: true })),
        ),
        &cx,
    ));
    assert_eq!(fx.dones.len(), 1);
    assert!(matches!(
        fx.dones[0].1,
        Done::Vaults(vaults::Done::Close(()))
    ));
}

/// Invariant: a record put with no vault open is answered once, refused as no vault.
/// Regression: a Put got no answer and the secrets flow waited for it forever.
/// Owner: app
#[test]
fn a_put_with_no_vault_open_is_refused_once() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = start(&view);
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Put(Put {
                vault: None,
                record: Record::new(0),
            })),
        ),
        &cx,
    ));
    assert_eq!(fx.dones.len(), 1);
    assert!(matches!(
        fx.dones[0].1,
        Done::Vaults(vaults::Done::Put(Err(vaults::PutRefusal::NoVault)))
    ));
}

//! A backup flow's **Create {vault}** (`docs/BACKUP-FLOW.md` §15.8): Make a new vault opens for a
//! vault of the plan, and the flow is told once which vault was made, or that none was.

use std::collections::VecDeque;

use faraday_app_test::{TestView, seen};
use faraday_kernel::vaults::{self, Change, FlowCreate, FlowCreated};
use faraday_kernel::{AnyChange, ChangeId, Done, Feature, FileId, Notice};
use faraday_present::FlowPress;
use faraday_text::Text;

use crate::tests::start;
use crate::{Msg, Out, State, Vaults};

fn asked(n: u32) -> Msg {
    let ask = FlowCreate {
        name: Text::of("Vault 2"),
    };
    Msg::Given(
        ChangeId { generation: 0, n },
        AnyChange::Vaults(Change::FlowCreate(ask)),
    )
}

fn made() -> Msg {
    Msg::Made(Box::new(faraday_vault_list::Made {
        name: Text::of("Vault 2.kdbx"),
        file: FileId::minted(1),
        id: [0xab; 16],
        sha: [5; 32],
        parts: None,
    }))
}

/// What the flow was answered, by the change's number, and how often its page was asked back.
type Told = (Vec<(u32, Option<FlowCreated>)>, usize);

fn told(state: &mut State, view: &TestView, msg: Msg) -> Told {
    let mut queue = VecDeque::from([msg]);
    let (mut answers, mut back) = (Vec::new(), 0);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, &view.ctx()));
        answers.extend(fx.dones.into_iter().filter_map(|(at, done)| match done {
            Done::Vaults(vaults::Done::FlowCreate(made)) => Some((at.n, made)),
            _ => None,
        }));
        back += fx
            .outs
            .iter()
            .filter(|o| matches!(o, Out::UnlockLeft))
            .count();
        queue.extend(fx.thens);
    }
    (answers, back)
}

/// Invariant: The vault a backup's plan asked for is told to the flow by its identifier and file once it is made, and its one unlock left goes back to the flow's page.
/// Regression: A backup's plan could take a new vault and nothing could make it, so the backup stood at its Vaults card for good.
/// Owner: app
#[test]
fn the_flow_is_told_the_vault_made_for_its_plan() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    assert!(told(&mut state, &view, asked(1)) == (vec![], 0));
    assert!(state.list.inner().form().is_some());
    let vault = FlowCreated {
        id: *b"abababababababababababababababab",
        file: Text::of("Vault 2.kdbx"),
    };
    assert!(told(&mut state, &view, made()) == (vec![(1, Some(vault))], 0));
    assert!(state.unlock.picked().is_some(), "to be unlocked once");
    let back = crate::Press::Unlock(faraday_vault_unlock::Press::Back).into();
    assert!(told(&mut state, &view, back) == (vec![], 1));
}

/// Invariant: A flow whose new vault is not made is told so once, whether the form or the vault pages were left, and a vault made after that is not its own.
/// Regression: The flow waited for a vault no one was making, or took a vault made later for something else into its plan.
/// Owner: app
#[test]
fn the_flow_is_told_where_no_vault_was_made() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let _ = told(&mut state, &view, asked(1));
    let cancel = Msg::List(faraday_vault_list::Press::Flow(FlowPress::Cancel).into());
    assert!(told(&mut state, &view, cancel) == (vec![(1, None)], 1));
    assert!(told(&mut state, &view, made()).0.is_empty());

    let mut state = start(&view);
    let _ = told(&mut state, &view, asked(2));
    let fx = seen(Vaults::notice(&mut state, &Notice::Left, &view.ctx()));
    assert!(matches!(
        fx.dones.as_slice(),
        [(at, Done::Vaults(vaults::Done::FlowCreate(None)))] if at.n == 2
    ));
    assert!(told(&mut state, &view, made()).0.is_empty());
}

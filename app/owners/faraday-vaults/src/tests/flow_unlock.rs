//! A backup flow's **Unlock {vault}** (`docs/BACKUP-FLOW.md` §4.3): the vault file the flow
//! names, unlocked and answered once, by the change's id and for its file.

use std::collections::VecDeque;

use faraday_app_test::{TestView, seen, work};
use faraday_kernel::feature::UnlockAnswer;
use faraday_kernel::vaults::{self, Change, FlowUnlock};
use faraday_kernel::{AnyChange, ChangeId, Done, Feature, FileId, Route};
use faraday_keys::vault::VaultId;
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::tests::{made_file_of, start};
use crate::update::unlock_out;
use crate::{Msg, State, Vaults};

fn id(n: u32) -> ChangeId {
    ChangeId { generation: 0, n }
}

fn asked(n: u32, file: u32, passphrase: &str) -> Msg {
    Msg::Given(
        id(n),
        AnyChange::Vaults(Change::FlowUnlock(FlowUnlock {
            file: FileId::minted(file),
            name: Text::of("a-2.kdbx"),
            passphrase: SecretText::of(passphrase),
            known: None,
            others: Vec::new(),
        })),
    )
}

fn not_opened(file: u32, why: UnlockAnswer) -> Msg {
    let Route::To(msg) = unlock_out(faraday_vault_unlock::Out::NotOpened(
        FileId::minted(file),
        why,
    )) else {
        panic!("Unlock's refusal reaches the owner's message")
    };
    msg
}

/// The unlock under way given what it asks for, in order, as the computer and Files answer: what
/// is free, the vault file's bytes (a vault whose passphrase is "abc"), and what is free again
/// with the bytes held; its job then runs. The flow's answers these give.
fn runs(state: &mut State, view: &TestView) -> Vec<(ChangeId, Result<VaultId, UnlockAnswer>)> {
    let free = Msg::Unlock(faraday_vault_unlock::Msg::Checked(Some(4096)));
    let bytes = Msg::Unlock(faraday_vault_unlock::Msg::Vault(Ok(Bytes::new(
        made_file_of(1),
    ))));
    let room = Msg::Unlock(faraday_vault_unlock::Msg::Room(Some(4096)));
    [free, bytes, room]
        .into_iter()
        .flat_map(|m| answers(state, view, m))
        .collect()
}

/// The flow's answers that `msg` and what it queued give, by change; a job started runs inline.
fn answers(
    state: &mut State,
    view: &TestView,
    msg: Msg,
) -> Vec<(ChangeId, Result<VaultId, UnlockAnswer>)> {
    let mut found = Vec::new();
    let mut queue = VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, &view.ctx()));
        for (at, done) in fx.dones {
            if let Done::Vaults(vaults::Done::FlowUnlock(answer)) = done {
                found.push((at, answer));
            }
        }
        queue.extend(fx.thens);
        queue.extend(fx.jobs.into_iter().map(|job| work(job).1));
    }
    found
}

/// Invariant: the unlock a backup flow asked for is answered once, by its change and for its file: a wrong passphrase says wrong, an opened vault names the vault, a second ask while an unlock is under way ends both, and a vault already open from the file is named at once.
/// Regression: the backup flow's Vaults card had no way to unlock the vault it names, so its Continue waited for good.
/// Owner: app
#[test]
fn the_flow_unlock_is_answered_once_by_its_change_and_file() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    assert!(answers(&mut state, &view, asked(1, 1, "xyz")).is_empty());
    // Another file's refusal is not the answer.
    assert!(answers(&mut state, &view, not_opened(2, UnlockAnswer::Wrong)).is_empty());
    let got = runs(&mut state, &view);
    assert!(matches!(got.as_slice(), [(at, Err(UnlockAnswer::Wrong))] if *at == id(1)));
    // Answered once: the same refusal again says nothing.
    assert!(answers(&mut state, &view, not_opened(1, UnlockAnswer::Wrong)).is_empty());
    // A second ask while the first one's unlock is under way ends both: one unlock runs at a
    // time, and the flow asks again.
    assert!(answers(&mut state, &view, asked(2, 3, "xyz")).is_empty());
    let got = answers(&mut state, &view, asked(3, 4, "abc"));
    assert!(
        matches!(got.as_slice(), [(a, Err(UnlockAnswer::Ended)), (b, Err(UnlockAnswer::Ended))]
            if *a == id(2) && *b == id(3))
    );
    // The unlock under way ends with nothing left to answer; asked again, the vault opens from
    // the file asked for: named, for the ask out.
    assert!(runs(&mut state, &view).is_empty());
    assert!(answers(&mut state, &view, asked(5, 4, "abc")).is_empty());
    let got = runs(&mut state, &view);
    let open = state.open.each().last().map(|o| o.id);
    assert!(open.is_some());
    assert!(matches!(got.as_slice(), [(at, Ok(v))] if *at == id(5) && Some(*v) == open));
    // Asked again for the same file: the vault open from it is named at once.
    let got = answers(&mut state, &view, asked(4, 4, "abc"));
    assert!(matches!(got.as_slice(), [(at, Ok(v))] if *at == id(4) && Some(*v) == open));
}

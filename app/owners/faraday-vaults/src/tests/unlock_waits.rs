//! Unlock opened for an item that waits for its vault: **Cancel** beside **Unlock** goes back to
//! the item (`docs/VAULT.md` §4, F280).

use faraday_app_test::{TestView, seen};
use faraday_kernel::session::FileKind;
use faraday_kernel::{Feature, FileId};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};
use faraday_vault_contents::Press as C;
use faraday_vault_unlock::Press as U;

use super::{opened_of, start};
use crate::summaries::Summary;
use crate::{Model, Msg, Press, State, Vaults};

fn drive(state: &mut State, msg: Msg, view: &TestView) {
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        queue.extend(seen(Vaults::update(state, m, &view.ctx())).thens);
    }
}

/// The presses of the buttons drawn on Unlock; none where another page is shown.
fn unlocks(state: &State, view: &TestView) -> Vec<U> {
    view.showing(|v, s| {
        let Model::Unlock(page) = <Vaults as faraday_present::Present>::present(state, v, s) else {
            return Vec::new();
        };
        let buttons = page.0.0.into_iter().filter_map(|b| match b {
            Block::Buttons(all) => Some(all),
            _ => None,
        });
        buttons
            .flatten()
            .filter_map(|b| match b.offered {
                Offered::Yes(p) => Some(p),
                _ => None,
            })
            .collect()
    })
}

/// Invariant: Unlock opened by an item that waits for its vault (Copy to a locked vault) offers Cancel beside Unlock, and Cancel goes back to the item; Unlock opened from the list has no Cancel.
/// Regression: the Unlock a flow waits on had no way back to the flow on its page (main 7c001ec3c).
/// Owner: app
#[test]
fn an_unlock_an_item_waits_on_has_a_cancel_that_returns_to_the_item() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("b.kdbx", FileKind::Vault);
    let mut state = start(&view);
    let opened = Box::new(opened_of("a.kdbx", 7, 1));
    drive(&mut state, Msg::Opened(opened), &view);
    let id = state.open.each()[0].id;
    let mail = Record::new(kind::ENTRY).with(field::TITLE, b"Mail");
    let mail = state.open.store.insert(id, mail).expect("kept");
    state.summaries.merge(Summary {
        file: Text::of("b.kdbx"),
        id: [b'b'; 32],
        name: Text::of("Vault B"),
        entries: 1,
        copies: vec![faraday_crypto::sha256(b"vault b")],
        parents: Vec::new(),
        seen: None,
        wallets: Vec::new(),
        contents: Default::default(),
        contents_file: None,
    });
    // The file's bytes are a copy of the vault seen before: that is what finds it.
    let file = view.ctx().view.session.inbox()[0].id;
    let bytes = faraday_port::bytes::Bytes::new(b"vault b".to_vec());
    drive(&mut state, Msg::FileHashed(file, Ok(bytes)), &view);
    drive(
        &mut state,
        Msg::Contents(faraday_vault_contents::Msg::Refresh),
        &view,
    );
    for p in [C::Kind(2), C::Item(mail), C::CopyTo, C::CopyPick(0)] {
        drive(&mut state, Press::Contents(p).into(), &view);
    }
    assert!(state.unlock.picked().is_some(), "Unlock is up");
    assert!(unlocks(&state, &view) == [U::Unlock, U::Back]);

    drive(&mut state, Press::Unlock(U::Back).into(), &view);
    view.showing(|v, s| {
        assert!(matches!(
            <Vaults as faraday_present::Present>::present(&state, v, s),
            Model::Contents(_)
        ));
    });
    assert!(state.contents.is_up() && !faraday_vault_contents::item_waits(&state.contents));

    drive(
        &mut state,
        Msg::OpenFile(FileId::minted(100), Text::of("b.kdbx")),
        &view,
    );
    assert!(unlocks(&state, &view) == [U::Unlock]);
}

//! The vault owner answers the unlock the Files area's import asked for, by its ticket.

use faraday_app_test::{TestView, seen};
use faraday_kernel::feature::{UnlockAnswer, UnlockText};
use faraday_kernel::{FileId, Ticket, Top, Waiting};
use faraday_text::Text;

use crate::tests::{opened_of, start};
use crate::update::unlock_out;
use crate::{Msg, State, Vaults};
use faraday_kernel::{Feature, Route};

fn ask(state: &mut State, view: &TestView, ticket: Ticket, file: u32) -> Vec<Top> {
    seen(Vaults::update(
        state,
        Msg::UnlockAsked(
            ticket,
            FileId::minted(file),
            Text::of("a-2.kdbx"),
            UnlockText::of("abc"),
        ),
        &view.ctx(),
    ))
    .outs
}

/// What reaching the vault owner's `Out` for `msg` and what it queued answers, as tickets.
fn answers(state: &mut State, view: &TestView, msg: Msg) -> Vec<(Ticket, UnlockAnswer)> {
    let mut found = Vec::new();
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, &view.ctx()));
        for out in fx.outs {
            if let Top::UnlockAnswered(t, a) = out {
                found.push((t, a));
            }
        }
        queue.extend(fx.thens);
    }
    found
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

/// Invariant: the unlock the import asked for is answered once, by its ticket and for its file: a wrong passphrase says wrong, an opened vault says opened, and an answer of another file, a later answer, a replaced ask or an ask ended by a lock says nothing.
/// Regression: The import was never told how its unlock ended, or a late or other file's answer reached the Files area as the answer of the ask out.
/// Owner: app
#[test]
fn the_import_unlock_is_answered_once_by_its_ticket_and_file() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let ticket = Waiting::default().begin();
    assert!(ask(&mut state, &view, ticket, 1).is_empty());
    // Another file's refusal is not the answer.
    assert!(answers(&mut state, &view, not_opened(2, UnlockAnswer::Wrong)).is_empty());
    let got = answers(&mut state, &view, not_opened(1, UnlockAnswer::Wrong));
    assert!(matches!(got.as_slice(), [(t, UnlockAnswer::Wrong)] if *t == ticket));
    // Answered once: the same refusal again says nothing.
    assert!(answers(&mut state, &view, not_opened(1, UnlockAnswer::Wrong)).is_empty());
    // The vault opens: said opened, for the file it was opened from.
    let mut other = Waiting::default();
    let _ = other.begin();
    let second = other.begin();
    let _ = ask(&mut state, &view, second, 3);
    let opened = Msg::Opened(Box::new(opened_of("a-2.kdbx", 1, 3)));
    let got = answers(&mut state, &view, opened);
    assert!(matches!(got.as_slice(), [(t, UnlockAnswer::Opened)] if *t == second));
    // A second ask replaces the first: only the second is answered.
    let _ = ask(&mut state, &view, ticket, 4);
    let _ = ask(&mut state, &view, second, 5);
    assert!(answers(&mut state, &view, not_opened(4, UnlockAnswer::Wrong)).is_empty());
    let got = answers(&mut state, &view, not_opened(5, UnlockAnswer::Wrong));
    assert!(matches!(got.as_slice(), [(t, _)] if *t == second));
    // A lock ends the ask out.
    let _ = ask(&mut state, &view, ticket, 6);
    faraday_kernel::AtLock::at_lock(&mut state);
    assert!(answers(&mut state, &view, not_opened(6, UnlockAnswer::Wrong)).is_empty());
}

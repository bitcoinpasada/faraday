//! What a vault file on a stick is told by the vault owner's lines: the copies a stick file's
//! rename sends the disk process, and the other vault the name-taken sheet names.

use faraday_app_test::{TestView, asked};
use faraday_kernel::session::FileKind;
use faraday_port::storage::{Sha256, StorageAnswer, StorageAsk, Written};
use faraday_port::{Answer, Ask as PortAsk};
use faraday_text::Text;

use super::{Knows, answered, facts, id, run, sha, stick, vault_bytes};
use crate::{Msg, Press, State};

/// The copies a rename of `note.txt` to `memo.txt` on stick `a` sends the disk process.
fn rename_copies(view: &TestView) -> Vec<Vec<Sha256>> {
    let mut state = State::new(None);
    let _ = facts(&mut state, view);
    let _ = run(
        &mut state,
        view,
        Msg::Press(Press::Menu(0, Text::of("note.txt"))),
    );
    let _ = run(&mut state, view, Msg::Press(Press::Rename));
    for k in [faraday_port::event::Key::Backspace; 4] {
        let _ = run(&mut state, view, Msg::Key(k));
    }
    for c in "memo".chars() {
        let _ = run(
            &mut state,
            view,
            Msg::Key(faraday_port::event::Key::Char(c)),
        );
    }
    let sent = run(&mut state, view, Msg::Press(Press::RenameGo));
    sent.asks
        .into_iter()
        .find_map(|a| match asked(a).0 {
            PortAsk::Storage(StorageAsk::Rename { vaults, .. }) => Some(vaults),
            _ => None,
        })
        .expect("a rename asked of the disk process")
}

/// Invariant: A stick file's Rename sends the disk process the copies of each vault this session has seen, so a vault renamed onto another copy of itself is answered as the same vault; with no vault seen it sends none.
/// Regression: A rename sent the disk process no copies of the open vaults, so a rename onto another copy of the same vault was answered as a name taken (`main`'s `vault_copy_lists`).
/// Owner: app
#[test]
fn a_stick_files_rename_sends_the_copies_of_the_vaults_seen() {
    let plain = TestView::device().with_sticks(vec![stick("a", false, &[("note.txt", 4)])]);
    assert!(rename_copies(&plain).is_empty());
    let seen = TestView::device()
        .with_sticks(vec![stick("a", false, &[("note.txt", 4)])])
        .with_vaults(Box::new(Knows::of(&[vault_bytes(1), vault_bytes(2)])));
    assert_eq!(
        rename_copies(&seen),
        vec![vec![sha(&vault_bytes(1)), sha(&vault_bytes(2))]]
    );
}

/// Writes the Inbox vault `v.kdbx` over a stick holding a file of that name, whose bytes hash as
/// `on_stick`, and the text the name-taken sheet then says.
fn name_taken_says(vaults: Knows, on_stick: Sha256) -> Vec<String> {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[("v.kdbx", 9)])])
        .with_inbox_file("v.kdbx", FileKind::Vault)
        .with_vaults(Box::new(vaults));
    let mut state = State::new(None);
    state.from_inbox.push(Text::of("v.kdbx"));
    let mut pressed = run(&mut state, &view, Msg::Press(Press::Write));
    let take = answered(pressed.changes.remove(0), &vault_bytes(1));
    let mut then = run(&mut state, &view, take);
    let (_, reply) = asked(then.asks.remove(0));
    let taken = reply(Answer::Storage(StorageAnswer::Written(Ok(
        Written::NameTaken {
            on_stick: Text::of("v.kdbx"),
            sha: on_stick,
        },
    ))))
    .0;
    let _ = run(&mut state, &view, taken);
    assert_eq!(state.names.front().map(|t| t.stick.clone()), Some(id("a")));
    view.showing(|v, show| {
        let (_, dialog) = crate::sheet(&state, v, show).expect("the name-taken sheet");
        faraday_app_test::texts_of((1400, 3000), |ui| {
            faraday_organisms::sheet::dialog(&dialog, ui, (0.0, 1400.0, 3000.0));
        })
    })
}

/// Invariant: The name-taken sheet names the other vault the file on the stick is where this session has seen both it and the bytes sent as copies of two different vaults, and says it cannot tell otherwise (the file never seen, or of the same vault).
/// Regression: The sheet always said Faraday could not tell which vault the file was, where `main` named the other vault the session knew it as.
/// Owner: app
#[test]
fn the_name_taken_sheet_names_another_vault_the_session_knows() {
    let other = Sha256([7; 32]);
    let mut knows = Knows::of(&[vault_bytes(1)]);
    knows.elsewhere.push(other.0);
    let said = name_taken_says(knows, other);
    let en = &faraday_strings::EN;
    let named = faraday_text::Text::fill(en.vault_taken_other, &[&"Other"]);
    assert!(said.join(" ").contains(named.as_str()), "{said:?}");

    let said = name_taken_says(Knows::of(&[vault_bytes(1)]), Sha256([8; 32]));
    assert!(said.join(" ").contains(en.vault_taken_unknown), "{said:?}");
    // The file on the stick is another copy of the very vault written: nothing is said of another.
    let said = name_taken_says(Knows::of(&[vault_bytes(1)]), sha(&vault_bytes(1)));
    assert!(said.join(" ").contains(en.vault_taken_unknown), "{said:?}");
}

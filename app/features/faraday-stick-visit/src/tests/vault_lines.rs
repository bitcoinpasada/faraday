//! What a vault file on a stick is told by the vault owner's lines: the copies a stick file's
//! rename sends the disk process, and the other vault the name-taken sheet names.

use faraday_app_test::{Seen, TestView, asked, changed};
use faraday_kernel::session::FileKind;
use faraday_kernel::{AnyChange, vaults};
use faraday_port::storage::{Sha256, StorageAnswer, StorageAsk, Written};
use faraday_port::{Answer, Ask as PortAsk};
use faraday_text::Text;

use super::{
    Knows, answered, facts, id, press_on, read_answered, run, sha, stick, vault_bytes,
    write_answered,
};
use crate::{Msg, Out, Press, State};

/// The copies a rename of `note.txt` to `memo.txt` on stick `a` sends the disk process.
fn rename_copies(view: &TestView) -> Vec<Vec<Sha256>> {
    let mut state = State::new(None);
    let _ = facts(&mut state, view);
    let _ = run(
        &mut state,
        view,
        Msg::Press(Press::Menu(id("a"), 0, Text::of("note.txt"))),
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
/// `on_stick` (none: it could not be read), and the text the name-taken sheet then says.
fn name_taken_says(vaults: Knows, on_stick: Option<Sha256>) -> Vec<String> {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[("v.kdbx", 9)])])
        .with_inbox_file("v.kdbx", FileKind::Vault)
        .with_vaults(Box::new(vaults));
    let mut state = State::new(None);
    state.from_inbox.push(Text::of("v.kdbx"));
    let mut pressed = press_on(&mut state, &view, Press::Write);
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

/// Invariant: The name-taken sheet names the other vault the file on the stick is where this session has seen both it and the bytes sent as copies of two different vaults, and names none otherwise (the file never seen, or of the same vault).
/// Regression: The sheet always said Faraday could not tell which vault the file was, where `main` named the other vault the session knew it as.
/// Owner: app
#[test]
fn the_name_taken_sheet_names_another_vault_the_session_knows() {
    let other = Sha256([7; 32]);
    let mut knows = Knows::of(&[vault_bytes(1)]);
    knows.elsewhere.push(other.0);
    let named = |said: Vec<String>| {
        said.iter()
            .any(|t| t.contains("Other") || t.contains("Mine"))
    };
    assert!(named(name_taken_says(knows, Some(other))));
    // A file never seen, then another copy of the very vault written.
    for on_stick in [Sha256([8; 32]), sha(&vault_bytes(1))] {
        let mut knows = Knows::of(&[vault_bytes(1)]);
        knows.elsewhere.push(other.0);
        assert!(!named(name_taken_says(knows, Some(on_stick))));
    }
}

/// Invariant: The vault owner is told that a stick, by its label, holds a vault's very bytes once they are written there or read from there, so an open vault of them reads as current on that stick; it is told nothing of a file that is no vault.
/// Regression: A vault written or read was not told, so the Power sheet said of a vault just written that no stick held it as it is now.
/// Owner: app
#[test]
fn a_vault_written_or_read_is_told_to_the_vault_owner() {
    let told = |s: Seen<Msg, Out>| -> Vec<(Text, [u8; 32])> {
        s.changes
            .into_iter()
            .filter_map(|c| match changed(c).0 {
                AnyChange::Vaults(vaults::Change::OnStick(on)) => Some((on.label, on.sha)),
                _ => None,
            })
            .collect()
    };
    for (bytes, vault) in [(vault_bytes(1), true), (b"plain".to_vec(), false)] {
        let mut on = stick("a", false, &[("v.kdbx", 9)]);
        on.label = Text::of("BACKUP");
        let view = TestView::device().with_sticks(vec![on]);
        let mut state = State::new(None);
        let _ = facts(&mut state, &view);
        let mut pressed = press_on(&mut state, &view, Press::Copy);
        let read = read_answered(pressed.asks.remove(0), &bytes);
        let read = told(run(&mut state, &view, read));

        let mut on = stick("a", false, &[]);
        on.label = Text::of("BACKUP");
        let view = TestView::device()
            .with_sticks(vec![on])
            .with_outbox_named("v.kdbx");
        let mut state = State::new(None);
        let _ = facts(&mut state, &view);
        let mut pressed = press_on(&mut state, &view, Press::Write);
        let take = answered(pressed.changes.remove(0), &bytes);
        let mut then = run(&mut state, &view, take);
        let wrote = write_answered(then.asks.remove(0));
        let written = told(run(&mut state, &view, wrote));

        let want = vault.then(|| (Text::of("BACKUP"), sha(&bytes).0));
        assert_eq!(read, Vec::from_iter(want.clone()));
        assert_eq!(written, Vec::from_iter(want));
    }
}

/// Invariant: A vault's write refused for a file the stick could not read asks under its name all the same: the sheet says the file could not be read and stays as it is, and offers a free name and no overwrite.
/// Regression: The write came back as a file too large for the stick, so nothing said that another file had the name, and nothing offered to write beside it.
/// Owner: app
#[test]
fn a_taken_name_whose_file_cannot_be_read_is_asked_and_never_overwritten() {
    let s = &faraday_strings::EN;
    let says = name_taken_says(Knows::of(&[vault_bytes(1)]), None);
    // A sentence is drawn over as many lines as it needs.
    let says = says.join(" ");
    let has = |text: &str| says.contains(text);
    assert!(has(s.vault_taken_unreadable) && !has(s.vault_taken_unknown));
    assert!(has(&s.vault_taken_beside.replace("{}", "v-2.kdbx")));
    assert!(!has(&s.vault_taken_overwrite.replace("{}", "v.kdbx")));
}

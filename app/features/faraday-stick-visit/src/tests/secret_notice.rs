//! The notice of the secret files left on a stick after the visit's own Write and Import: each
//! secret the visit wrote there, or copied in from there, is named on the stick's card, by the
//! name the stick keeps it under.

use faraday_app_test::TestView;
use faraday_kernel::FileId;
use faraday_kernel::session::FileKind;
use faraday_present::Present as _;
use faraday_text::Text;

use super::{answered, facts, put_answered, read_answered, run, stick, write_answered};
use crate::{Msg, Press, State, StickVisit};

/// The notice lines the stick's card draws.
fn notices(state: &State, view: &TestView) -> Vec<String> {
    view.showing(|v, s| {
        StickVisit::present(state, v, s)
            .notices()
            .into_iter()
            .map(str::to_owned)
            .collect()
    })
}

/// Whether the notice is one line, naming the file `secret` and not `public`.
fn names_only(notices: &[String], secret: &str, public: &str) -> bool {
    matches!(notices, [line] if line.contains(secret) && !line.contains(public))
}

/// The Outbox row of the file `name`, as Press::Out takes it.
fn out_row(view: &TestView, name: &str) -> u16 {
    let at = view
        .ctx()
        .view
        .session
        .outbox()
        .iter()
        .position(|f| f.name.as_str() == name)
        .expect("the file waits in the Outbox");
    u16::try_from(at).expect("a row")
}

/// Write is pressed with the files ticked: every file's bytes are taken and every write answered
/// as written under its own name.
fn press_write(state: &mut State, view: &TestView) {
    let pressed = run(state, view, Msg::Press(Press::Write));
    for change in pressed.changes {
        let took = run(state, view, answered(change, b"the file's bytes"));
        for ask in took.asks {
            let _ = run(state, view, write_answered(ask));
        }
    }
}

/// Invariant: A secret the visit writes to a stick on the person's tick is named in that stick's notice of the secret files left on it, by the name it was written as; the public file written beside it is not.
/// Regression: The notice named only what the boot import left on the stick, so a seed file the person wrote out was left there with no word of it.
/// Owner: app
#[test]
fn a_secret_the_visit_writes_is_named_in_the_sticks_notice() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("pub.psbt")
        .with_outbox_named("seed.txt")
        .with_secret_file("seed.txt");
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    assert!(notices(&state, &view).is_empty());
    let _ = run(
        &mut state,
        &view,
        Msg::Press(Press::Out(out_row(&view, "seed.txt"))),
    );
    press_write(&mut state, &view);
    assert!(names_only(&notices(&state, &view), "seed.txt", "pub.psbt"));
}

/// Invariant: A file copied in from a stick that the Inbox reads as a secret is named in that stick's notice, whether it stays in the Inbox on the person's own tick or is taken out again on the visit's own; a file that is no secret is not.
/// Regression: The notice named only what the boot import left on the stick, so a seed file Import brought in, or would not bring in, stayed on the stick with no word of it.
/// Owner: app
#[test]
fn a_secret_the_visit_copies_in_is_named_in_the_sticks_notice() {
    let files = [("notes.txt", 20), ("plain.txt", 5)];
    let arrival = TestView::device().with_sticks(vec![stick("a", false, &files)]);
    // The Inbox once the put is answered: `notes.txt` reads as a seed's words.
    let held = TestView::device()
        .with_sticks(vec![stick("a", false, &files)])
        .with_inbox_file("notes.txt", FileKind::Words)
        .with_secret_file("notes.txt")
        .with_inbox_file("plain.txt", FileKind::Text);
    let inbox: Vec<FileId> = held
        .ctx()
        .view
        .session
        .inbox()
        .iter()
        .map(|f| f.id)
        .collect();
    for own in [false, true] {
        let mut state = State::new(None);
        let _ = facts(&mut state, &arrival);
        if own {
            let _ = run(&mut state, &arrival, Msg::Press(Press::InAll));
            let _ = run(&mut state, &arrival, Msg::Press(Press::In(0)));
            let _ = run(&mut state, &arrival, Msg::Press(Press::In(1)));
        }
        let pressed = run(&mut state, &arrival, Msg::Press(Press::Copy));
        assert_eq!(pressed.asks.len(), 2, "both files are read");
        for (ask, file) in pressed.asks.into_iter().zip(inbox.iter()) {
            let mut read = run(&mut state, &arrival, read_answered(ask, b"some words"));
            let put = put_answered(read.changes.remove(0), *file);
            let _ = run(&mut state, &held, put);
        }
        let drawn = notices(&state, &held);
        assert!(names_only(&drawn, "notes.txt", "plain.txt"), "{own}");
    }
}

/// Invariant: The notice of the secret files left on a stick follows the stick: a secret renamed there is named by its new name, one deleted or written over by a file that is no secret leaves the notice, and another stick's file of the same name changes nothing.
/// Regression: The notice named a file that was gone, or went while the secret was still on the stick.
/// Owner: app
#[test]
fn the_notice_follows_what_becomes_of_the_sticks_secrets() {
    let sticks = || vec![stick("a", false, &[]), stick("b", false, &[])];
    let view = TestView::device()
        .with_sticks(sticks())
        .with_outbox_named("new.txt");
    let id = |s: &str| faraday_port::storage::StickId(Text::of(s));
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    let _ = run(
        &mut state,
        &view,
        Msg::Unprotected {
            stick: id("a"),
            label: Text::of("a"),
            names: ["seed.txt", "words.txt"].map(Text::of).to_vec(),
        },
    );
    let renamed = |stick: &str| Msg::Renamed {
        stick: id(stick),
        from: Text::of("seed.txt"),
        to: Text::of("new.txt"),
        done: Ok(()),
    };
    let deleted = |stick: &str| Msg::Deleted {
        stick: id(stick),
        name: Text::of("words.txt"),
    };
    let _ = run(&mut state, &view, renamed("b"));
    let _ = run(&mut state, &view, deleted("b"));
    let drawn = notices(&state, &view);
    assert!(drawn[0].contains("seed.txt") && drawn[0].contains("words.txt"));
    let _ = run(&mut state, &view, renamed("a"));
    let _ = run(&mut state, &view, deleted("a"));
    assert!(names_only(&notices(&state, &view), "new.txt", "words.txt"));
    // The public new.txt goes over it.
    press_write(&mut state, &view);
    assert!(notices(&state, &view).is_empty());
}

//! Import and sign: with one PSBT alone ticked on the stick, Import and load reads Import and
//! sign, and the PSBT it brings in opens Sign a transaction's review.

use faraday_app_test::{Seen, TestView};
use faraday_kernel::FileId;
use faraday_kernel::session::FileKind;
use faraday_present::Present as _;

use super::{facts, put_answered, read_answered, run, stick};
use crate::{Msg, Out, Press, State, StickVisit};

/// The lines of text the stick's card draws on a wide panel.
fn stick_card_texts(state: &State, view: &TestView) -> Vec<String> {
    view.showing(|v, show| {
        let (_, card) = StickVisit::present(state, v, show).into_cards();
        faraday_app_test::texts_of((1400, 3000), |ui| {
            let _ = faraday_organisms::content::draw(&card, ui, (0.0, 0.0, 1400.0));
        })
    })
}

/// How many of the texts drawn name the PSBT.
fn named(texts: &[String]) -> usize {
    texts.iter().filter(|t| t.contains("b.psbt")).count()
}

/// The file whose review the visit asked the parent to open.
fn signs(s: &Seen<Msg, Out>) -> Vec<FileId> {
    s.outs
        .iter()
        .filter_map(|o| match o {
            Out::Sign(file, _) => Some(*file),
            _ => None,
        })
        .collect()
}

/// Import and load (Import and sign where it reads so) is pressed: the first file read is
/// answered and put in the Inbox as `file`, the Inbox as `held` holds it. What the put's answer
/// did.
fn import_first(
    state: &mut State,
    arrival: &TestView,
    held: &TestView,
    file: FileId,
) -> Seen<Msg, Out> {
    let mut pressed = run(state, arrival, Msg::Press(Press::CopyLoad));
    let mut read = run(
        state,
        arrival,
        read_answered(pressed.asks.remove(0), b"psbt"),
    );
    let put = put_answered(read.changes.remove(0), file);
    run(state, held, put)
}

/// Invariant: With one PSBT alone ticked on the stick, Import and load's button names that PSBT, and once the Inbox holds the PSBT it brought the parent is asked to open its review on that file, once; with another file ticked beside it the button names no file and no review opens, nor does one on a visit from Add a key.
/// Regression: Import and sign was never drawn, so a PSBT on a stick had to be brought in, found in Files and opened by hand, where `main` drew Import and sign in Import and load's place.
/// Owner: app
#[test]
fn one_psbt_ticked_alone_is_imported_and_its_review_opens() {
    let files = [("b.psbt", 20), ("c.txt", 5)];
    let arrival = TestView::device().with_sticks(vec![stick("a", false, &files)]);
    let held = TestView::device()
        .with_sticks(vec![stick("a", false, &files)])
        .with_inbox_file("b.psbt", FileKind::Psbt);
    let file = held.ctx().view.session.inbox()[0].id;
    // Both ticked by the visit: Import and load, and no review.
    let mut state = State::new(None);
    let _ = facts(&mut state, &arrival);
    let drawn = stick_card_texts(&state, &arrival);
    assert_eq!(named(&drawn), 1, "its row alone");
    assert!(signs(&import_first(&mut state, &arrival, &held, file)).is_empty());
    // The PSBT ticked alone: Import and sign, and its review opens once it is in.
    let mut state = State::new(None);
    let _ = facts(&mut state, &arrival);
    let _ = run(&mut state, &arrival, Msg::Press(Press::In(1)));
    let drawn = stick_card_texts(&state, &arrival);
    assert_eq!(named(&drawn), 2, "its row and the button");
    assert_eq!(
        signs(&import_first(&mut state, &arrival, &held, file)),
        [file]
    );
    // The same press on Add a key's visit signs nothing: that visit is for a key.
    let mut added = State::new(None);
    let _ = facts(&mut added, &arrival);
    let _ = run(&mut added, &arrival, Msg::ForKey);
    let _ = run(&mut added, &arrival, Msg::Press(Press::In(1)));
    assert!(signs(&import_first(&mut added, &arrival, &held, file)).is_empty());
    // A second answer for it opens nothing more.
    assert!(state.sign.is_none());
}

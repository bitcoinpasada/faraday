//! Krux codes' Read and Contents steps take Files and the loaded keys from the pick inside Your
//! choices alone: the card keeps no list of the session's of its own.

use faraday_app_test::TestView;
use faraday_kernel::session::FileKind;
use faraday_kernel::{FileId, StepFlow};
use faraday_organisms::content::Block;
use faraday_present::ShowFlow;

use super::{Drawn, State, drawn, forward, picked, press, started};
use crate::Press;

/// Twelve Spanish words: a key whose words a code cannot hold.
const SPANISH: &str = "ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco abierto";

/// What the Read step's pick draws, as lines of text, on a window of 800 by 600.
fn pick_texts(k: &State, v: &TestView) -> Vec<String> {
    v.showing(|view, show| {
        let Some(pick) = faraday_present::pick_of(k.inner(), StepFlow::at(k.inner()), view, show)
        else {
            return Vec::new();
        };
        faraday_app_test::texts_of((800, 600), |ui| {
            let _ =
                faraday_organisms::session_pane::draw_pick(ui, (0.0, 0.0, 400.0), pick.groups());
        })
    })
}

/// Invariant: With nothing in Files the Read step's pick still stands, its Files group saying No file in Files, and the card draws no list of its own.
/// Regression: The empty Files is a list the Read card builds by hand, beside the pick, instead of the pick's own group.
/// Owner: app
#[test]
fn with_nothing_in_files_the_read_pick_says_so() {
    let strings = &faraday_strings::EN;
    let v = TestView::device().with_selftest_passed();
    let k = started(&v);
    let texts = pick_texts(&k, &v);
    assert!(
        texts.iter().any(|t| t == strings.kef_no_file_in_files),
        "{texts:?}"
    );
    let lists = v.showing(|view, show| {
        ShowFlow::card(k.inner(), view, show)
            .0
            .iter()
            .filter(|b| matches!(b, Block::List { .. }))
            .count()
    });
    assert_eq!(lists, 0, "the card keeps no list of Files");
}

/// Invariant: The Read pick offers each held file a code may be, by its id, and leaves out a file of another kind; a press names the file, and one that Files no longer holds, or holds as another kind, asks nothing.
/// Regression: A row's press names a place in a list that has changed since it was drawn, and another file is read.
/// Owner: app
#[test]
fn the_read_pick_names_each_file_by_its_id() {
    let v = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("a.psbt", FileKind::Psbt)
        .with_inbox_file("code.kef", FileKind::KruxCode);
    let (psbt, code) = (FileId::minted(100), FileId::minted(101));
    let mut k = started(&v);
    let rows = picked(&k, &v);
    assert_eq!(rows.len(), 1, "the PSBT is no code");
    assert_eq!(rows[0].0, "code.kef");
    assert!(matches!(rows[0].2, Some(Press::File(id)) if id == code));
    assert!(press(&mut k, &v, Press::File(psbt)).changes.is_empty());
    assert!(
        press(&mut k, &v, Press::File(FileId::minted(7)))
            .changes
            .is_empty()
    );
    assert_eq!(press(&mut k, &v, Press::File(code)).changes.len(), 1);
}

/// Invariant: A loaded key whose words a code cannot hold stands in the Contents pick, refused with why, and the card adds no line of its own about the keys.
/// Regression: The Contents card says no key has 12 or 24 English words, a list of the session's of its own beside the pick that already says so on each key.
/// Owner: app
#[test]
fn a_key_a_code_cannot_hold_is_refused_in_the_pick_alone() {
    let strings = &faraday_strings::EN;
    let mut seed = faraday_app_test::test_seeds()[0];
    seed.name = "Spanish";
    seed.words = SPANISH;
    let v = TestView::device().with_selftest_passed().with_key(seed);
    let mut k = started(&v);
    let _ = forward(&mut k, &v);
    let rows = picked(&k, &v);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].1, strings.kef_tool_not_this_key, "the row says why");
    assert!(rows[0].2.is_none(), "it takes no press");
    let card = drawn(&k, &v);
    assert!(
        !card.iter().any(|d| matches!(d, Drawn::Lost(_))),
        "{card:?}"
    );
}

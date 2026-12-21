//! A key's details' Scan my copy: the code the camera reads is compared with the key's words by
//! the device and told, and only for the scan the press asked.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{Carried, Ctx, Feature, Line};
use faraday_port::bytes::Bytes;
use faraday_present::SessionPress;
use faraday_strings::EN;
use faraday_testkit::TestSeed;

use crate::{Device, Msg, Out, State};

const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// What a message and every message it queues gave: the outs, and each note as it is worded.
fn lines(state: &mut State, msg: Msg, view: &TestView, cx: &Ctx<'_>) -> (Vec<Out>, Vec<String>) {
    let (mut outs, mut said) = (Vec::new(), Vec::new());
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = seen(Device::update(state, msg, cx));
        outs.extend(fx.outs);
        waiting.extend(fx.thens);
        for note in &fx.notes {
            said.push(view.showing(|_, show| match note.words(show) {
                Line::Fixed(s) => s.to_string(),
                Line::Filled(t) => t.as_str().to_string(),
            }));
        }
    }
    (outs, said)
}

/// Invariant: Scan my copy on a key's details asks the camera for that key's copy, and the SeedQR read is told to match or to differ; a key not held asks for nothing, and a code read with no scan asked is told to no one.
/// Regression: The details had no Scan my copy, and Back up answered a copy's scan only inside its own flow.
/// Owner: app
#[test]
fn a_copy_scanned_from_a_keys_details_is_told() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(TestSeed {
            name: "Test key",
            words: ABOUT,
        });
    let cx = view.ctx();
    let fp = cx
        .view
        .session
        .keys()
        .all()
        .next()
        .expect("a key")
        .fingerprint
        .0;
    let press = |fp| Msg::Session(SessionPress::ScanCopy(fp));
    let mut state = Device::start(&mut Carried::empty(), &cx).0;

    let (outs, _) = lines(&mut state, press([0; 4]), &view, &cx);
    assert!(
        !outs.iter().any(|o| matches!(o, Out::Camera(true))),
        "a key not held has no copy to scan"
    );

    let (outs, _) = lines(&mut state, press(fp), &view, &cx);
    assert!(outs.iter().any(|o| matches!(o, Out::Camera(true))));
    // ABOUT's entropy is sixteen zero bytes: its CompactSeedQR's payload.
    let (_, said) = lines(
        &mut state,
        Msg::ScannedCode(Bytes::new(vec![0; 16])),
        &view,
        &cx,
    );
    assert_eq!(said, [EN.backup_your_copy_scans]);

    let _ = lines(&mut state, press(fp), &view, &cx);
    let (_, said) = lines(
        &mut state,
        Msg::ScannedCode(Bytes::new(vec![1; 16])),
        &view,
        &cx,
    );
    assert_eq!(said.len(), 1);
    assert!(
        said[0].starts_with("Your copy scans but word") || said[0] == EN.read_another_seed,
        "{said:?}"
    );

    let (_, said) = lines(
        &mut state,
        Msg::ScannedCode(Bytes::new(vec![0; 16])),
        &view,
        &cx,
    );
    assert!(said.is_empty(), "the ask was answered once");
}

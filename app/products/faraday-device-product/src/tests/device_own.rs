//! New key's This device on the device as a person makes a key with it: the words its bytes make
//! are the known answers of `docs/OWN-RANDOMNESS.md` §2.3 (`tools/vectors/own-randomness`).

use std::sync::Arc;

use faraday_bip::bip39::Language;
use faraday_key_making::{Press as M, Way};
use faraday_keygen::Press as P;
use faraday_present::FlowPress;

use super::{KeysPress, NoWake, Run, keys_press, open_keys_page, understood};
use crate::{AppPress, Press};

const VECTORS: &str = include_str!("../../../../../tools/vectors/own-randomness/vectors.json");

/// The system's every answer in this run: the vectors' `seed_answer`, so the answer This device
/// takes from the pool is that one.
const ANSWER: [u8; 32] = [0x11; 32];

/// The words of `case` in the vectors' `presses`, from their BIP-39 indices.
fn known_words(case: &str) -> Vec<&'static str> {
    let presses = VECTORS
        .find("\"presses\"")
        .expect("the presses are in the file");
    let rest = &VECTORS[presses..];
    let at = rest
        .find(&format!("\"{case}\": {{"))
        .expect("the case is in the file");
    let field = "\"device_words\": \"";
    let start = rest[at..].find(field).expect("the case has its words") + at + field.len();
    let end = rest[start..].find('"').expect("the words end") + start;
    rest[start..end]
        .split(' ')
        .map(|i| Language::English.word(i.parse().expect("an index")))
        .collect()
}

impl Run {
    /// The device's runtime on a display wide enough for the twelve words at once, every ask for
    /// randomness answered with `ANSWER`.
    fn start_answering() -> Run {
        let mut fixtures = faraday_fixture_adapters::Fixtures::device(std::path::Path::new(""));
        fixtures.display_of(1280, 800, 160);
        fixtures.randomness(ANSWER);
        let runtime = faraday_runtime::Runtime::new(
            crate::Device,
            Arc::new(NoWake),
            faraday_runtime::Workers::Inline,
        );
        let mut run = Run {
            runtime,
            fixtures,
            last: Vec::new(),
            size: (1280, 800),
        };
        run.settle();
        run
    }
}

/// Invariant: On the device, 12 words made from This device with nothing added are the document's known answer: the system's answer as it is, hashed into the key's entropy, with no other hash between.
/// Regression: New key's This device took its answer hashed as "faraday fresh" ‖ "new key", so its words were not the ones `docs/OWN-RANDOMNESS.md` §2.3 and its known answers give for that answer.
/// Owner: app
#[test]
fn this_devices_words_are_the_documents_known_answer() {
    let mut run = Run::start_answering();
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Start(0))))
    }));
    run.rest();
    run.touch_where(keys_press(|k| {
        matches!(
            k,
            KeysPress::KeyGen(FlowPress::Own(P::Making(M::Words(12))))
        )
    }));
    let device = Way::Device.index();
    run.touch_where(keys_press(
        |k| matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Making(M::Way(w)))) if *w == device),
    ));
    run.rest();
    let on_card = |p: FlowPress<faraday_keygen::Step, P>| {
        Press::App(AppPress::Device(faraday_device::Press::Keys(
            KeysPress::KeyGen(p),
        )))
    };
    let draw = on_card(FlowPress::Own(P::Making(M::Draw)));
    run.scroll_to(&draw);
    run.touch(&draw);
    run.rest();
    let next = on_card(FlowPress::continue_hit());
    run.scroll_to(&next);
    run.touch(&next);
    run.rest();
    // The words show only after the device check, as any secret does.
    let show = on_card(FlowPress::Own(P::Making(M::Show)));
    run.scroll_to(&show);
    run.touch(&show);
    run.rest();
    understood(&mut run);
    run.rest();

    let drawn = run.texts().join(" ");
    let mut from = 0;
    for word in known_words("nothing added") {
        let at = drawn[from..]
            .find(word)
            .unwrap_or_else(|| panic!("{word} after {from} in {drawn}"));
        from += at + word.len();
    }
}

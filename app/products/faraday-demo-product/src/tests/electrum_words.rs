//! Electrum seed words typed in Faraday Demo on Add a key (`docs/KEY-FORMS.md` §8), as the device
//! types them: Other forms, the Electrum seed words row, the words on the grid, the extension in
//! its field, and Add. The words and their key are Electrum's own test cases
//! (`tools/vectors/electrum/vectors.json`).

use faraday_port::event::{Input, Key};

use super::Run;
use crate::Press;

/// Electrum's `test_electrum_seed_segwit` words.
const SEGWIT: &str = "bitter grass shiver impose acquire brush forget axis eager alone wine silver";

/// The master fingerprint of the segwit words with no extension.
const SEGWIT_KEY: &str = "b2e35a7d";

/// A press of the device's keys area, whatever `is` says of it.
fn keys_press(is: impl Fn(&faraday_keys_area::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(k))) if is(k)
        )
    }
}

fn add_key(is: impl Fn(&faraday_add_key::Press) -> bool) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, faraday_keys_area::Press::AddKey(a) if is(a)))
}

fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// A press on the passphrase field's box `which`.
fn pass_box(which: faraday_pass_field::Which) -> impl Fn(&Press) -> bool {
    add_key(
        move |a| matches!(a, faraday_add_key::Press::Pass(faraday_pass_field::Press::Box(w)) if *w == which),
    )
}

/// Add a key opened from Tools, Other forms opened and the Electrum seed words row pressed, by
/// drawn hits.
fn on_the_electrum_form(run: &mut Run) {
    on_other_forms(run);
    run.touch_where(&add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::Form(c))
                if *c == faraday_forms::Form::Electrum.code()
        )
    }));
}

/// Add a key opened from Tools and its Other forms opened, by drawn hits.
fn on_other_forms(run: &mut Run) {
    run.touch_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Tools)
            )))
        ) || *p
            == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
                faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            )))
    });
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
        )))
    });
    // Other forms.
    run.touch_where(&add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::OtherForms)
        )
    }));
}

/// `words` typed on the grid and `extension` typed in both passphrase boxes and shown by the eye;
/// then Add.
fn add(run: &mut Run, words: &str, extension: &str) {
    typed(run, words);
    if !extension.is_empty() {
        for which in [
            faraday_pass_field::Which::First,
            faraday_pass_field::Which::Again,
        ] {
            run.touch_where(&pass_box(which));
            typed(run, extension);
        }
        run.touch_where(&add_key(|a| {
            matches!(
                a,
                faraday_add_key::Press::Pass(faraday_pass_field::Press::Eye)
            )
        }));
    }
    run.touch_where(&add_key(|a| matches!(a, faraday_add_key::Press::Add)));
    // The key's work is done on a later turn.
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

fn said(run: &Run, line: &str) -> bool {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
        .iter()
        .any(|t| t == line)
}

/// A Demo with Add a key on its Electrum seed words form, at a wide window.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn demo_on_the_electrum_form() -> Run {
    let mut run = Run::start_at(1280, 800, 96);
    run.runtime.record_ink(true);
    for _ in 0..20 {
        run.fixtures.advance(100);
        run.settle();
    }
    on_the_electrum_form(&mut run);
    run
}

/// Invariant: In Faraday Demo, Add a key's Electrum seed words form takes words on its grid at 12 or 13, reads them as Electrum's (a BIP-39 phrase is refused with Electrum's own line, Electrum's segwit words are not), and the Demo, which loads only its samples, does not load Electrum's key and says the key is no sample (the keys' refusal, worded by the one table, not "Not a valid seed" with nothing after it).
/// Regression: The Demo's Add a key lacks the Electrum row or reads the words as BIP-39's, or loads a key that is no sample, so the Demo holds a seed typed in it.
/// Owner: app
#[test]
fn electrum_words_typed_in_the_demo_are_read_as_electrums_and_load_no_key() {
    let mut run = demo_on_the_electrum_form();
    let thirteen = faraday_strings::fill(faraday_strings::EN.entry_words_n, &["13"]);
    assert!(said(&run, &thirteen), "the grid offers Electrum's 13 words");
    add(
        &mut run,
        "legal winner thank year wave sausage worth useful legal winner thank yellow",
        "",
    );
    assert!(
        said(&run, faraday_strings::EN.forms_electrum_not_a_seed),
        "BIP-39 words are no Electrum seed"
    );

    let mut run = demo_on_the_electrum_form();
    add(&mut run, SEGWIT, "");
    for line in [
        faraday_strings::EN.forms_electrum_not_a_seed,
        faraday_strings::EN.forms_electrum_old,
        faraday_strings::EN.forms_electrum_two_factor,
    ] {
        assert!(
            !said(&run, line),
            "Electrum's own words are an Electrum seed"
        );
    }
    let not_a_sample = faraday_strings::EN
        .wallet_is_not_a_key
        .trim_start_matches("{}");
    assert!(
        faraday_app_test::ink_texts(run.runtime.seen().ink)
            .iter()
            .any(|t| t.len() > not_a_sample.len() && t.ends_with(not_a_sample)),
        "the Demo answers Add with its own refusal: the key is no sample, said as the keys' refusal"
    );
    assert!(
        !faraday_app_test::ink_texts(run.runtime.seen().ink)
            .iter()
            .any(|t| t.contains(SEGWIT_KEY) && !t.ends_with(not_a_sample)),
        "the Demo loads only its samples, so no key is made from the words (its refusal names the fingerprint)"
    );
}

/// Invariant: In Faraday Demo too, Krux code under Add a key's Other forms opens a form with Scan a Krux code.
/// Regression: The row was drawn on one product and not the other, or opened a form with no way to a code.
/// Owner: app
#[test]
fn the_krux_code_form_has_its_scan() {
    let mut run = Run::start_cameras(1280, 800, 160, &["Camera"]);
    on_other_forms(&mut run);
    let krux = faraday_forms::Form::Krux.code();
    run.touch_where(&add_key(|a| {
        matches!(a, faraday_add_key::Press::Ways(faraday_ways_in::Press::Form(c)) if *c == krux)
    }));
    run.settle();
    run.touch_where(&add_key(|a| *a == faraday_add_key::Press::KruxScan));
    run.settle();
    assert!(run.fixtures.camera_running(), "Scan a Krux code");
}

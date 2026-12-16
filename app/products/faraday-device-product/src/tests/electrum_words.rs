//! Electrum seed words on Add a key, driven as a person drives it (`docs/KEY-FORMS.md` §8):
//! Other forms, the Electrum seed words row, the words on the grid, the extension in its field,
//! and Add. The words and their keys are Electrum's own test cases
//! (`tools/vectors/electrum/vectors.json`, `wallets` and `types`).

use faraday_port::event::{Input, Key};
use faraday_present::Pressed as _;
use faraday_strings::{EN, fill};

use super::{KeysPress, Run, go_to, keys_press};
use crate::{AppPress, Press};

/// Electrum's `test_electrum_seed_segwit` words.
pub(super) const SEGWIT: &str =
    "bitter grass shiver impose acquire brush forget axis eager alone wine silver";

/// Electrum's `UNICODE_HORROR` extension, which `test_electrum_seed_segwit_passphrase` types.
const HORROR: &str =
    "₿ 😀 😈     う けたま わる w͢͢͝h͡o͢͡ ̸͢k̵͟n̴͘ǫw̸̛s͘ ̀́w͘͢ḩ̵a҉̡͢t ̧̕h́o̵r͏̵rors̡ ̶͡͠lį̶e͟͟ ̶͝in͢ ͏t̕h̷̡͟e ͟͟d̛a͜r̕͡k̢̨ ͡h̴e͏a̷̢̡rt́͏ ̴̷͠ò̵̶f̸ u̧͘ní̛͜c͢͏o̷͏d̸͢e̡͝?͞";

/// The master fingerprint of the segwit words with no extension: the parent fingerprint of
/// Electrum's zpub at `m/0h` in its test.
const SEGWIT_KEY: &str = "b2e35a7d";

/// The same words' master fingerprint with `HORROR` as the extension.
const HORROR_KEY: &str = "5958db8d";

/// Add a key's Other forms.
fn other_forms() -> impl Fn(&Press) -> bool {
    keys_press(|k| {
        matches!(
            k,
            KeysPress::AddKey(faraday_add_key::Press::Ways(
                faraday_ways_in::Press::OtherForms
            ))
        )
    })
}

/// The passphrase field's eye.
fn eye() -> impl Fn(&Press) -> bool {
    keys_press(|k| {
        matches!(
            k,
            KeysPress::AddKey(faraday_add_key::Press::Pass(faraday_pass_field::Press::Eye))
        )
    })
}

/// Add a key's Electrum seed words row, under Other forms.
fn electrum_row() -> impl Fn(&Press) -> bool {
    keys_press(|k| {
        matches!(
            k,
            KeysPress::AddKey(faraday_add_key::Press::Ways(faraday_ways_in::Press::Form(c)))
                if *c == faraday_forms::Form::Electrum.code()
        )
    })
}

/// A press on the passphrase field's box `which`.
fn pass_box(which: faraday_pass_field::Which) -> impl Fn(&Press) -> bool {
    keys_press(move |k| {
        matches!(
            k,
            KeysPress::AddKey(faraday_add_key::Press::Pass(faraday_pass_field::Press::Box(w)))
                if *w == which
        )
    })
}

fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
}

/// Add a key opened from Tools, Other forms opened and the Electrum seed words row pressed.
pub(super) fn on_the_electrum_form(mut run: Run) -> Run {
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    run.touch_where(other_forms());
    run.rest();
    run.touch_where(electrum_row());
    run.rest();
    run
}

/// `words` typed on the grid and `extension`, if any, typed in both passphrase boxes and shown by
/// the eye; then Add.
pub(super) fn add(run: &mut Run, words: &str, extension: &str) {
    typed(run, words);
    if !extension.is_empty() {
        for which in [
            faraday_pass_field::Which::First,
            faraday_pass_field::Which::Again,
        ] {
            run.touch_where(pass_box(which));
            run.rest();
            typed(run, extension);
        }
        // A passphrase typed on a hardware keyboard waits for its eye to be opened once
        // (`docs/KEYS.md` §2): Add is refused until then.
        run.touch_where(eye());
        run.rest();
    }
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.rest();
}

pub(super) fn names(run: &Run, fingerprint: &str) -> bool {
    run.texts().iter().any(|t| t.contains(fingerprint))
}

/// Invariant: Electrum's segwit seed words typed on Add a key's Electrum form with Electrum's own Unicode extension in both passphrase boxes load the key Electrum's wallet for them is made from; the grid offers 13 words, on the small panel too.
/// Regression: The extension is put through no normalisation, or normalised key by key, or the words are read as BIP-39's, so another key loads and its Electrum wallet's addresses are not the person's.
/// Owner: app
#[test]
fn electrum_words_with_their_extension_load_electrums_key() {
    let mut small = on_the_electrum_form(Run::start_at(480, 640, 286));
    // The grid stands under the ways in, Scan a SeedQR first among them: down to it, its counts first.
    small.scroll_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::AddKey(faraday_add_key::Press::Ways(
                    faraday_ways_in::Press::Grid(_)
                ))
            )))
        )
    });
    let thirteen = fill(EN.entry_words_n, &["13"]);
    assert!(
        small.texts().contains(&thirteen),
        "the small panel's grid offers Electrum's 13 words: {:?}",
        small.texts()
    );
    // The key loaded is named in the session pane, which a wide window draws beside the page.
    let mut run = on_the_electrum_form(Run::start_at(1280, 800, 96));
    add(&mut run, SEGWIT, HORROR);
    assert!(
        names(&run, HORROR_KEY),
        "Electrum's key with its extension is loaded: {:?}",
        run.texts()
    );
    assert!(!names(&run, SEGWIT_KEY), "not the key with no extension");
}

/// Invariant: Words on the English list that are an Electrum 2FA seed, a pre-2.0 Electrum seed, or no Electrum seed, added with Add on a wide window, are refused on the Electrum form with their own line, and the words stay.
/// Regression: A 2FA or old seed loads as a standard one, a key whose funds Electrum keeps under another wallet, or BIP-39 words load as an Electrum key.
/// Owner: app
#[test]
fn a_2fa_an_old_and_a_bip39_phrase_are_refused_with_their_lines() {
    for (words, line) in [
        (
            "science dawn member doll dutch real can brick knife deny drive list",
            EN.forms_electrum_two_factor,
        ),
        // Twelve words all on Electrum's old list and on BIP-39's: a pre-2.0 seed by Electrum's
        // `is_old_seed` (none of Electrum's own old cases is typed on the English list alone).
        (
            "hurry prefer sunset mention inhale kingdom rare squeeze early garden curtain random",
            EN.forms_electrum_old,
        ),
        (
            "legal winner thank year wave sausage worth useful legal winner thank yellow",
            EN.forms_electrum_not_a_seed,
        ),
    ] {
        let mut run = on_the_electrum_form(Run::start_at(1280, 800, 96));
        add(&mut run, words, "");
        assert!(
            run.texts().iter().any(|t| t.as_str() == line),
            "{words}: {:?}",
            run.texts()
        );
        let last = words.rsplit(' ').next().unwrap_or("");
        assert!(
            run.texts().iter().any(|t| t == last),
            "the form stays, with its words"
        );
    }
}

/// Invariant: Electrum's words with no extension, typed on a wide window and added with Enter on the grid, load Electrum's key for them.
/// Regression: Enter on the grid of the Electrum form adds them as BIP-39 words or does nothing, where Add loads them.
/// Owner: app
#[test]
fn enter_on_the_grid_adds_electrums_words_on_a_wide_window() {
    let mut run = on_the_electrum_form(Run::start_at(1280, 800, 96));
    typed(&mut run, SEGWIT);
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(names(&run, SEGWIT_KEY), "{:?}", run.texts());
}

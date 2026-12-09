//! Practice's aids in Faraday Demo's host strip (`docs/DESKTOP-HOST.md` §3, `docs/MODES.md` §6),
//! driven by presses on drawn hits: a page's or a sheet's aid stands in the strip only while that
//! page or sheet is on show, a press on it does what it says, a sheet up does not shield it, and
//! where the strip is narrow it goes into More.

use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;

use super::Run;
use crate::Press;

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

fn codex(is: impl Fn(&faraday_codex_shares::Press) -> bool) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, faraday_keys_area::Press::CodexShares(c) if is(c)))
}

/// Add a key's Use faraday, as the strip hands it.
fn use_faraday(p: &Press) -> bool {
    add_key(|a| *a == faraday_add_key::Press::UseFaraday)(p)
}

/// Make codex32 shares' Use a sample, as the strip hands it.
fn use_a_sample(p: &Press) -> bool {
    codex(|c| *c == faraday_codex_shares::Press::Sample)(p)
}

fn more() -> Press {
    Press::App(faraday_online::Press::Strip(faraday_strip::Press::Menu(
        faraday_strip::Menu::More,
    )))
}

/// Whether any drawn control, on any layer, sends a press that `is`.
fn drawn(run: &Run, is: &dyn Fn(&Press) -> bool) -> bool {
    run.runtime.hits().iter().any(|h| is(&h.press))
}

fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// A tool of Tools' catalog opened from Home, by drawn hits.
fn open_tool(run: &mut Run, tool: faraday_kernel::Tool) {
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
            faraday_tools_area::Press::Catalog(tool),
        )))
    });
}

/// Add a key on a form of seed words, which has a passphrase field, its Other forms opened first
/// where the form is not among the first ways.
fn on_form(run: &mut Run, form: faraday_forms::Form) {
    open_tool(run, faraday_kernel::Tool::AddKey);
    let pick = add_key(move |a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::Form(c)) if *c == form.code()
        )
    });
    if !drawn(run, &pick) {
        run.touch_where(&add_key(|a| {
            matches!(
                a,
                faraday_add_key::Press::Ways(faraday_ways_in::Press::OtherForms)
            )
        }));
    }
    run.touch_where(&pick);
    settle(run);
}

/// Add a key on the Electrum seed words form, which has a passphrase field.
fn on_a_passphrase(run: &mut Run) {
    on_form(run, faraday_forms::Form::Electrum);
}

/// A press in the passphrase field itself.
fn in_the_passphrase(p: &Press) -> bool {
    add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Pass(faraday_pass_field::Press::Box(
                faraday_pass_field::Which::First
            ))
        )
    })(p)
}

/// A wide Demo on Add a key's passphrase.
fn wide_on_a_passphrase() -> Run {
    let mut run = Run::start_at(1280, 800, 96);
    settle(&mut run);
    on_a_passphrase(&mut run);
    run
}

/// Make codex32 shares opened from New key, its card of strings to enter open with a
/// character left to enter.
fn on_the_codex32_entry(run: &mut Run) {
    open_tool(run, faraday_kernel::Tool::NewKey);
    let codex32 = faraday_keygen::Start::Make(faraday_forms::Form::Codex32).index();
    run.touch_where(&keys_press(|k| {
        matches!(
            k,
            faraday_keys_area::Press::KeyGen(FlowPress::Own(faraday_keygen::Press::Start(i)))
                if *i == codex32
        )
    }));
    settle(run);
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Next));
    for c in "xyzs".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Next));
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Way(1)));
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Next));
    settle(run);
}

/// Invariant: In Faraday Demo a page's aid (Add a key's Use faraday) stands in the strip while its passphrase field is empty and untouched, a press on it fills the field so it goes, a press in the field hides it for the visit, and it leaves with its page by Back, Escape and a press on the navigation.
/// Regression: No page's aid reaches the strip (the frame reads a sheet's alone), or an aid stays in the strip over another page, or the chip stands over a field the person pressed in to type.
/// Owner: app
#[test]
fn a_pages_aid_stands_in_the_strip_only_while_its_page_is_on_show() {
    let mut run = wide_on_a_passphrase();
    assert!(
        drawn(&run, &use_faraday),
        "the page's aid stands in the strip"
    );
    run.touch_where(&use_faraday);
    settle(&mut run);
    assert!(!drawn(&run, &use_faraday), "Use faraday filled the field");

    let mut run = wide_on_a_passphrase();
    run.touch_where(&in_the_passphrase);
    assert!(
        !drawn(&run, &use_faraday),
        "a press in the field hides its aid"
    );

    for leave in [Input::Back, Input::Key(Key::Escape)] {
        let mut run = wide_on_a_passphrase();
        assert!(drawn(&run, &use_faraday));
        run.input(leave);
        settle(&mut run);
        assert!(!drawn(&run, &use_faraday), "the aid leaves with its page");
    }
    let mut run = wide_on_a_passphrase();
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Device(faraday_device::Page::WALLETS),
    )));
    settle(&mut run);
    assert!(
        !drawn(&run, &use_faraday),
        "the aid leaves with its page for another"
    );
}

/// Invariant: In Faraday Demo a sheet's aid (Make codex32 shares' Use a sample) stands in the strip while the sheet is up, takes a press over it, and the press puts BIP 93's sample in, so nothing is left to enter and the aid goes.
/// Regression: The strip under a sheet takes no press, so the aid is drawn but does nothing, or the sample asked for is never answered.
/// Owner: app
#[test]
fn a_sheets_aid_is_pressed_over_the_sheet_and_fills_it() {
    let mut run = Run::start_at(1280, 800, 96);
    settle(&mut run);
    on_the_codex32_entry(&mut run);
    assert!(
        run.on_screen_where(use_a_sample),
        "the sheet's aid takes presses over the sheet"
    );
    run.touch_where(&use_a_sample);
    settle(&mut run);
    assert!(
        !drawn(&run, &use_a_sample),
        "the sample is in: nothing is left to enter"
    );
}

/// Invariant: Where the window is narrow the strip sheds a page's aid into More; More opens over the page, and pressing the aid's row there does what the aid says and closes More.
/// Regression: A narrow strip draws the aid over its neighbours or drops it, or More's row presses nothing or leaves More open over the page.
/// Owner: app
#[test]
fn a_narrow_strip_sheds_the_aid_into_more_and_its_row_acts() {
    let mut run = Run::start_at(300, 800, 96);
    settle(&mut run);
    on_a_passphrase(&mut run);
    assert!(run.on_screen(&more()), "More stands for the aid shed");
    assert!(
        !drawn(&run, &use_faraday),
        "the aid is in More, not in the strip"
    );
    run.touch(&more());
    settle(&mut run);
    assert!(drawn(&run, &use_faraday), "More holds the aid");
    run.touch_where(&use_faraday);
    settle(&mut run);
    assert!(!drawn(&run, &use_faraday), "the row filled the field");
    assert!(
        run.on_screen_where(|p| matches!(p, Press::App(faraday_online::Press::Device(_)))),
        "More closed: the page takes presses again"
    );
}

/// Invariant: In Faraday Demo, a press in Add a key's words field puts the typing there and leaves Use faraday standing, the passphrase field still untouched; a press in the passphrase field then hides it (MODES §6.1).
/// Regression: Moving the typing to the words field counted as a press in the passphrase field, so Use faraday left the strip before the person reached the passphrase.
/// Owner: app
#[test]
fn a_press_in_the_words_field_leaves_use_faraday_standing() {
    let mut run = Run::start_at(1280, 800, 96);
    settle(&mut run);
    on_form(&mut run, faraday_forms::Form::Words);
    assert!(drawn(&run, &use_faraday), "the empty passphrase offers it");
    run.touch_where(&add_key(|a| *a == faraday_add_key::Press::Field));
    settle(&mut run);
    assert!(
        drawn(&run, &use_faraday),
        "a press in the words field is no press in the passphrase"
    );
    run.touch_where(&in_the_passphrase);
    settle(&mut run);
    assert!(
        !drawn(&run, &use_faraday),
        "a press in the passphrase field hides it"
    );
}

/// Invariant: On the small panel, Add a key with a word typed offers Use faraday; Lock from the top bar's ⋮ ends the page and the aid leaves the strip with it.
/// Regression: The strip kept a page's aid after a lock took the page away, so a press on it reached a page no longer there.
/// Owner: app
#[test]
fn a_pages_aid_leaves_the_strip_with_a_lock() {
    let mut run = Run::start_at(480, 640, 286);
    settle(&mut run);
    on_a_passphrase(&mut run);
    run.input(Input::Key(Key::Char('a')));
    settle(&mut run);
    let offered = |run: &Run| drawn(run, &use_faraday) || run.on_screen(&more());
    assert!(offered(&run), "the aid stands, in the strip or its More");
    run.touch(&Press::App(faraday_online::Press::More));
    run.touch(&Press::App(faraday_online::Press::Lock));
    settle(&mut run);
    // What was typed would be lost: the Lock sheet asks first.
    let lock = Press::App(faraday_online::Press::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    )));
    if run.on_screen(&lock) {
        run.touch(&lock);
        settle(&mut run);
    }
    assert!(
        !run.on_screen_where(|p| matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
                _
            )))
        )),
        "the lock took the page away"
    );
    assert!(!offered(&run), "the aid left with its page");
}

// Use a sample, Paste words, Use faraday and Practice's lines on the keys and seeds features.

/// What the page and the strip draw, as text lines.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

/// A wide Demo that records what it draws.
fn wide_recording() -> Run {
    let mut run = Run::start_at(1280, 800, 96);
    run.runtime.record_ink(true);
    settle(&mut run);
    run
}

/// Add a key's Use a sample, as the strip hands it.
fn use_a_sample_here(p: &Press) -> bool {
    add_key(|a| *a == faraday_add_key::Press::Sample)(p)
}

/// Add a key's Paste words, as the strip hands it.
fn paste_words_here(p: &Press) -> bool {
    add_key(|a| *a == faraday_add_key::Press::Paste)(p)
}

/// Add a key's Add key (words) and Add share (a part), as the page draws them.
fn press_add(run: &mut Run) {
    run.touch_where(&add_key(|a| *a == faraday_add_key::Press::Add));
    settle(run);
}

/// The master fingerprint of each sample of `form` that has one, as the session pane writes it.
fn sample_fingerprints(form: faraday_forms::Form) -> Vec<String> {
    faraday_samples::SAMPLES
        .keys
        .iter()
        .filter(|k| k.form == faraday_samples::types::SampleForm::Form(form))
        .filter_map(|k| k.plain)
        .map(|fp| faraday_bip::keys::Fingerprint(fp).to_string())
        .collect()
}

/// Whether the screen says a key with one of these fingerprints is loaded.
fn loaded_one_of(run: &Run, fingerprints: &[String]) -> Vec<String> {
    let texts = texts(run);
    fingerprints
        .iter()
        .filter(|fp| texts.iter().any(|t| t.contains(fp.as_str())))
        .cloned()
        .collect()
}

/// Invariant: In Faraday Demo, Add a key's Use a sample puts a sample's words into the empty grid so the field is no longer empty and the aid goes, Add key then loads that sample's key, and the next visit's press gives another sample, never one already loaded.
/// Regression: The press filled nothing, or filled the words of a key already loaded so Add key refused them, or the aid stayed over a full field.
/// Owner: app
#[test]
fn use_a_sample_fills_add_a_keys_words_and_each_press_gives_the_next_sample() {
    let all = sample_fingerprints(faraday_forms::Form::Words);
    let mut run = wide_recording();
    on_form(&mut run, faraday_forms::Form::Words);
    for round in 1..=2 {
        assert!(drawn(&run, &use_a_sample_here), "the empty field offers it");
        run.touch_where(&use_a_sample_here);
        settle(&mut run);
        assert!(
            !drawn(&run, &use_a_sample_here),
            "the field is full: the aid goes"
        );
        press_add(&mut run);
        assert_eq!(
            loaded_one_of(&run, &all).len(),
            round,
            "Add key loaded the sample's key: one more sample key stands in the session"
        );
        on_form(&mut run, faraday_forms::Form::Words);
    }
}

/// Invariant: In Faraday Demo, Add a key on a form of parts offers Use a sample while its box is empty, a press types the next part in, Add share takes it and the aid is back for the part after it, until the set makes its key.
/// Regression: Use a sample filled only words, or filled the first part again each time, so a set of more than one part never reached its threshold.
/// Owner: app
#[test]
fn use_a_sample_types_the_parts_of_a_set_one_after_another() {
    for form in [
        faraday_forms::Form::Slip39,
        faraday_forms::Form::Codex32,
        faraday_forms::Form::Xor,
    ] {
        let all = sample_fingerprints(form);
        let mut run = wide_recording();
        on_form(&mut run, form);
        for _ in 0..6 {
            if !drawn(&run, &use_a_sample_here) {
                break;
            }
            run.touch_where(&use_a_sample_here);
            settle(&mut run);
            run.touch_where(&add_key(|a| *a == faraday_add_key::Press::Part));
            settle(&mut run);
            // Add key, once the set has the parts it needs (refused before).
            run.touch_if_drawn(&add_key(|a| *a == faraday_add_key::Press::Recover));
            settle(&mut run);
        }
        assert!(
            !loaded_one_of(&run, &all).is_empty(),
            "the parts typed by Use a sample made a sample's key on {form:?}"
        );
    }
}

/// Invariant: In Faraday Demo, Paste words and Ctrl+V put the clipboard's words into Add a key's grid as typed, so Add key loads their key; words that are not a key's count are refused with the count, and nothing is taken when there is no clipboard text.
/// Regression: The paste was dropped, or took a wrong count into the grid, or Ctrl+V did nothing where the button works.
/// Owner: app
#[test]
fn paste_words_takes_a_whole_keys_words_from_the_clipboard() {
    let abandon = faraday_samples::SAMPLES
        .keys
        .iter()
        .find(|k| k.name == "sample_abandon")
        .map(|k| (k.parts[0], k.plain))
        .unwrap_or_default();
    let (words, plain) = abandon;
    let fp = faraday_bip::keys::Fingerprint(plain.unwrap_or_default()).to_string();

    let mut run = wide_recording();
    run.fixtures.clipboard(words);
    on_form(&mut run, faraday_forms::Form::Words);
    assert!(
        drawn(&run, &paste_words_here),
        "Paste words stands in the strip"
    );
    run.touch_where(&paste_words_here);
    settle(&mut run);
    press_add(&mut run);
    assert!(
        texts(&run).iter().any(|t| t.contains(&fp)),
        "the pasted words' key is loaded"
    );

    let mut run = wide_recording();
    run.fixtures.clipboard(words);
    on_form(&mut run, faraday_forms::Form::Words);
    run.touch_where(&add_key(|a| *a == faraday_add_key::Press::Field));
    run.input(Input::Key(Key::Paste));
    settle(&mut run);
    press_add(&mut run);
    assert!(
        texts(&run).iter().any(|t| t.contains(&fp)),
        "Ctrl+V takes the same words"
    );

    let mut run = wide_recording();
    run.fixtures.clipboard("abandon abandon abandon");
    on_form(&mut run, faraday_forms::Form::Words);
    run.touch_where(&paste_words_here);
    settle(&mut run);
    let said = faraday_strings::fill(faraday_strings::EN.paste_words_count, &["3"]);
    assert!(
        texts(&run).iter().any(|t| *t == said),
        "the wrong count is said"
    );
}

/// Invariant: In Faraday Demo, Use faraday puts the sample passphrase in the field plainly, so its exact characters are on screen, and what the person types after it is masked again.
/// Regression: The sample passphrase was filled but drawn as dots, or the plain draw stayed on for what the person typed.
/// Owner: app
#[test]
fn use_faraday_is_drawn_plain_and_typing_masks_again() {
    let mut run = wide_recording();
    on_a_passphrase(&mut run);
    run.touch_where(&use_faraday);
    settle(&mut run);
    assert!(
        texts(&run).iter().any(|t| t == "faraday"),
        "the sample passphrase is plain on screen"
    );
    run.touch_where(&in_the_passphrase);
    run.input(Input::Key(Key::Char('x')));
    settle(&mut run);
    assert!(
        !texts(&run).iter().any(|t| t.contains("faraday")),
        "typing over it masks the field again"
    );
}

/// Invariant: In Faraday Demo, New key's Key card says what Lock in adds in place of the words made, and Lock in adds that sample, whose key then stands in the session.
/// Regression: Lock in was refused in Practice, or the card said nothing of the swap, or the key added was not the sample the line named.
/// Owner: app
#[test]
fn new_keys_lock_in_adds_the_sample_the_card_names() {
    let mut run = wide_recording();
    open_tool(&mut run, faraday_kernel::Tool::NewKey);
    let new_key = |p: faraday_present::FlowPress<faraday_keygen::Step, faraday_keygen::Press>| {
        Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
            faraday_keys_area::Press::KeyGen(p),
        )))
    };
    for press in [
        FlowPress::Own(faraday_keygen::Press::Start(0)),
        FlowPress::Own(faraday_keygen::Press::Making(
            faraday_key_making::Press::Words(12),
        )),
        FlowPress::Own(faraday_keygen::Press::Making(
            faraday_key_making::Press::Way(faraday_key_making::Way::Coins.index()),
        )),
    ] {
        run.touch(&new_key(press));
        settle(&mut run);
    }
    run.fixtures
        .input(&[faraday_fixture_adapters::Scripted::Text(
            faraday_text::Text::of(&"HTT".repeat(43)[..128]),
        )]);
    settle(&mut run);
    run.touch_where(&|p| *p == new_key(FlowPress::continue_hit()));
    settle(&mut run);
    assert!(
        texts(&run)
            .iter()
            .any(|t| t.starts_with("Lock in adds sample ")),
        "the strip's line names the sample"
    );
    run.touch_where(&|p| *p == new_key(FlowPress::Own(faraday_keygen::Press::Lock)));
    settle(&mut run);
    let twelve: Vec<String> = faraday_samples::SAMPLES
        .keys
        .iter()
        .filter(|k| !k.word.is_empty() && k.count == 12)
        .filter_map(|k| k.plain)
        .map(|fp| faraday_bip::keys::Fingerprint(fp).to_string())
        .collect();
    assert!(
        !loaded_one_of(&run, &twelve).is_empty(),
        "a twelve-word sample key stands in place of the key made"
    );
    assert!(
        texts(&run).iter().any(|t| t.starts_with("Added sample ")),
        "the strip says what was added"
    );
}

/// Invariant: In Faraday Demo, Make codex32 shares says in the strip which sample Practice puts in place of the strings once the entry is done.
/// Regression: The cards after the entry said nothing of the swap, so the sample's strings looked like the person's own.
/// Owner: app
#[test]
fn make_codex32_shares_says_which_sample_stands_in_for_its_strings() {
    let mut run = wide_recording();
    on_the_codex32_entry(&mut run);
    run.touch_where(&use_a_sample);
    settle(&mut run);
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Next));
    settle(&mut run);
    assert!(
        texts(&run)
            .iter()
            .any(|t| t.starts_with("Practice puts sample ")
                && t.ends_with(" in place of these strings")),
        "the strip's line names the sample: {:?}",
        texts(&run)
    );
}

/// A press of My seed makes my wallet's flow, as the strip or a card sends it.
fn seed_check(p: faraday_seed_checks::Press) -> Press {
    Press::App(faraday_online::Press::Device(
        faraday_device::Press::Checks(faraday_checks_area::Press::SeedChecks(FlowPress::Own(p))),
    ))
}

/// Invariant: In Faraday Demo, My seed makes my wallet's passphrase card, once a passphrase is added, hands Use faraday to the strip: a press fills the pair with the sample passphrase, drawn plain, and the aid goes.
/// Regression: The seed check's passphrase pair had no aid, so Practice's passphrase had to be typed there, or the strip's press filled one field only.
/// Owner: app
#[test]
fn my_seed_makes_my_wallets_passphrase_takes_use_faraday() {
    let mut run = wide_recording();
    open_tool(&mut run, faraday_kernel::Tool::SeedCheck);
    run.touch_where(&|p| {
        *p == seed_check(faraday_seed_checks::Press::Ways(
            faraday_ways_in::Press::Form(faraday_forms::Form::Words.code()),
        ))
    });
    settle(&mut run);
    run.fixtures.input(&[faraday_fixture_adapters::Scripted::Text(
        faraday_text::Text::of(
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        ),
    )]);
    settle(&mut run);
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Device(
            faraday_device::Press::Checks(faraday_checks_area::Press::SeedChecks(
                FlowPress::continue_hit(),
            )),
        ))
    });
    settle(&mut run);
    run.touch_where(&|p| *p == seed_check(faraday_seed_checks::Press::AddPass));
    settle(&mut run);
    let aid = |p: &Press| *p == seed_check(faraday_seed_checks::Press::UseFaraday);
    assert!(
        drawn(&run, &aid),
        "the passphrase pair hands Use faraday to the strip"
    );
    run.touch_where(&aid);
    settle(&mut run);
    assert!(!drawn(&run, &aid), "the pair is filled: the aid goes");
    assert!(
        texts(&run).iter().filter(|t| *t == "faraday").count() >= 1,
        "the sample passphrase is plain on screen"
    );
}

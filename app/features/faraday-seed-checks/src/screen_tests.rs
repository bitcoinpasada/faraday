//! The cards as a person sees them: each press here is a button or a row the presented screen
//! draws, and what is read is what the screen shows.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{Feature, ScanFor, route};
use faraday_organisms::content::Block;
use faraday_organisms::{Offered, WordGridModel};
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use crate::flow::step;
use crate::tests::{Begun, blank};
use crate::{Field, Msg, Out, Own, SeedChecks, State, Step};
use faraday_present::PressOf;

const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const BIP84_ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
const BIP84_RECEIVE: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";

/// What the screen draws that a person presses (label, what a press offers) or reads (label and
/// value).
pub(crate) struct Drawn {
    pub(crate) controls: Vec<(String, Offered<PressOf<SeedChecks>>)>,
    pub(crate) facts: Vec<(String, String)>,
    /// The words in the grid's cells, in place order, and the headings drawn.
    cells: Vec<(String, String)>,
    pub(crate) headings: Vec<String>,
    /// The refusal lines, in the error role under what they refuse.
    pub(crate) refused: Vec<String>,
    /// The fields drawn: the label and the text in view.
    pub(crate) fields: Vec<(String, String)>,
    /// The lines in the good tone, the error tone and the warning tone.
    pub(crate) good: Vec<String>,
    pub(crate) lost: Vec<String>,
    pub(crate) cautions: Vec<String>,
    /// The words drawn in the wrong tone, and the cell the caret stands in.
    wrong: Vec<String>,
    caret: Option<usize>,
    /// The codes shown: the caption and the side in modules.
    codes: Vec<(String, usize)>,
    /// The seed words drawn in the cells and the pills that are not marked secret.
    exposed: Vec<String>,
}

pub(crate) fn drawn(state: &State, view: &TestView) -> Drawn {
    view.showing(|view, show| {
        let card = ShowFlow::card(state.inner(), view, show);
        let mut d = Drawn {
            controls: Vec::new(),
            facts: Vec::new(),
            cells: Vec::new(),
            headings: Vec::new(),
            refused: Vec::new(),
            wrong: Vec::new(),
            caret: None,
            codes: Vec::new(),
            exposed: Vec::new(),
            fields: Vec::new(),
            good: Vec::new(),
            lost: Vec::new(),
            cautions: Vec::new(),
        };
        for b in &card.0 {
            match b {
                Block::Buttons(items) => d.controls.extend(
                    items
                        .iter()
                        .map(|i| (i.label.as_str().to_owned(), i.offered.clone())),
                ),
                Block::Rows(rows) => d.controls.extend(
                    rows.iter()
                        .map(|r| (r.headline.as_str().to_owned(), r.offered.clone())),
                ),
                Block::Fact { label, value, .. } => d
                    .facts
                    .push((label.as_str().to_owned(), value.as_str().to_owned())),
                // An address that opens its code is a fact and a control.
                Block::Address(m, offered) => {
                    d.facts
                        .push((m.label.as_str().to_owned(), m.address.as_str().to_owned()));
                    if !m.label.as_str().is_empty() {
                        d.controls
                            .push((m.label.as_str().to_owned(), offered.clone()));
                    }
                }
                Block::Words(WordGridModel::Listed(words)) => d.cells.extend(
                    words
                        .iter()
                        .map(|w| (w.number.as_str().to_owned(), w.word.as_str().to_owned())),
                ),
                Block::Words(WordGridModel::Cells { cells, pills, .. }) => {
                    d.cells.extend(
                        cells
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| !c.word.as_str().is_empty())
                            .map(|(k, c)| ((k + 1).to_string(), c.word.as_str().to_owned())),
                    );
                    d.wrong.extend(
                        cells
                            .iter()
                            .filter(|c| matches!(c.tone, faraday_organisms::Tone::Wrong))
                            .map(|c| c.word.as_str().to_owned()),
                    );
                    d.exposed.extend(
                        cells
                            .iter()
                            .filter(|c| !c.word.as_str().is_empty() && !c.word.is_secret())
                            .map(|c| c.word.as_str().to_owned()),
                    );
                    d.caret = cells.iter().position(|c| c.caret.is_some());
                    d.exposed.extend(
                        pills
                            .iter()
                            .filter(|p| !p.word.is_secret())
                            .map(|p| p.word.as_str().to_owned()),
                    );
                    d.controls.extend(
                        pills
                            .iter()
                            .map(|p| (p.word.as_str().to_owned(), Offered::Yes(p.press.clone()))),
                    );
                }
                Block::Part(faraday_organisms::content::Organism::WaysIn(w)) => d.controls.extend(
                    w.first
                        .iter()
                        .chain(&w.others)
                        .map(|i| (i.label.as_str().to_owned(), Offered::Yes(i.press.clone()))),
                ),
                Block::Code(q) => d.codes.push((q.caption.as_str().to_owned(), q.code.size())),
                Block::Heading(h) => d.headings.push(h.as_str().to_owned()),
                Block::Refused(r) => d.refused.push(r.as_str().to_owned()),
                Block::Field(m) => d.fields.push((
                    m.label
                        .as_ref()
                        .map_or_else(String::new, |l| l.as_str().to_owned()),
                    m.text.as_str().to_owned(),
                )),
                Block::Good(c) => d.good.push(c.text.as_str().to_owned()),
                Block::Lost(c) => d.lost.push(c.text.as_str().to_owned()),
                Block::Caution(c) => d.cautions.push(c.text.as_str().to_owned()),
                _ => {}
            }
        }
        // The step's ways on, which the fill draws under the card's blocks, each offered as the
        // one gate offers it.
        for (label, press) in ShowFlow::ways_on(
            state.inner(),
            faraday_kernel::StepFlow::at(state.inner()),
            view,
            show,
        ) {
            let offered = match <SeedChecks as Feature>::refuses(
                state,
                &Msg::Own(press.clone().into()),
                view,
            ) {
                None => Offered::Yes(faraday_present::FlowPress::Own(press)),
                Some(_) => Offered::No,
            };
            d.controls.push((label.to_owned(), offered));
        }
        // The step's own refusal, which the fill stands at the step's foot.
        if let Some(line) = ShowFlow::failure(state.inner(), view, show) {
            d.refused.push(match line {
                faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
                faraday_kernel::Line::Fixed(t) => t.to_owned(),
            });
        }
        // The container's Continue stands last, as it does on the screen.
        if let Some(b) = faraday_present::onward_button(state.inner(), view, show) {
            d.controls.push((b.label.as_str().to_owned(), b.offered));
        }
        d
    })
}

/// Presses what the screen labels `label`; false where it is dimmed or not offered.
pub(crate) fn tap(state: &mut State, view: &TestView, label: &str) -> bool {
    let found = drawn(state, view)
        .controls
        .into_iter()
        .find(|(l, _)| l == label);
    let Some(found) = found else {
        panic!("no control {label} on the screen");
    };
    match found.1 {
        Offered::Yes(p) => {
            let _ = seen(route::<SeedChecks>(state, Msg::from(p), &view.ctx()));
            true
        }
        Offered::Refused(..) | Offered::No => false,
    }
}

/// A row of Your choices, which the step-flow template draws for each card and offers where the
/// one gate lets it: pressed here as the message it sends.
pub(crate) fn choose(state: &mut State, view: &TestView, step: Step) -> bool {
    let msg = Msg::Open(step);
    if <SeedChecks as Feature>::refuses(state, &msg, &view.ctx().view).is_some() {
        return false;
    }
    let _ = seen(<SeedChecks as Feature>::update(state, msg, &view.ctx()));
    true
}

pub(crate) fn type_in(state: &mut State, text: &str, view: &TestView) {
    for c in text.chars() {
        let _ = seen(<SeedChecks as Feature>::update(
            state,
            Msg::Own(Own::Key(
                Field::Words,
                Typed {
                    key: Key::Char(c),
                    by: KeyBy::Hardware,
                },
            )),
            &view.ctx(),
        ));
    }
}

pub(crate) fn begun(view: &TestView, for_check: bool) -> State {
    let mut s = blank(view);
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::Begin { for_check }),
        &view.ctx(),
    ));
    s
}

pub(crate) fn fact<'a>(d: &'a Drawn, label: &str) -> Option<&'a str> {
    d.facts
        .iter()
        .find(|(l, _)| l == label)
        .map(|(_, v)| v.as_str())
}

/// Invariant: A person gets from the words to the Result by pressing what each card draws: Type the words, Continue, No passphrase and an account, and the Result shows the published xpub and receive address; the other spelling of the xpub is a button of the Result.
/// Regression: A card's control is drawn with a press the flow does not take, or not drawn, so the flow cannot be worked from the screen.
/// Owner: app
#[test]
fn the_flow_is_worked_from_what_each_card_draws() {
    let view = TestView::device().with_selftest_passed();
    let mut s = begun(&view, false);
    assert!(tap(&mut s, &view, EN.entry_type_the_words));
    type_in(&mut s, ABOUT, &view);
    assert!(tap(&mut s, &view, EN.seed_check_continue));
    assert!(tap(&mut s, &view, EN.seed_check_no_passphrase));
    assert!(tap(&mut s, &view, EN.explore_native_segwit));
    let d = drawn(&s, &view);
    assert_eq!(fact(&d, EN.seed_check_xpub), Some(BIP84_ZPUB));
    assert_eq!(fact(&d, EN.seed_check_receive), Some(BIP84_RECEIVE));
    assert!(tap(&mut s, &view, "xpub"));
    let plain = drawn(&s, &view);
    assert!(fact(&plain, EN.seed_check_xpub).is_some_and(|x| x.starts_with("xpub")));
}

/// A 2 of 2 setup of BIP 129's two signers' keys (`tools/vectors/bip129/`).
pub(crate) const SETUP: &str = "wsh(sortedmulti(2,[1cf0bf7e/48'/0'/0'/2']xpub6FL8FhxNNUVnG64YurPd16AfGyvFLhh7S2uSsDqR3Qfcm6o9jtcMYwh6DvmcBF9qozxNQmTCVvWtxLpKTnhVLN3Pgnu2D3pAoXYFgVyd8Yz/0/*,[4fc1dd4a/48'/0'/0'/2']xpub6EebMbEps7ZcV3FYEnddRsvrFWDrt2tiPmCeM7pPXQEmphvq9ZfJ1LWFUDjf3vxCeBuPrfyGrMazWUsYsetrnHatQZVLJH7LsgCjtMqdzgj/0/*))";

/// The Setup card's Scan pressed, which asks the scanner for a wallet, and `text` read by it.
pub(crate) fn setup_scanned(s: &mut State, view: &TestView, text: &str) {
    let found = drawn(s, view)
        .controls
        .into_iter()
        .find(|(l, _)| l == EN.mscheck_scan)
        .map(|(_, o)| o);
    let Some(Offered::Yes(p)) = found else {
        panic!("no Scan on the Setup card");
    };
    let fx = seen(<SeedChecks as Feature>::update(
        s,
        Msg::from(p),
        &view.ctx(),
    ));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Scan(ScanFor::MultisigSetup)]
    ));
    let _ = seen(<SeedChecks as Feature>::update(
        s,
        Msg::Own(Own::Scanned(SecretText::of(text))),
        &view.ctx(),
    ));
}

/// Invariant: A setup scanned on the Setup card that holds a private key is refused with its line and the Setup card stays open with nothing taken; a setup of several keys scanned is taken and the Result opens.
/// Regression: A scanned private key went on to the Result as a setup, or a refused setup left its line nowhere.
/// Owner: app
#[test]
fn a_scanned_setup_is_read_and_a_refused_one_draws_its_line() {
    let view = TestView::device().with_selftest_passed();
    let mut s = begun(&view, true);
    let private = format!(
        "wsh(sortedmulti(1,{}))",
        "xprv".to_owned() + &"9".repeat(120)
    );
    setup_scanned(&mut s, &view, &private);
    assert_eq!(s.flow().map(|f| f.open), Some(step::SETUP));
    assert_eq!(drawn(&s, &view).refused, [EN.mscheck_private]);
    setup_scanned(&mut s, &view, SETUP);
    assert_eq!(s.flow().map(|f| f.open), Some(step::RESULT));
    assert!(drawn(&s, &view).refused.is_empty());
}

/// The Seed card's Scan pressed, which asks the scanner for a key, and `text` read by it.
pub(crate) fn seed_scanned(s: &mut State, view: &TestView, text: &str) {
    let found = drawn(s, view)
        .controls
        .into_iter()
        .find(|(l, _)| l == EN.seed_check_scan)
        .map(|(_, o)| o);
    let Some(Offered::Yes(p)) = found else {
        panic!("no Scan on the Seed card");
    };
    let fx = seen(<SeedChecks as Feature>::update(
        s,
        Msg::from(p),
        &view.ctx(),
    ));
    assert!(matches!(fx.outs.as_slice(), [Out::Scan(ScanFor::Key)]));
    let _ = seen(<SeedChecks as Feature>::update(
        s,
        Msg::Own(Own::Scanned(SecretText::of(text))),
        &view.ctx(),
    ));
}

/// Invariant: A codex32 secret scanned on the Seed card is read as its master seed (BIP 93's first vector) and skips the Passphrase card: My seed makes my wallet opens its Account card; Check a multisig setup works out its answer, drops the seed and opens its Result. A codex32 share scanned alone goes into the codex32 form, the Seed card stays open and no key is held.
/// Regression: A codex32 string scanned here was read as seed words and refused, or a share alone was taken as a key.
/// Owner: app
#[test]
fn a_scanned_codex32_secret_is_its_master_seed_and_a_share_alone_is_no_key() {
    // BIP 93's first test vector: the secret, and the master seed it carries.
    const SECRET: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
    const SEED: [u8; 16] = [
        0x31, 0x8c, 0x63, 0x18, 0xc6, 0x31, 0x8c, 0x63, 0x18, 0xc6, 0x31, 0x8c, 0x63, 0x18, 0xc6,
        0x31,
    ];
    // BIP 93's second vector: share A of a 2-of-n set, too few alone.
    const SHARE: &str = "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM";
    let view = TestView::device().with_selftest_passed();
    let fingerprint =
        faraday_keys::identity::fingerprint_of_seed(faraday_app_test::test_compute(), &SEED)
            .expect("a key");
    for for_check in [false, true] {
        let seed_card = || {
            let mut s = begun(&view, for_check);
            if for_check {
                setup_scanned(&mut s, &view, SETUP);
                assert!(tap(&mut s, &view, EN.mscheck_check_seed));
            }
            s
        };
        let mut s = seed_card();
        seed_scanned(&mut s, &view, SHARE);
        assert_eq!(s.flow().map(|f| f.open), Some(step::SEED));
        assert!(
            drawn(&s, &view)
                .headings
                .contains(&EN.entry_form_count_one.to_owned())
        );
        assert!(s.flow().is_some_and(|f| f.keys.check_facts().is_none()));

        let mut s = seed_card();
        seed_scanned(&mut s, &view, SECRET);
        // The check's seed is dropped once its answer is worked out; My seed makes my wallet
        // holds it for its Account card.
        assert_eq!(
            s.flow()
                .and_then(|f| f.keys.check_facts())
                .map(|x| x.fingerprint),
            (!for_check).then_some(fingerprint)
        );
        assert_eq!(
            s.flow().map(|f| f.open_card()),
            Some(if for_check {
                step::RESULT
            } else {
                step::ACCOUNT
            })
        );
        assert!(drawn(&s, &view).refused.is_empty());
    }
}

/// Invariant: Scan a SeedQR asks for a scan once and its answer is read once: a second answer, or one with no ask waiting, changes nothing.
/// Regression: A scan answer that arrives late (after Back, a stop or a lock) opens a key nobody asked for.
/// Owner: app
#[test]
fn a_scan_answer_is_read_once_and_only_when_asked() {
    let view = TestView::device().with_selftest_passed();
    let mut s = begun(&view, false);
    let words = || Msg::Own(Own::Scanned(SecretText::of(ABOUT)));
    // No ask waiting: dropped.
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        words(),
        &view.ctx(),
    ));
    assert_eq!(s.flow().map(|f| f.open), Some(step::SEED));
    assert!(s.flow().is_some_and(|f| f.facts.is_none()));
    // Asked from the Seed card.
    let label = EN.seed_check_scan;
    let found = drawn(&s, &view)
        .controls
        .into_iter()
        .find(|(l, _)| l == label)
        .map(|(_, o)| o);
    let Some(Offered::Yes(p)) = found else {
        panic!("no Scan on the Seed card");
    };
    let fx = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::from(p),
        &view.ctx(),
    ));
    assert!(matches!(fx.outs.as_slice(), [Out::Scan(ScanFor::Key)]));
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        words(),
        &view.ctx(),
    ));
    assert_eq!(s.flow().map(|f| f.open), Some(step::PASSPHRASE));
    // The answer was taken: a second one, after Another seed, is dropped.
    assert!(choose(&mut s, &view, Step::Seed));
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        words(),
        &view.ctx(),
    ));
    assert_eq!(s.flow().map(|f| f.open), Some(step::SEED));
}

/// Invariant: Words typed on the computer's keys land in the grid's numbered cells in their places, the caret stands in the cell of the word being typed, a word the list does not hold is drawn in the wrong tone, and the words the typing can become are offered as pills.
/// Regression: The Seed card draws no cell or draws a word in the wrong place, so a person cannot see which place they are in or that a word is misspelt.
/// Owner: app
#[test]
fn a_word_typed_lands_in_its_cell() {
    let view = TestView::device().with_selftest_passed();
    let mut s = begun(&view, false);
    assert!(tap(&mut s, &view, EN.entry_type_the_words));
    type_in(&mut s, "abandon aba", &view);
    let d = drawn(&s, &view);
    assert_eq!(
        d.cells,
        vec![
            ("1".to_owned(), "abandon".to_owned()),
            ("2".to_owned(), "aba".to_owned())
        ]
    );
    assert_eq!(d.caret, Some(1));
    assert!(d.controls.iter().any(|(label, _)| label == "abandon"));
    type_in(&mut s, "ndon zzzz ", &view);
    let d = drawn(&s, &view);
    assert_eq!(d.cells.len(), 3);
    assert_eq!(d.wrong, vec!["zzzz".to_owned()]);
    assert_eq!(d.caret, Some(3), "the caret is in the next, empty cell");
}

/// Invariant: The Result's xpub and first receive address each have a code a press shows under the facts, the receive address's smaller than the xpub's; a code does not outlast the account it was made for.
/// Regression: No press opens a code, or the code is made from the other value, or it stays on the Result of an account that was left.
/// Owner: app
#[test]
fn the_results_codes_are_shown_by_a_press_and_dropped_with_the_account() {
    let view = TestView::device().with_selftest_passed();
    let mut s = begun(&view, false);
    assert!(tap(&mut s, &view, EN.entry_type_the_words));
    type_in(&mut s, ABOUT, &view);
    assert!(tap(&mut s, &view, EN.seed_check_continue));
    assert!(tap(&mut s, &view, EN.seed_check_no_passphrase));
    assert!(tap(&mut s, &view, EN.explore_native_segwit));
    assert!(drawn(&s, &view).codes.is_empty());
    assert!(tap(&mut s, &view, EN.seed_check_xpub_code));
    let xpub = drawn(&s, &view).codes;
    assert_eq!(xpub.len(), 1);
    assert_eq!(xpub[0].0, EN.seed_check_xpub_code);
    assert!(tap(&mut s, &view, EN.seed_check_receive_code));
    let receive = drawn(&s, &view).codes;
    assert_eq!(receive.len(), 1);
    assert_eq!(receive[0].0, EN.seed_check_receive_code);
    assert!(receive[0].1 < xpub[0].1);
    assert!(tap(&mut s, &view, EN.seed_check_another_account));
    assert!(tap(&mut s, &view, EN.explore_native_segwit));
    assert!(drawn(&s, &view).codes.is_empty());
}

/// Starts the flow and takes `ABOUT` through the candidate pills, each word
/// by its first letters.
fn keyed_taken(view: &TestView) -> State {
    let mut s = blank(view);
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::Begin { for_check: false }),
        &view.ctx(),
    ));
    assert!(tap(&mut s, view, EN.entry_type_the_words));
    for word in ABOUT.split(' ') {
        type_in(&mut s, &word[..4.min(word.len())], view);
        assert!(tap(&mut s, view, word), "no pill for {word}");
    }
    s
}

/// Invariant: The seed words taken in the cells and the candidate pills are drawn marked secret, so a kept copy of the frame is refused.
/// Regression: The grid drew the words as plain text, so the frame under a sheet or a page turn kept eleven seed words unmarked.
/// Owner: app
#[test]
fn the_grids_words_and_pills_are_drawn_secret() {
    let view = TestView::device().with_selftest_passed();
    let mut s = blank(&view);
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::Begin { for_check: false }),
        &view.ctx(),
    ));
    assert!(tap(&mut s, &view, EN.entry_type_the_words));
    type_in(&mut s, "aband", &view);
    let d = drawn(&s, &view);
    assert!(d.controls.iter().any(|(l, _)| l == "abandon"));
    assert!(d.exposed.is_empty(), "pills drawn plain: {:?}", d.exposed);
    assert!(tap(&mut s, &view, "abandon"));
    let d = drawn(&s, &view);
    assert_eq!(d.cells.len(), 1);
    assert!(d.exposed.is_empty(), "cells drawn plain: {:?}", d.exposed);
}

/// Invariant: The Seed card with an empty box among its words does not go on, and says which box is empty.
/// Regression: The words left were read as the seed, or the card stayed with nothing said.
/// Owner: app
#[test]
fn an_empty_box_among_the_words_is_said_on_the_seed_card() {
    let view = TestView::device().with_selftest_passed();
    let mut s = begun(&view, false);
    assert!(tap(&mut s, &view, EN.entry_type_the_words));
    type_in(&mut s, ABOUT, &view);
    type_in(&mut s, " ", &view);
    let own = |s: &mut State, own: Own| {
        let _ = seen(<SeedChecks as Feature>::update(
            s,
            Msg::Own(own),
            &view.ctx(),
        ));
    };
    // The end of the fifth word, `abandon` as the ten beside it.
    own(&mut s, Own::Press(crate::Press::WordsAt(5 * 8 - 1)));
    for _ in 0.."abandon".len() {
        let by = KeyBy::Hardware;
        let key = Key::Backspace;
        own(&mut s, Own::Key(Field::Words, Typed { key, by }));
    }
    assert!(tap(&mut s, &view, EN.seed_check_continue));
    let empty = faraday_text::Text::fill(EN.forms_word_box_empty, &["5"]);
    assert_eq!(drawn(&s, &view).refused, [empty.as_str().to_owned()]);
    assert!(s.flow().is_some_and(|f| f.open == step::SEED));
}

/// Invariant: After the words of a seed are taken by their pills, read and Another seed is pressed, the next seed's words are offered as pills too.
/// Regression: Another seed kept the caret or the words of the one before, so the second seed could not be typed by touch.
/// Owner: app
#[test]
fn the_next_seed_is_typed_by_its_pills_too() {
    let view = TestView::device().with_selftest_passed();
    let mut s = keyed_taken(&view);
    assert!(tap(&mut s, &view, EN.seed_check_continue));
    assert!(tap(&mut s, &view, EN.seed_check_no_passphrase));
    assert!(tap(&mut s, &view, EN.explore_native_segwit));
    assert!(tap(&mut s, &view, EN.seed_check_another_seed));
    assert!(tap(&mut s, &view, EN.entry_type_the_words));
    type_in(&mut s, "aband", &view);
    assert!(tap(&mut s, &view, "abandon"), "no pill for another seed");
}

/// Invariant: In Practice the words of a seed that is not a sample give no key: the Passphrase card stays, with a refusal.
/// Regression: The check's own key store was not told of Practice, so a real seed typed there was read.
/// Owner: app
#[test]
fn practice_reads_no_seed_that_is_not_a_sample() {
    let view = TestView::demo().with_selftest_passed();
    let mut s = crate::tests::opened(&view);
    assert!(tap(&mut s, &view, EN.seed_check_no_passphrase));
    let f = s.flow().unwrap();
    assert!(f.facts.is_none() && f.keys.check_facts().is_none());
    assert_eq!(f.open, step::PASSPHRASE);
    assert_eq!(drawn(&s, &view).refused.len(), 1);
}

/// Invariant: With a stick in, no key is read from the words taken before it came: the refusal is the stick's.
/// Regression: The check's own key store was not told of the stick, so a seed was read beside it.
/// Owner: app
#[test]
fn no_seed_is_read_with_a_stick_in() {
    let none = TestView::device().with_selftest_passed();
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut s = crate::tests::opened(&none);
    assert!(tap(&mut s, &stick, EN.seed_check_no_passphrase));
    let f = s.flow().unwrap();
    assert!(f.facts.is_none() && f.keys.check_facts().is_none());
    assert!(matches!(
        f.problem,
        Some(crate::flow::Problem::Keys(
            faraday_keys::Refusal::StickAttached(_)
        ))
    ));
}

/// Invariant: Every way in the Seed card draws, under Other forms too, does what it says: it opens an entry, or asks for the scanner.
/// Regression: A form the card draws is left out of the ones its press takes, as the Krux code is no form of typed parts, so its row does nothing.
/// Owner: app
#[test]
fn every_way_the_seed_card_draws_opens_an_entry() {
    let view = TestView::device().with_selftest_passed();
    let ways: Vec<String> = drawn(&begun(&view, false), &view)
        .controls
        .into_iter()
        .map(|(l, _)| l)
        .filter(|l| l != EN.seed_check_continue)
        .collect();
    assert!(ways.len() > 1);
    for way in ways {
        let mut s = begun(&view, false);
        assert!(tap(&mut s, &view, &way), "{way}");
        assert!(s.flow().is_some_and(|f| f.typing || f.scanning), "{way}");
    }
}

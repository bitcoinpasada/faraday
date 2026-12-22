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
                Block::Words(WordGridModel::Cells {
                    cells, candidates, ..
                }) => {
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
                    if !candidates.as_str().is_empty() {
                        d.headings.push(candidates.as_str().to_owned());
                    }
                }
                Block::Words(WordGridModel::Pills { words, .. }) => {
                    d.exposed.extend(
                        words
                            .iter()
                            .filter(|p| !p.word.is_secret())
                            .map(|p| p.word.as_str().to_owned()),
                    );
                    d.controls.extend(
                        words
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
        Msg::Own(Own::Begin {
            for_check,
            on_keys: false,
        }),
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

/// Invariant: A header of an answered card is a row of the screen: pressing the Account card's header from the Result opens the Account card again and the Result is no longer drawn.
/// Regression: The header is drawn with no press, or the press leaves the later card on show with the old account's key.
/// Owner: app
#[test]
fn an_answered_header_goes_back_and_drops_the_result() {
    let view = TestView::device().with_selftest_passed();
    let mut s = blank(&view);
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::OpenFile {
            words: Some(SecretText::of(ABOUT)),
            on_keys: false,
        }),
        &view.ctx(),
    ));
    assert!(tap(&mut s, &view, EN.seed_check_no_passphrase));
    assert!(tap(&mut s, &view, EN.explore_native_segwit));
    assert!(fact(&drawn(&s, &view), EN.seed_check_xpub).is_some());
    assert!(choose(&mut s, &view, Step::Account));
    let d = drawn(&s, &view);
    assert!(fact(&d, EN.seed_check_xpub).is_none());
    assert!(d.controls.iter().any(|(l, _)| l == EN.explore_taproot));
    assert!(s.flow().is_some_and(|f| f.made.is_none()));
}

/// Invariant: With a stick in the way the Add a passphrase button is drawn dimmed with its refusal, and No passphrase stays a press.
/// Regression: The passphrase fields are offered while a stick that can read the device's memory is in.
/// Owner: app
#[test]
fn a_stick_dims_the_passphrase_button() {
    let none = TestView::device().with_selftest_passed();
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut s = blank(&none);
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::OpenFile {
            words: Some(SecretText::of(ABOUT)),
            on_keys: false,
        }),
        &none.ctx(),
    ));
    let d = drawn(&s, &stick);
    let add = d
        .controls
        .iter()
        .find(|(l, _)| l == EN.seed_check_add_passphrase)
        .map(|(_, o)| o);
    assert!(matches!(add, Some(Offered::Refused(..))));
    let plain = d
        .controls
        .iter()
        .find(|(l, _)| l == EN.seed_check_no_passphrase)
        .map(|(_, o)| o);
    assert!(matches!(plain, Some(Offered::Yes(_))));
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

/// Invariant: Check a multisig setup's Check a seed against it asks for the seed and the passphrase as steps after the Result, which read "Step 2 of 2" as the Result does, then comes back to the Result with the answer and offers no account; Done leaves.
/// Regression: The check's seed questions went on to My seed makes my wallet's Account card and Result, which its page never reads.
/// Owner: app
#[test]
fn a_seed_checked_against_a_setup_comes_back_to_its_result() {
    let view = TestView::device().with_selftest_passed();
    let mut s = begun(&view, true);
    setup_scanned(&mut s, &view, SETUP);
    let step_two = format!("{}: Step 2 of 2", EN.mscheck_title);
    assert!(heading_texts(&s, &view).contains(&step_two));
    assert!(tap(&mut s, &view, EN.mscheck_check_seed));
    // The seed's questions are of a flow inside this one: they do not add to the count.
    assert!(heading_texts(&s, &view).contains(&step_two));
    assert!(tap(&mut s, &view, EN.entry_type_the_words));
    type_in(&mut s, ABOUT, &view);
    assert!(tap(&mut s, &view, EN.seed_check_continue));
    assert!(heading_texts(&s, &view).contains(&step_two));
    assert!(tap(&mut s, &view, EN.seed_check_no_passphrase));
    let d = drawn(&s, &view);
    assert_eq!(s.flow().map(|f| f.open_card()), Some(step::RESULT));
    assert!(
        d.lost.iter().any(|l| l == EN.app_not_wallet_key),
        "{:?}",
        d.lost
    );
    assert!(
        !d.controls
            .iter()
            .any(|(l, _)| l == EN.explore_native_segwit)
    );
    assert!(tap(&mut s, &view, EN.mscheck_done));
    assert!(s.flow().is_none());
}

/// The texts the page draws, its container's heading among them.
fn heading_texts(state: &State, view: &TestView) -> Vec<String> {
    view.showing(|v, show| {
        let model = faraday_present::fill(state, v, show);
        faraday_app_test::texts_of((1000, 700), |ui| {
            <SeedChecks as faraday_present::Page>::draw(&model, ui)
        })
    })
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

/// The line Your choices draws for the card answered by `a`.
fn chosen(s: &State, view: &TestView, a: crate::Answer) -> String {
    view.showing(|_, show| match ShowFlow::choice(s.inner(), &a, show).line {
        faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
        faraday_kernel::Line::Fixed(t) => t.to_owned(),
    })
}

/// Invariant: A codex32 secret scanned on the Seed card is read as its master seed (BIP 93's first vector) and skips the Passphrase card, the Seed and Passphrase rows closed on the seed's fingerprint: My seed makes my wallet opens its Account card; Check a multisig setup works out its answer, drops the seed and opens its Result. A codex32 share scanned alone goes into the codex32 form, the Seed card stays open and no key is held.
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
    let closed = format!("Fingerprint {fingerprint}");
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
        assert_eq!(chosen(&s, &view, crate::Answer::Words), closed);
        assert_eq!(chosen(&s, &view, crate::Answer::Key), closed);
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

/// Invariant: Words typed on the computer's keys land in the grid's numbered cells in their places, the caret stands in the cell of the word being typed, a word the list does not hold is drawn in the wrong tone, the words the typing can become are a line under the grid, and a count chip pressed is a press the screen takes.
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
    assert!(d.headings.iter().any(|h| h.contains("abandon")));
    type_in(&mut s, "ndon zzzz ", &view);
    let d = drawn(&s, &view);
    assert_eq!(d.cells.len(), 3);
    assert_eq!(d.wrong, vec!["zzzz".to_owned()]);
    assert_eq!(d.caret, Some(3), "the caret is in the next, empty cell");
    assert!(tap(&mut s, &view, &format!("{} words", 15)));
}

/// Invariant: On the word keyboard the keys typed stand in the next word's cell, and a candidate the screen offers is a pill: pressing it puts that word in the cell.
/// Regression: The candidate pills are drawn with a press the grid does not take, or the chosen word lands in no cell.
/// Owner: app
#[test]
fn a_candidate_chosen_lands_in_its_cell() {
    let view = TestView::device().with_selftest_passed();
    let mut s = blank(&view);
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::Begin {
            for_check: false,
            on_keys: true,
        }),
        &view.ctx(),
    ));
    assert!(tap(&mut s, &view, EN.entry_type_the_words));
    type_in(&mut s, "aband", &view);
    assert_eq!(
        drawn(&s, &view).cells,
        vec![("1".to_owned(), "aband".to_owned())]
    );
    assert!(tap(&mut s, &view, "abandon"));
    assert_eq!(
        drawn(&s, &view).cells,
        vec![("1".to_owned(), "abandon".to_owned())]
    );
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

/// Starts the flow on the word keyboard and takes `ABOUT` through the candidate pills, each word
/// by its first letters.
fn keyed_taken(view: &TestView) -> State {
    let mut s = blank(view);
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::Begin {
            for_check: false,
            on_keys: true,
        }),
        &view.ctx(),
    ));
    assert!(tap(&mut s, view, EN.entry_type_the_words));
    for word in ABOUT.split(' ') {
        type_in(&mut s, &word[..4.min(word.len())], view);
        assert!(tap(&mut s, view, word), "no pill for {word}");
    }
    s
}

/// Invariant: On the word keyboard the seed words taken in the cells and the candidate pills are drawn marked secret, so a kept copy of the frame is refused.
/// Regression: The keyed grid drew the words as plain text, so the frame under a sheet or a page turn kept eleven seed words unmarked.
/// Owner: app
#[test]
fn the_keyed_grids_words_and_pills_are_drawn_secret() {
    let view = TestView::device().with_selftest_passed();
    let mut s = blank(&view);
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::Begin {
            for_check: false,
            on_keys: true,
        }),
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

/// Invariant: A person who began on the word keyboard still has it for the next seed: after the words are taken, read and Another seed is pressed, and after a step back to the Seed card, candidates are offered as pills.
/// Regression: Taking the words rebuilt the grid on the computer's keys, so the second seed could not be typed on the word keyboard.
/// Owner: app
#[test]
fn the_word_keyboard_is_kept_for_the_next_seed() {
    let view = TestView::device().with_selftest_passed();
    let mut s = keyed_taken(&view);
    assert!(tap(&mut s, &view, EN.seed_check_continue));
    assert!(tap(&mut s, &view, EN.seed_check_no_passphrase));
    assert!(tap(&mut s, &view, EN.explore_native_segwit));
    // A step back to the Seed card.
    assert!(choose(&mut s, &view, Step::Seed));
    assert!(tap(&mut s, &view, EN.entry_type_the_words));
    type_in(&mut s, "aband", &view);
    assert!(tap(&mut s, &view, "abandon"), "no pill after a step back");
    // Another seed.
    let mut s = keyed_taken(&view);
    assert!(tap(&mut s, &view, EN.seed_check_continue));
    assert!(tap(&mut s, &view, EN.seed_check_no_passphrase));
    assert!(tap(&mut s, &view, EN.explore_native_segwit));
    assert!(tap(&mut s, &view, EN.seed_check_another_seed));
    assert!(tap(&mut s, &view, EN.entry_type_the_words));
    type_in(&mut s, "aband", &view);
    assert!(tap(&mut s, &view, "abandon"), "no pill for another seed");
}

/// Invariant: In Practice a seed that is not a sample is refused with the line `main` drew, naming its fingerprint and saying Practice takes only samples, with no placeholder left in it.
/// Regression: The card drew "Not a valid seed: {}" for a valid seed, with the braces unfilled.
/// Owner: app
#[test]
fn practice_refuses_a_seed_that_is_not_a_sample_in_main_words() {
    let view = TestView::demo().with_selftest_passed();
    let mut s = blank(&view);
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::OpenFile {
            words: Some(SecretText::of(ABOUT)),
            on_keys: false,
        }),
        &view.ctx(),
    ));
    assert!(tap(&mut s, &view, EN.seed_check_no_passphrase));
    let d = drawn(&s, &view);
    let line = d
        .refused
        .iter()
        .find(|h| h.contains("Practice takes only samples"))
        .unwrap_or_else(|| panic!("no refusal line in {:?}", d.refused));
    assert!(!line.contains("{}") && !line.starts_with(' '));
}

/// Invariant: With a stick in, reading a seed is refused with the line that names the stick: "Keys load only with no stick attached".
/// Regression: The key store was told an empty noun, so the line read "Keys load only with no  attached".
/// Owner: app
#[test]
fn a_stick_refusal_from_the_key_store_names_the_stick() {
    let none = TestView::device().with_selftest_passed();
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut s = blank(&none);
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::OpenFile {
            words: Some(SecretText::of(ABOUT)),
            on_keys: false,
        }),
        &none.ctx(),
    ));
    assert!(tap(&mut s, &stick, EN.seed_check_no_passphrase));
    let d = drawn(&s, &stick);
    assert!(
        d.refused
            .iter()
            .any(|h| h.contains(EN.medium_stick_inline) && h.contains("attached")),
        "{:?}",
        d.refused
    );
    assert!(d.refused.iter().all(|h| !h.contains("  ")));
}

/// Invariant: Pressing Check my seed's Account rows for BIP-48 and BIP-44 on the published test phrase shows the cosigner key at 48h/0h/0h/2h and the BIP-44 first change address that Bitcoin Core derives from the same phrase (`tools/vectors/seed-check`).
/// Regression: The screen shows a Multisig key at another path, or a change address from the receive chain or another account, so a person compares a wallet against a key Core does not give.
/// Owner: app
#[test]
fn the_result_shows_the_bip48_key_and_bip44_change_address_core_derives() {
    let core: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../tools/vectors/seed-check/vectors.json"
    ))
    .expect("json");
    let text = |a: &str, k: &str| core[a][k].as_str().expect(k).to_owned();
    let view = TestView::device().with_selftest_passed();
    for (label, bip, origin, change) in [
        (EN.catalog_multisig, "bip48", "origin", false),
        (EN.explore_legacy, "bip44", "origin", true),
    ] {
        let mut s = begun(&view, false);
        assert!(tap(&mut s, &view, EN.entry_type_the_words));
        type_in(&mut s, &text_of(&core), &view);
        assert!(tap(&mut s, &view, EN.seed_check_continue));
        assert!(tap(&mut s, &view, EN.seed_check_no_passphrase));
        assert!(tap(&mut s, &view, label));
        // The Result spells a key by its SLIP-132 prefix; the plain xpub is one press away.
        if drawn(&s, &view).controls.iter().any(|(l, _)| l == "xpub") {
            assert!(tap(&mut s, &view, "xpub"));
        }
        let d = drawn(&s, &view);
        assert_eq!(
            fact(&d, EN.seed_check_xpub),
            Some(text(bip, "xpub").as_str())
        );
        assert_eq!(
            fact(&d, EN.seed_check_path),
            Some(format!("m/{}", text(bip, origin)).as_str()),
            "{label}"
        );
        if change {
            assert_eq!(
                fact(&d, EN.seed_check_change_address),
                Some(text(bip, "change").as_str())
            );
        }
    }
}

fn text_of(core: &serde_json::Value) -> String {
    core["phrase"].as_str().expect("phrase").to_owned()
}

/// Invariant: The first card offers, through the ways-in organism, the ways of its opener that are built here and nothing else: on My seed makes my wallet's Seed card Type the words, Scan a SeedQR and codex32, and under Other forms SLIP-39, Seed XOR and the Krux code; on Check a multisig setup's Setup card its Scan, with Open Files beside it, where no file or wallet is a setup.
/// Regression: The Seed card draws a form whose entry is not built (an extended key, a hex seed), its words and scan go back to buttons of its own, or the multisig check opens on the Seed card with no way to bring a setup.
/// Owner: app
#[test]
fn the_first_card_offers_its_openers_built_ways_and_nothing_else() {
    let view = TestView::device().with_selftest_passed();
    for (for_check, want) in [
        (
            false,
            vec![
                EN.entry_type_the_words,
                EN.seed_check_scan,
                faraday_forms::Form::Codex32.name(),
                faraday_forms::Form::Slip39.name(),
                faraday_forms::Form::Xor.name(),
                faraday_forms::Form::Krux.name(),
            ],
        ),
        (true, vec![EN.mscheck_scan, EN.parts_open_files]),
    ] {
        let s = begun(&view, for_check);
        let labels: Vec<String> = drawn(&s, &view)
            .controls
            .into_iter()
            .map(|(l, _)| l)
            .filter(|l| l != EN.seed_check_continue && !l.is_empty())
            .collect();
        assert_eq!(labels, want, "for_check {for_check}");
        let card = view.showing(|view, show| {
            ShowFlow::card(s.inner(), view, show)
                .0
                .iter()
                .filter(|b| {
                    matches!(
                        b,
                        Block::Part(faraday_organisms::content::Organism::WaysIn(_))
                    )
                })
                .count()
        });
        assert_eq!(card, 1);
    }
}

/// Invariant: Check a multisig setup's own title is in its container's heading, before the step count, and My seed makes my wallet's heading carries the step count alone.
/// Regression: The multisig check drawn with no title of its own, so it reads as My seed makes my wallet.
/// Owner: app
#[test]
fn the_multisig_checks_title_is_in_the_containers_heading() {
    let heading = |for_check: bool| {
        let view = TestView::device().with_selftest_passed();
        let state = begun(&view, for_check);
        view.showing(|v, show| {
            let model = faraday_present::fill(&state, v, show);
            faraday_app_test::texts_of((1000, 700), |ui| {
                <SeedChecks as faraday_present::Page>::draw(&model, ui)
            })
        })
    };
    let multisig = heading(true);
    assert!(
        multisig
            .iter()
            .any(|t| t.starts_with(&format!("{}: Step 1", EN.mscheck_title))),
        "{multisig:?}"
    );
    assert!(heading(false).iter().any(|t| t.starts_with("Step 1 of")));
    assert!(!heading(false).iter().any(|t| t.contains(EN.mscheck_title)));
}

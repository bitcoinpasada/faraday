//! New key from Tools ends on a result card, not a toast: the key's name and fingerprint with no
//! word of its secret, Make a wallet with this key, Another and Done. Walked as a person walks
//! it, by presses on the drawn hits, from Tools through the quiz.

use faraday_key_making::Press as M;
use faraday_keygen::Press as P;
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::{KeysPress, Run, has, new_key_locked_in, open_keys_page, with_the_key_loaded};
use crate::{AppPress, Press};

/// A press on New key's page.
fn new_key(p: FlowPress<faraday_keygen::Step, P>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::KeyGen(p),
    )))
}

fn wallet() -> Press {
    new_key(FlowPress::Own(P::Wallet))
}

fn another() -> Press {
    new_key(FlowPress::Own(P::Another))
}

fn done() -> Press {
    new_key(FlowPress::continue_hit())
}

fn press(run: &mut Run, p: &Press) {
    run.scroll_to(p);
    run.touch(p);
    run.rest();
}

/// Every line of text the page draws, turned from its top to its foot.
fn page_texts(run: &mut Run) -> Vec<String> {
    run.wheel_until(&|_| false, -40);
    let mut seen = run.texts();
    for _ in 0..30 {
        for x in [240, 900] {
            run.input(Input::Wheel {
                at: run.over_the_page(x, 320),
                dx: 0,
                dy: 6,
            });
        }
        run.rest();
        seen.extend(run.texts());
    }
    seen
}

/// The words of the English list among `texts`.
fn bip39_words(texts: &[String]) -> Vec<String> {
    let list: Vec<&str> = (0..2048)
        .map(|i| faraday_bip::bip39::Language::English.word(i))
        .collect();
    texts
        .iter()
        .filter(|t| list.contains(&t.as_str()))
        .cloned()
        .collect()
}

/// A key made from Tools through Lock in, the words written down and the quiz skipped: on the
/// result card, with the words the key was made of as the Words card showed them. A key is loaded
/// first, so the card's key is the one just made.
fn on_the_card() -> (Run, Vec<String>) {
    on_the_card_from([0x5a; 32])
}

/// [`on_the_card`], the key made of the system's randomness `random`.
pub(super) fn on_the_card_from(random: [u8; 32]) -> (Run, Vec<String>) {
    let mut run = with_the_key_loaded();
    // The quiz's order is the system's randomness.
    run.fixtures.randomness(random);
    run.watch_text();
    new_key_locked_in(&mut run);
    let words = bip39_words(&page_texts(&mut run));
    press(&mut run, &done());
    let skip = new_key(FlowPress::Own(P::Making(M::Skip)));
    press(&mut run, &skip);
    press(&mut run, &skip);
    press(&mut run, &done());
    (run, words)
}

/// The fingerprint the page draws: a line of eight hex digits.
fn fingerprint(run: &Run) -> Option<String> {
    run.texts()
        .into_iter()
        .find(|t| t.len() == 8 && t.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Invariant: A key made from Tools ends on a result card after its quiz, with the key's fingerprint, Make a wallet with this key, Another and Done, and not one word of the key.
/// Regression: The quiz's Done ended the flow at once, so the person saw no card and nothing of the key made.
/// Owner: app
#[test]
fn a_key_made_from_tools_ends_on_its_result_card() {
    let (mut run, made_of) = on_the_card();
    assert!(
        made_of.len() >= 12,
        "the Words card showed the key's words: {made_of:?}"
    );
    assert!(
        run.texts()
            .iter()
            .any(|t| t.contains(EN.keygen_result_made)),
        "the card is titled: {:?}",
        run.texts()
    );
    assert!(has(&run, &wallet()), "Make a wallet with this key");
    assert!(has(&run, &another()), "Another");
    assert!(has(&run, &done()), "Done");
    assert!(fingerprint(&run).is_some(), "the key's fingerprint");
    let drawn = page_texts(&mut run);
    assert!(
        !drawn.iter().any(|t| made_of.contains(t)),
        "no word of the key stands on its result card: {drawn:?}"
    );
}

/// Invariant: Make a wallet with this key, on the result card, opens Make a new wallet with the key just made picked, and a New key opened later begins on its Start rather than on the old card.
/// Regression: The card had no such button, so a key made left the person with nothing to do next but the Tools list; or the card stayed behind the wallet's page for the next New key.
/// Owner: app
#[test]
fn make_a_wallet_with_this_key_opens_make_a_new_wallet_on_it() {
    let (mut run, _) = on_the_card();
    let fp = fingerprint(&run).expect("the key's fingerprint");
    press(&mut run, &wallet());
    assert!(!has(&run, &wallet()), "the card is left");
    assert!(
        run.draws_where(|p| matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Create(_)
            )))
        )),
        "Make a new wallet is on show"
    );
    // The key taken is a row under Keys in Your choices: on the small panel its sheet, opened.
    if !run.texts().iter().any(|t| t.contains(&fp)) {
        press(&mut run, &super::create_flow(FlowPress::ChoicesOpen));
        // The sheet scrolls on the small panel: the person turns it until the key's row shows.
        for _ in 0..60 {
            if run.texts().iter().any(|t| t.contains(&fp)) {
                break;
            }
            run.input(Input::Wheel {
                at: faraday_port::values::Point { x: 240, y: 320 },
                dx: 0,
                dy: 40,
            });
            for _ in 0..4 {
                run.fixtures.advance(100);
                run.settle();
            }
        }
    }
    assert!(
        run.texts().iter().any(|t| t.contains(&fp)),
        "Make a new wallet shows the key {fp}: {:?}",
        run.texts()
    );
    if has(&run, &super::create_flow(FlowPress::ChoicesClose)) {
        press(&mut run, &super::create_flow(FlowPress::ChoicesClose));
    }
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    assert!(
        has(&run, &new_key(FlowPress::Own(P::Start(0)))) && !has(&run, &another()),
        "New key opens on its Start"
    );
}

/// Invariant: Another, on the result card, opens New key again on its first step, with nothing ticked, and the key already made stays.
/// Regression: Another did not exist, so a second key began only from Tools again, through Home.
/// Owner: app
#[test]
fn another_begins_new_key_again_from_its_start() {
    let (mut run, _) = on_the_card();
    press(&mut run, &another());
    assert!(!has(&run, &another()), "the card is gone");
    assert!(
        has(&run, &new_key(FlowPress::Own(P::Start(0)))),
        "New key's Start is drawn"
    );
    assert!(
        !has(&run, &new_key(FlowPress::Own(P::Making(M::Words(12))))),
        "no later step is"
    );
}

/// Invariant: Done on the result card ends the flow, and New key opened from Tools afterwards begins on its first step rather than on the card.
/// Regression: The finished flow kept its place, so the next New key came up on the end of the last.
/// Owner: app
#[test]
fn done_ends_new_key_and_the_next_one_begins_afresh() {
    let (mut run, _) = on_the_card();
    press(&mut run, &done());
    assert!(!has(&run, &another()), "the card is gone");
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    assert!(!has(&run, &another()), "New key does not open on the card");
    assert!(
        has(&run, &new_key(FlowPress::Own(P::Start(0)))),
        "New key opens on its Start"
    );
}

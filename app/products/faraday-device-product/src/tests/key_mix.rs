//! New key's mix on the device as a person makes a key with it: the sources picked, each entered
//! from the keyboard in turn, and the words they make are the known answer of `tools/vectors/mix`.
//! Words so far under the coins' pad, behind the words' reveal.

use faraday_create::{NewKind, Press as C};
use faraday_key_making::{Press as M, Way};
use faraday_keygen::Press as P;
use faraday_port::event::Input;
use faraday_present::FlowPress;

use super::{KeysPress, Run, create_press, open_keys_page, understood};
use crate::{AppPress, Press};

/// The vector's fifty rolls and 128 flips (`tools/vectors/mix/vectors.json`).
const ROLLS: &str = "32461151351521144121541512665155412152342515356215";

/// The twelve words of the vector's entropy, `068958a5b9b5ebc7e5501ac5121041e2`.
const WORDS: [&str; 12] = [
    "alley", "enlist", "city", "inflict", "gadget", "token", "next", "addict", "shallow",
    "mountain", "away", "sheriff",
];

/// A masked row's value, as the kit draws it shut.
const MASK: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

/// The vector's 128 flips.
fn flips() -> String {
    "HTT".repeat(43)[..128].to_string()
}

/// Make a new wallet's making standing on slot 0 of a single key backed up as words, 12 words
/// chosen, the mix chosen under Other ways and `members` (places in `MEMBERS`) taken in.
fn mix_chosen(run: Run, members: &[u8]) -> Run {
    way_chosen(run, Way::Mix, members)
}

/// As [`mix_chosen`] for any way, `members` only for the mix.
fn way_chosen(mut run: Run, way: Way, members: &[u8]) -> Run {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    let mut presses = vec![
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
        C::Making(M::Words(12)),
        C::OtherWays,
        C::Making(M::Way(way.index())),
    ];
    presses.extend(members.iter().map(|&m| C::Making(M::Member(m))));
    for press in presses {
        run.rest();
        run.touch(&create_press(press));
    }
    run.rest();
    run
}

/// A press on New key's page.
fn new_key(p: FlowPress<faraday_keygen::Step, P>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::KeyGen(p),
    )))
}

/// A press on New key's making.
fn making(m: M) -> Press {
    new_key(FlowPress::Own(P::Making(m)))
}

/// New key opened, twelve words, `way` pressed and, for the mix, `members` taken in.
fn new_key_way(mut run: Run, way: Way, members: &[u8]) -> Run {
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    let mut presses = vec![
        FlowPress::Own(P::Start(0)),
        FlowPress::Own(P::Making(M::Words(12))),
        FlowPress::Own(P::Making(M::Way(way.index()))),
    ];
    presses.extend(
        members
            .iter()
            .map(|&m| FlowPress::Own(P::Making(M::Member(m)))),
    );
    for press in presses {
        run.touch(&new_key(press));
        run.rest();
    }
    run
}

/// The flow's Continue pressed where it is drawn; a refused one is pressed too, as a person
/// would, and one not drawn is not.
fn next(run: &mut Run, at: fn(FlowPress<faraday_keygen::Step, P>) -> Press) {
    let next = at(FlowPress::continue_hit());
    run.scroll_to(&next);
    if run.draws_where(|p| *p == next) {
        run.touch(&next);
    }
    run.rest();
}

/// Whether a control whose press `is` is drawn anywhere on the page, scrolled to from either end.
fn drawn(run: &mut Run, is: impl Fn(&Press) -> bool) -> bool {
    run.wheel_until(&is, -40);
    run.wheel_until(&is, 40);
    run.draws_where(is)
}

/// Each frame's lines, joined and padded with spaces, as the wheel takes the page from its top
/// to its foot in short steps.
fn scrolled_through(run: &mut Run) -> Vec<String> {
    run.wheel_until(&|_| false, -40);
    let mut frames = Vec::new();
    for _ in 0..120 {
        frames.push(format!(" {} ", run.texts().join(" ")));
        // On the wide display the steps' pane stands at the left: the wheel turns over both.
        for x in [240, 900] {
            run.input(Input::Wheel {
                at: run.over_the_page(x, 320),
                dx: 0,
                dy: 8,
            });
        }
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
    frames
}

/// Whether the coins' entry stands: their pad's Heads (`heads`, the press on this page), or on a
/// large window, where flips start Typed, the box they are typed into.
fn coins_entry(run: &mut Run, heads: &Press) -> bool {
    run.watch_text();
    drawn(run, |p| p == heads)
        || run
            .texts()
            .iter()
            .any(|t| t == faraday_strings::EN.keygen_h_or_1_for_heads)
}

/// The text lines the frame draws that are exactly `word`.
fn shows(run: &Run, word: &str) -> bool {
    run.texts().iter().any(|t| t == word)
}

/// Invariant: A mix of dice and coins, each entered to its full count one after the other and each taken by its own Make the words, makes the published vector's words, shown after Show on the small panel and a wide display alike.
/// Regression: The mix's sources are combined out of the order they were taken in, a source's entries stay in the next source's count, or the first source's Make the words makes a key alone.
/// Owner: app
#[test]
fn a_mix_of_dice_and_coins_makes_the_vectors_words() {
    for (w, h, dpi) in [(1280, 800, 160), (480, 640, 286)] {
        let mut run = mix_chosen(Run::start_at(w, h, dpi), &[0, 1]);
        run.watch_text();
        run.typed(ROLLS);
        run.rest();
        run.touch(&create_press(C::Making(M::Finish)));
        run.rest();
        // The dice are taken and the coins' pad stands: no key is made from the dice alone.
        assert!(
            coins_entry(&mut run, &create_press(C::Making(M::Flip(true)))),
            "the coins' pad follows the dice"
        );
        assert!(!drawn(&mut run, |p| *p == create_press(C::Making(M::Show))));
        run.wheel_until(&|_| false, -40);
        run.typed(&flips());
        run.rest();
        run.touch(&create_press(C::Making(M::Finish)));
        run.rest();
        run.touch(&create_press(C::Making(M::Show)));
        run.rest();
        understood(&mut run);
        run.rest();
        // The words stand among the slot's ways and the card's own rows, taller than either
        // window: read as the wheel takes the page from its top to its foot, each of the
        // vector's words is drawn after its number. The small panel's page reaches up only to
        // the sixth word, its number cut at the top: there the seventh word on is read.
        let frames = scrolled_through(&mut run);
        let first = if w < 1280 { 6 } else { 0 };
        for (i, word) in WORDS.iter().enumerate().skip(first) {
            let numbered = format!(" {} {word} ", i + 1);
            assert!(
                frames.iter().any(|f| f.contains(&numbered)),
                "{numbered:?} at {w}x{h}: {frames:?}"
            );
        }
    }
}

/// Invariant: A mix of coins and cards, neither of which is a published dice procedure or the system's generator, says on its card that it needs dice or this device, and Make the words pressed on the coins' full count takes nothing: the cards' pad never follows.
/// Regression: The mix lets two weaker sources make a key whose strength is only that of the better of them (F158).
/// Owner: app
#[test]
fn a_mix_of_coins_and_cards_asks_for_dice_or_the_device() {
    let mut run = mix_chosen(Run::start_at(1280, 800, 160), &[1, 2]);
    run.watch_text();
    // The members and the line under them stand below the ways.
    run.wheel_until(&|_| false, 40);
    run.rest();
    let text = run.texts().join(" ");
    assert!(
        text.contains(faraday_strings::EN.keygen_mix_needs_dice_or_device),
        "the card says what the mix needs: {text}"
    );
    run.typed(&flips());
    run.rest();
    let finish = create_press(C::Making(M::Finish));
    run.scroll_to(&finish);
    if run.draws_where(|p| *p == finish) {
        run.touch(&finish);
    }
    run.rest();
    assert!(drawn(&mut run, |p| *p == create_press(C::Making(M::Undo))));
    assert!(
        !drawn(&mut run, |p| matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Create(FlowPress::Own(C::Making(M::Rank(_))))
            )))
        )),
        "the coins are not taken: no cards' pad"
    );
}

/// Invariant: Once one entry of the mix is in, its members are fixed: the card no longer offers them.
/// Regression: A member pressed off after the first rolls leaves those rolls kept, uncounted and unseen, and the other source's pad takes their place.
/// Owner: app
#[test]
fn the_mix_members_are_fixed_once_an_entry_is_in() {
    let mut run = mix_chosen(Run::start_at(1280, 800, 160), &[0, 1]);
    let member = create_press(C::Making(M::Member(0)));
    assert!(drawn(&mut run, |p| *p == member), "picked before any entry");
    run.typed("3");
    run.rest();
    assert!(
        !drawn(&mut run, |p| *p == member),
        "no member taken in or out after a roll"
    );
}

/// Invariant: In New key, Next on the Randomness step does not move on from a mix of one source, nor from a mix of coins and cards: no pad is drawn.
/// Regression: New key enters a mix the card refuses, so a key is made from one source or from coins and cards alone (F158).
/// Owner: app
#[test]
fn new_keys_next_is_refused_for_a_mix_it_cannot_make() {
    for members in [&[0u8][..], &[1, 2]] {
        let mut run = new_key_way(Run::start_at(1280, 800, 160), Way::Mix, members);
        next(&mut run, new_key);
        assert!(
            drawn(&mut run, |p| *p == making(M::Member(0))),
            "{members:?}: still on Randomness"
        );
        assert!(
            !drawn(&mut run, |p| matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Keys(
                    KeysPress::KeyGen(FlowPress::Own(P::Making(M::Roll(_) | M::Flip(_))))
                )))
            )),
            "{members:?}: no pad"
        );
    }
}

/// Entered into New key's mix of dice and coins: the dice taken by Next, the coins' pad drawn on
/// the same step and its flips typed.
fn new_key_mix_entered() -> Run {
    let mut run = new_key_way(Run::start_at(1280, 800, 160), Way::Mix, &[0, 1]);
    next(&mut run, new_key);
    run.typed(ROLLS);
    run.rest();
    next(&mut run, new_key);
    run
}

/// Invariant: In New key's mix, Next after the first source's rolls stays on Entries with the second source's pad, and Next after the second makes the words.
/// Regression: Next after the first source leaves Entries, so the second source is never entered or the words are made from the dice alone.
/// Owner: app
#[test]
fn new_keys_mix_enters_the_second_source_on_entries() {
    let mut run = new_key_mix_entered();
    assert!(coins_entry(&mut run, &making(M::Flip(true))));
    assert!(!drawn(&mut run, |p| *p == new_key(FlowPress::Own(P::Lock))));
    run.typed(&flips());
    run.rest();
    next(&mut run, new_key);
    assert!(drawn(&mut run, |p| *p == new_key(FlowPress::Own(P::Lock))));
}

/// Invariant: In New key's mix, Undo after the words are made, from Back on Entries, gives the last source's pad back, and entering it again makes the same words.
/// Regression: Undo dropped the words but kept every source taken, leaving Entries with no pad and no way to make the words but starting the mix over.
/// Owner: app
#[test]
fn undo_after_a_mixs_words_enters_its_last_source_again() {
    let mut run = new_key_mix_entered();
    run.typed(&flips());
    run.rest();
    next(&mut run, new_key);
    run.touch(&new_key(FlowPress::Back));
    run.rest();
    run.touch(&making(M::Undo));
    run.rest();
    assert!(
        coins_entry(&mut run, &making(M::Flip(true))),
        "the coins' pad is live again"
    );
    run.typed(&flips());
    run.rest();
    next(&mut run, new_key);
    run.watch_text();
    run.touch(&making(M::Show));
    run.rest();
    understood(&mut run);
    run.rest();
    let text = run.texts().join(" ");
    assert!(
        WORDS[..6].iter().all(|w| text.contains(w)),
        "the vector's words again: {text}"
    );
}

/// Invariant: On New key's coins pad each eleven flips name a word, which Words so far holds masked until its eye is answered by the device check; it never holds the checksum word, and a step change hides it again, the words made included.
/// Regression: The key's words are drawn plainly under the pad with no eye, the checksum word among them, and stay up after a hide or Back from the words made.
/// Owner: app
#[test]
fn words_so_far_are_masked_and_never_hold_the_checksum() {
    for (w, h, dpi) in [(1280, 800, 160), (480, 640, 286)] {
        let mut run = new_key_way(Run::start_at(w, h, dpi), Way::Coins, &[]);
        run.watch_text();
        // All tails: eleven words of "abandon", and the checksum word "about".
        run.typed(&"T".repeat(128));
        run.rest();
        // On the Pi's panel Words so far stand on their own page, behind their button.
        let page = making(M::WordsPage(true));
        let close = making(M::WordsPage(false));
        if drawn(&mut run, |p| *p == page) {
            run.touch(&page);
            run.rest();
        }
        let eye = making(M::Show);
        assert!(drawn(&mut run, |p| *p == eye), "Words so far's eye");
        assert!(
            !shows(&run, "abandon"),
            "masked before the eye: {:?}",
            run.texts()
        );
        run.touch(&eye);
        run.rest();
        understood(&mut run);
        run.rest();
        run.scroll_to(&eye);
        assert!(
            shows(&run, "abandon"),
            "shown once answered: {:?}",
            run.texts()
        );
        // The last row and what stands under it.
        run.wheel_until(&|_| false, 40);
        run.rest();
        assert!(
            shows(&run, "abandon") && !shows(&run, "about"),
            "the eleventh word and no checksum word: {:?}",
            run.texts()
        );
        if run.draws_where(|p| *p == close) {
            run.touch(&close);
            run.rest();
        }
        next(&mut run, new_key);
        assert!(drawn(&mut run, |p| *p == new_key(FlowPress::Own(P::Lock))));
        run.touch(&new_key(FlowPress::Back));
        run.rest();
        if drawn(&mut run, |p| *p == page) {
            run.touch(&page);
            run.rest();
        }
        // Back on Entries, at the foot of Words so far: their last rows stand masked.
        run.wheel_until(&|_| false, 40);
        run.rest();
        assert!(shows(&run, MASK), "{w}: masked rows: {:?}", run.texts());
        assert!(
            !shows(&run, "abandon") && !shows(&run, "about"),
            "hidden by the step change: {:?}",
            run.texts()
        );
    }
}

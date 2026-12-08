//! New key's mix on the device as a person makes a key with it: the sources picked, each entered
//! from the keyboard in turn, and the words they make are the known answer of `tools/vectors/mix`.

use faraday_create::{NewKind, Press as C};
use faraday_key_making::{Press as M, Way};

use super::{Run, create_press, understood};
use crate::{AppPress, Press};

/// The vector's fifty rolls and 128 flips (`tools/vectors/mix/vectors.json`).
const ROLLS: &str = "32461151351521144121541512665155412152342515356215";

/// The twelve words of the vector's entropy, `068958a5b9b5ebc7e5501ac5121041e2`.
const WORDS: [&str; 12] = [
    "alley", "enlist", "city", "inflict", "gadget", "token", "next", "addict", "shallow",
    "mountain", "away", "sheriff",
];

/// Make a new wallet's key card opened for slot 0 of a single key backed up as words, the mix
/// chosen and `members` (places in `MEMBERS`) taken in.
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
        C::KeyOnCard(0),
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
        assert!(
            !run.texts().join(" ").contains("alley"),
            "the dice alone make no key"
        );
        run.typed(&"HTT".repeat(43)[..128]);
        run.rest();
        run.touch(&create_press(C::Making(M::Finish)));
        run.rest();
        run.touch(&create_press(C::Making(M::Show)));
        run.rest();
        understood(&mut run);
        run.rest();
        // The card's own rows push the first words above the top of the page: the words in view
        // are the vector's, in order.
        if w < 1280 {
            run.wheel_until(&|_| false, -40);
            run.rest();
        }
        let text = run.texts().join(" ");
        let mut from = 0;
        for word in &WORDS[5..11] {
            let at = text[from..]
                .find(word)
                .unwrap_or_else(|| panic!("{word} after {from} in {text}"));
            from += at + word.len();
        }
    }
}

/// Invariant: A mix of coins and cards, neither of which is a published dice procedure or the system's generator, says on its card that it needs dice or this device.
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
}

/// Invariant: On the coins' pad each eleven flips name a word, which the card shows under the pad as Words so far, in its place, and the pad is dimmed once the last flip is in.
/// Regression: The words the flips name are not shown while the person works them out by hand, or the pad keeps taking flips past the count.
/// Owner: app
#[test]
fn the_coins_pad_shows_the_words_so_far() {
    let mut run = way_chosen(Run::start_at(1280, 800, 160), Way::Coins, &[]);
    run.watch_text();
    run.typed(&"T".repeat(22));
    run.rest();
    run.wheel_until(&|_| false, 40);
    run.rest();
    let text = run.texts().join(" ");
    assert!(
        text.contains(faraday_strings::EN.keygen_words_so_far),
        "{text}"
    );
    assert!(text.contains("1 abandon 2 abandon"), "{text}");
}

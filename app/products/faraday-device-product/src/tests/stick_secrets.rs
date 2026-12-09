//! With a stick in, nothing secret is entered, made or shown: New key and Make a new wallet's
//! making wait under the Pull sheet and open once the stick is out, and a stick put in while a
//! key is being made takes no further entry and draws nothing of the key (no entry just made,
//! no strip, no Words so far, no word list) until it is pulled. SECURITY-MODEL, "A stick plugged
//! in while a vault is open"; FLOWS, "A stick in the way of New key opens the Pull sheet".

use faraday_create::{NewKind, Press as C};
use faraday_fixture_adapters::Scripted;
use faraday_key_making::{Press as M, Way};
use faraday_keygen::Press as P;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::{KeysPress, Kit, Run, create_press, open_keys_page};
use crate::{AppPress, Press};

/// The wide display and the Pi's panel.
const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 160), (480, 640, 286)];

fn stick() -> faraday_port::storage::StickId {
    faraday_port::storage::StickId(faraday_text::Text::of("stick"))
}

/// The product with an empty stick at hand, not plugged in, on a display of `size`.
fn with_a_stick_at_hand(kit: &Kit, size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_kit(&kit.0, size.0, size.1, size.2);
    plug(&mut run, false);
    run.watch_text();
    run
}

/// The stick put in, or pulled.
fn plug(run: &mut Run, put_in: bool) {
    run.fixtures.input(&[Scripted::Stick(stick(), put_in)]);
    run.settle();
    run.rest();
}

/// The stick put in while a key is being made: the Lock sheet it raises is cancelled, and the
/// page stands under "Remove the stick to keep working".
fn plug_in_mid_making(run: &mut Run) {
    plug(run, true);
    assert_eq!(run.sheets(), 1, "the Lock sheet: {:?}", run.texts());
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    ))));
    run.rest();
}

/// The Pull sheet's head is drawn.
fn pull_sheet_drawn(run: &Run) -> bool {
    let head = faraday_text::Text::fill(
        EN.pull_medium_to_reason,
        &[EN.medium_stick_inline, EN.pull_default_reason],
    );
    run.texts().join(" ").contains(head.as_str())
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

/// Every text line the page draws, scrolled from its top to its foot.
fn all_texts(run: &mut Run) -> Vec<String> {
    run.wheel_until(&|_| false, -40);
    let mut seen = run.texts();
    for _ in 0..80 {
        for x in [240, 900] {
            run.input(faraday_port::event::Input::Wheel {
                at: run.over_the_page(x, 320),
                dx: 0,
                dy: 8,
            });
        }
        run.rest();
        seen.extend(run.texts());
    }
    seen
}

/// The count of entries drawn: the "n of m unit" line's n, read across the lines it wraps on.
fn count(run: &mut Run) -> Option<usize> {
    let mut texts = run.texts();
    texts.extend(all_texts(run));
    let words: Vec<&str> = texts.iter().flat_map(|t| t.split_whitespace()).collect();
    words.windows(4).find_map(|w| {
        (w[1] == "of" && ["rolls", "flips", "cards", "digits"].contains(&w[3]))
            .then(|| w[0].parse().ok())
            .flatten()
    })
}

/// Whether a control whose press `is` is drawn anywhere on the page.
fn drawn(run: &mut Run, is: impl Fn(&Press) -> bool) -> bool {
    run.wheel_until(&is, -40);
    run.wheel_until(&is, 40);
    run.draws_where(is)
}

/// Whether anything of the working is drawn: the entry just made, Words so far (its heading, its
/// eye or the Pi's button) or a word's press into the BIP-39 list.
fn working_drawn(run: &mut Run) -> bool {
    let texts = all_texts(run);
    let last = texts.iter().any(|t| t.starts_with("Last: "));
    let so_far = texts.iter().any(|t| t.starts_with(EN.keygen_words_so_far));
    let presses = drawn(run, |p| {
        [making(M::Show), making(M::WordsPage(true))].contains(p)
            || matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Keys(
                    KeysPress::KeyGen(FlowPress::Own(P::Making(M::List(Some(_)))))
                )))
            )
    });
    last || so_far || presses
}

/// The `n`th entry of `way`, by the pad's presses (each card a different one).
fn entry(way: Way, n: u8) -> Vec<M> {
    match way {
        Way::DiceFlips => vec![M::DieFlip(3)],
        Way::Coins => vec![M::Flip(true)],
        Way::Cards => vec![M::Rank(n), M::Suit(0)],
        Way::Hex => vec![M::Hex('a')],
        _ => vec![M::Roll(3)],
    }
}

/// The `n`th entry pressed on the pad, where its keys take presses.
fn press_entry(run: &mut Run, way: Way, n: u8) {
    for m in entry(way, n) {
        let p = making(m);
        if drawn(run, |q| *q == p) {
            run.touch_drawn(&move |q| *q == p);
        }
        run.rest();
    }
}

/// New key opened on `size`, twelve words and `way`, on Buttons where the way offers Typed.
fn new_key_at(run: &mut Run, way: Way, typed: bool) {
    open_keys_page(run, faraday_kernel::Tool::NewKey);
    for press in [
        FlowPress::Own(P::Start(0)),
        FlowPress::Own(P::Making(M::Words(12))),
        FlowPress::Own(P::Making(M::Way(way.index()))),
    ] {
        run.touch(&new_key(press));
        run.rest();
    }
    let rolled = matches!(way, Way::DiceWords | Way::DiceFlips | Way::Coins);
    if rolled {
        run.touch(&making(M::Typing(typed)));
        run.rest();
    }
}

/// Invariant: Tools' New key pressed with a stick in opens the Pull sheet, not New key; once the stick is pulled New key opens, at a wide display and on the Pi's panel.
/// Regression: New key opened with a stick in and took dice rolls and showed the words they made.
/// Owner: app
#[test]
fn new_key_with_a_stick_in_waits_under_the_pull_sheet() {
    for size in SIZES {
        let kit = Kit::with_an_empty_stick();
        let mut run = with_a_stick_at_hand(&kit, size);
        plug(&mut run, true);
        open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
        let start = new_key(FlowPress::Own(P::Start(0)));
        assert!(
            pull_sheet_drawn(&run),
            "{size:?}: the Pull sheet: {:?}",
            run.texts()
        );
        assert!(
            !run.draws_where(|p| *p == start),
            "{size:?}: New key stays shut"
        );
        plug(&mut run, false);
        assert!(!pull_sheet_drawn(&run), "{size:?}: the sheet goes");
        assert!(drawn(&mut run, |p| *p == start), "{size:?}: New key opens");
    }
}

/// Invariant: A stick put in while New key's entries are being made (dice typed and on buttons, dice flips, coins, cards, hex) takes no further entry, pressed or typed, and draws nothing of the key (the entry just made, the strip and Words so far); once it is pulled the same entry is taken, at a wide display and on the Pi's panel.
/// Regression: With the stick in, the pad took rolls and Words so far showed the words they made, with "Remove the stick to keep working" at the foot.
/// Owner: app
#[test]
fn a_stick_put_in_mid_making_takes_no_entry_and_shows_nothing() {
    let cases = [
        (Way::DiceWords, false),
        (Way::DiceWords, true),
        (Way::DiceFlips, false),
        (Way::Coins, false),
        (Way::Cards, false),
        (Way::Hex, false),
    ];
    for size in SIZES {
        for (way, typed) in cases {
            let kit = Kit::with_an_empty_stick();
            let mut run = with_a_stick_at_hand(&kit, size);
            new_key_at(&mut run, way, typed);
            let typed_entry = if way == Way::Coins { "h" } else { "3" };
            let enter = |run: &mut Run, n: u8| {
                if typed {
                    run.typed(typed_entry);
                    run.rest();
                } else {
                    press_entry(run, way, n);
                }
            };
            enter(&mut run, 0);
            enter(&mut run, 1);
            let case = format!("{size:?} {way:?} typed {typed}");
            assert_eq!(count(&mut run), Some(2), "{case}: two entries in");
            assert!(
                working_drawn(&mut run),
                "{case}: the entry just made is drawn"
            );
            plug_in_mid_making(&mut run);
            assert!(
                !working_drawn(&mut run),
                "{case}: nothing of the key is drawn"
            );
            assert_eq!(count(&mut run), Some(2), "{case}: the entries stay");
            enter(&mut run, 2);
            run.typed(typed_entry);
            run.rest();
            assert_eq!(count(&mut run), Some(2), "{case}: no entry is taken");
            assert!(!working_drawn(&mut run), "{case}: still nothing drawn");
            plug(&mut run, false);
            assert!(working_drawn(&mut run), "{case}: back once it is out");
            enter(&mut run, 2);
            assert_eq!(count(&mut run), Some(3), "{case}: an entry is taken again");
        }
    }
}

/// Make a new wallet opened by Home's tile and a single key backed up as words: the making stands
/// on its slot.
fn card_opened(run: &mut Run) {
    let home = Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    )));
    if super::has(run, &home) {
        run.touch(&home);
        run.rest();
    }
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    for press in [
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
    ] {
        run.rest();
        run.touch(&create_press(press));
    }
    run.rest();
}

/// Invariant: On Make a new wallet's Keys card, the count chosen with a stick in opens the Pull sheet and nothing of the making; once the stick is pulled the count is taken and the making goes on; and a stick put in under the card's hex pad takes no further digit until it is out, at a wide display and on the Pi's panel.
/// Regression: Make a new wallet's Keys card took dice rolls and showed Words so far with the stick in.
/// Owner: app
#[test]
fn make_a_new_wallets_making_waits_for_the_stick() {
    for size in SIZES {
        let kit = Kit::with_an_empty_stick();
        let mut run = with_a_stick_at_hand(&kit, size);
        plug(&mut run, true);
        card_opened(&mut run);
        let other_ways = create_press(C::OtherWays);
        run.touch(&create_press(C::Making(M::Words(12))));
        run.rest();
        assert!(
            pull_sheet_drawn(&run),
            "{size:?}: the Pull sheet: {:?}",
            run.texts()
        );
        plug(&mut run, false);
        assert!(!pull_sheet_drawn(&run), "{size:?}: the sheet goes");
        assert!(
            drawn(&mut run, |p| *p == other_ways),
            "{size:?}: the count was taken"
        );
        run.touch(&other_ways);
        run.rest();
        run.touch(&create_press(C::Making(M::Way(Way::Hex.index()))));
        run.rest();
        let digit = create_press(C::Making(M::Hex('0')));
        for _ in 0..2 {
            run.touch(&digit);
            run.rest();
        }
        assert_eq!(count(&mut run), Some(2), "{size:?}: two digits in");
        plug_in_mid_making(&mut run);
        run.touch_drawn(&|p| *p == digit);
        run.typed("0");
        run.rest();
        assert_eq!(count(&mut run), Some(2), "{size:?}: no digit is taken");
        plug(&mut run, false);
        run.touch(&digit);
        run.rest();
        assert_eq!(count(&mut run), Some(3), "{size:?}: a digit is taken again");
    }
}

/// Invariant: BIP-85's Load as a key pressed with a stick in opens the Pull sheet, not a toast, and asks nothing; once the stick is pulled the press goes on and "Record it as a child seed?" is asked, at a wide display and on the Pi's panel.
/// Regression: Load with a stick in was refused with a line, where FLOWS opens the Pull sheet and carries the press on.
/// Owner: app
#[test]
fn bip85_load_with_a_stick_in_waits_under_the_pull_sheet() {
    use faraday_bip85::Press as B;
    let load = |p: &Press| {
        super::keys_press(|k| matches!(k, KeysPress::Bip85(FlowPress::Own(B::Load))))(p)
    };
    let record = |p: &Press| {
        super::keys_press(|k| matches!(k, KeysPress::Bip85(FlowPress::Own(B::Record(true)))))(p)
    };
    for size in SIZES {
        let kit = Kit::with_an_empty_stick();
        let run = with_a_stick_at_hand(&kit, size);
        let mut run = super::key_typed_on(run, super::ORDINARY);
        open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
        super::at_child_value(&mut run, 0);
        assert!(drawn(&mut run, load), "{size:?}: on the Value card");
        plug_in_mid_making(&mut run);
        run.touch_drawn(&load);
        run.rest();
        assert!(
            pull_sheet_drawn(&run),
            "{size:?}: the Pull sheet: {:?}",
            run.texts()
        );
        assert!(
            !run.draws_where(record),
            "{size:?}: nothing is asked under the sheet"
        );
        plug(&mut run, false);
        assert!(!pull_sheet_drawn(&run), "{size:?}: the sheet goes");
        assert!(
            run.draws_where(record),
            "{size:?}: Load goes on: {:?}",
            run.texts()
        );
    }
}

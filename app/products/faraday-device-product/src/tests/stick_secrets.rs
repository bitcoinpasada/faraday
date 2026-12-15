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

/// "Remove the stick to keep working", the frame's one notice of a stick in the way, is drawn.
fn notice_drawn(run: &Run) -> bool {
    let line = faraday_text::Text::fill(EN.notices_remove_medium, &[EN.medium_stick_inline]);
    run.texts().iter().any(|t| t == line.as_str())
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
        assert!(!notice_drawn(&run), "{size:?}: the notice goes");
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
        C::Vault(faraday_present::vault_first::VaultPress::No),
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
    ] {
        run.rest();
        run.touch(&create_press(press));
    }
    run.rest();
}

/// Invariant: On Make a new wallet's Keys card, opened with a stick in and nothing held, the frame's one notice "Remove the stick to keep working" stands until the stick is pulled, the count chosen with a stick in opens the Pull sheet and nothing of the making; once the stick is pulled the count is taken and the making goes on; and a stick put in under the card's hex pad takes no further digit until it is out, at a wide display and on the Pi's panel.
/// Regression: Make a new wallet's Keys card took dice rolls and showed Words so far with the stick in (main 86ac6fd76).
/// Owner: app
#[test]
fn make_a_new_wallets_making_waits_for_the_stick() {
    for size in SIZES {
        let kit = Kit::with_an_empty_stick();
        let mut run = with_a_stick_at_hand(&kit, size);
        plug(&mut run, true);
        card_opened(&mut run);
        assert!(
            notice_drawn(&run),
            "{size:?}: the making's page stands under the notice: {:?}",
            run.texts()
        );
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

/// The stick put in, and the Lock sheet it raises, if any, put away unanswered.
fn plug_in_and_stay(run: &mut Run) {
    plug(run, true);
    let away = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    )));
    run.touch_drawn(&|p| *p == away);
    run.rest();
}

/// Presses the control whose press `is`, scrolled to either way, where it is drawn.
fn press_if_drawn(run: &mut Run, is: impl Fn(&Press) -> bool) {
    if drawn(run, &is) {
        run.touch_drawn(&is);
        run.rest();
    }
}

/// What the page draws, less the notice a stick's coming or going stands for a while.
fn page_texts(run: &Run) -> Vec<String> {
    let mut texts = run.texts();
    texts.retain(|t| !t.starts_with("Stick "));
    texts
}

/// The texts of the whole page, top to foot: on the Pi's panel what is typed into the codex32
/// cards stands under the done cards, below the window's foot, and a person scrolls to it.
fn whole_page_texts(run: &mut Run) -> Vec<String> {
    let at = faraday_port::values::Point {
        x: i32::from(run.size.0) / 2,
        y: i32::from(run.size.1) / 2,
    };
    for _ in 0..12 {
        run.input(faraday_port::event::Input::Wheel {
            at,
            dx: 0,
            dy: -120,
        });
        run.rest();
    }
    let mut all = page_texts(run);
    for _ in 0..12 {
        run.input(faraday_port::event::Input::Wheel { at, dx: 0, dy: 40 });
        run.rest();
        all.extend(page_texts(run));
    }
    all
}

/// `text` typed on a keyboard, one key at a time.
fn keyboard(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(faraday_port::event::Input::Key(
            faraday_port::event::Key::Char(c),
        ));
    }
    run.rest();
}

/// A press on Add a key.
fn add_key(is: impl Fn(&faraday_add_key::Press) -> bool) -> impl Fn(&Press) -> bool {
    super::keys_press(move |k| matches!(k, KeysPress::AddKey(a) if is(a)))
}

/// Add a key opened from Tools.
fn on_add_key(run: &mut Run) {
    super::go_to(
        run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
}

/// Home, where the product has started elsewhere.
fn at_home(run: &mut Run) {
    let home = Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    )));
    if super::has(run, &home) {
        run.touch(&home);
        run.rest();
    }
}

/// Invariant: With a stick in, Add a key's word grid and its passphrase field take no key typed on a keyboard: letters, a backspace and a press on the passphrase box change nothing drawn; once it is pulled a letter goes in again, at a wide display and on the Pi's panel.
/// Regression: Typed words and a passphrase went into Add a key with the stick in, a secret entered with removable storage attached.
/// Owner: app
#[test]
fn add_a_keys_words_and_passphrase_take_no_typing_with_a_stick_in() {
    let pass = add_key(|a| matches!(a, faraday_add_key::Press::Passphrase));
    let first = add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Pass(faraday_pass_field::Press::Box(
                faraday_pass_field::Which::First
            ))
        )
    });
    for size in SIZES {
        let kit = Kit::with_an_empty_stick();
        let mut run = with_a_stick_at_hand(&kit, size);
        on_add_key(&mut run);
        let before = page_texts(&run);
        keyboard(&mut run, "leader kin");
        assert_ne!(page_texts(&run), before, "{size:?}: the grid takes letters");
        plug_in_and_stay(&mut run);
        let held = page_texts(&run);
        keyboard(&mut run, "gdom");
        run.input(faraday_port::event::Input::Key(
            faraday_port::event::Key::Backspace,
        ));
        run.rest();
        assert_eq!(page_texts(&run), held, "{size:?}: the grid takes no key");
        press_if_drawn(&mut run, &pass);
        press_if_drawn(&mut run, &first);
        let boxed = page_texts(&run);
        keyboard(&mut run, "x");
        assert_eq!(
            page_texts(&run),
            boxed,
            "{size:?}: the passphrase takes no key"
        );
        plug(&mut run, false);
        let out = page_texts(&run);
        keyboard(&mut run, "g");
        assert_ne!(
            page_texts(&run),
            out,
            "{size:?}: a letter goes in once it is out"
        );
    }
}

/// Invariant: With a stick in and nothing held, Add a key, a page that takes a secret, stands under the frame's one notice "Remove the stick to keep working", and its word grid and passphrase field take no key typed; once the stick is pulled the notice goes and a letter goes in, at a wide display and on the Pi's panel.
/// Regression: The notice stood only while the session held something, so a secret page opened with a stick in and nothing held refused every key with nothing saying why.
/// Owner: app
#[test]
fn a_secret_page_opened_with_a_stick_in_stands_under_the_one_notice() {
    let pass = add_key(|a| matches!(a, faraday_add_key::Press::Passphrase));
    let first = add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Pass(faraday_pass_field::Press::Box(
                faraday_pass_field::Which::First
            ))
        )
    });
    for size in SIZES {
        let kit = Kit::with_an_empty_stick();
        let mut run = with_a_stick_at_hand(&kit, size);
        plug_in_and_stay(&mut run);
        on_add_key(&mut run);
        assert!(
            notice_drawn(&run),
            "{size:?}: the notice stands: {:?}",
            run.texts()
        );
        let held = page_texts(&run);
        keyboard(&mut run, "leader");
        assert_eq!(page_texts(&run), held, "{size:?}: the grid takes no key");
        press_if_drawn(&mut run, &pass);
        press_if_drawn(&mut run, &first);
        let boxed = page_texts(&run);
        keyboard(&mut run, "x");
        assert_eq!(
            page_texts(&run),
            boxed,
            "{size:?}: the passphrase takes no key"
        );
        plug(&mut run, false);
        assert!(!notice_drawn(&run), "{size:?}: the notice goes");
        let out = page_texts(&run);
        keyboard(&mut run, "x");
        assert_ne!(
            page_texts(&run),
            out,
            "{size:?}: a key goes in once it is out"
        );
    }
}

/// Invariant: With a stick in, Add a key's SLIP-39 line takes no word typed: the line is emptied as the stick arrives and stays so; once the stick is pulled a typed word counts as its first, at a wide display and on the Pi's panel.
/// Regression: SLIP-39 shares were typed in with the stick in.
/// Owner: app
#[test]
fn the_slip39_line_takes_no_word_with_a_stick_in() {
    let form = add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::Form(c))
                if *c == faraday_forms::Form::Slip39.code()
        )
    });
    let other = add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::OtherForms)
        )
    });
    let words = |n: &str| faraday_text::Text::fill(EN.entry_status_words, &[n]);
    let shows = |run: &Run, n: &str| run.texts().iter().any(|t| *t == words(n).as_str());
    for size in SIZES {
        let kit = Kit::with_an_empty_stick();
        let mut run = with_a_stick_at_hand(&kit, size);
        on_add_key(&mut run);
        if !drawn(&mut run, &form) {
            press_if_drawn(&mut run, &other);
        }
        assert!(drawn(&mut run, &form), "{size:?}: the SLIP-39 row");
        press_if_drawn(&mut run, &form);
        keyboard(&mut run, "academic acid ");
        assert!(
            shows(&run, "2"),
            "{size:?}: two words in: {:?}",
            run.texts()
        );
        plug_in_and_stay(&mut run);
        keyboard(&mut run, "acne ");
        assert!(
            !shows(&run, "3") && !shows(&run, "1"),
            "{size:?}: no word is taken: {:?}",
            run.texts()
        );
        plug(&mut run, false);
        keyboard(&mut run, "acne ");
        assert!(
            shows(&run, "1"),
            "{size:?}: a word goes in once it is out: {:?}",
            run.texts()
        );
    }
}

/// Invariant: With a stick in, the codex32 cards' typed entry takes no character of a share's data: the cards stay and nothing drawn changes; once the stick is pulled a character goes in, at a wide display and on the Pi's panel.
/// Regression: The codex32 cards took typed characters, and with them a share's data, with the stick in.
/// Owner: app
#[test]
fn the_codex32_cards_take_no_character_with_a_stick_in() {
    use super::create_codex32::{on_keys_from, on_the_way_from};
    let cards = |run: &Run| {
        run.draws_where(|p| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Keys(
                    KeysPress::CodexShares(_)
                )))
            )
        })
    };
    for size in SIZES {
        let kit = Kit::with_an_empty_stick();
        let mut run = with_a_stick_at_hand(&kit, size);
        at_home(&mut run);
        let mut run = on_the_way_from(on_keys_from(run), "name", 1);
        let before = whole_page_texts(&mut run);
        keyboard(&mut run, "qp");
        assert_ne!(
            whole_page_texts(&mut run),
            before,
            "{size:?}: the card takes characters"
        );
        plug_in_and_stay(&mut run);
        assert!(cards(&run), "{size:?}: the cards stay: {:?}", run.texts());
        let held = whole_page_texts(&mut run);
        keyboard(&mut run, "zr");
        assert_eq!(
            whole_page_texts(&mut run),
            held,
            "{size:?}: the card takes no character"
        );
        plug(&mut run, false);
        assert!(cards(&run), "{size:?}: the cards stay once it is out");
        let out = whole_page_texts(&mut run);
        keyboard(&mut run, "z");
        assert_ne!(
            whole_page_texts(&mut run),
            out,
            "{size:?}: a character goes in once it is out"
        );
    }
}

/// The eye pressed, and the device check's "Before a secret is shown" answered I understand where
/// it asks.
fn through_the_check(run: &mut Run, eye: &Press) {
    run.touch_drawn(&|p| p == eye);
    run.rest();
    let understood = Press::App(AppPress::Device(faraday_device::Press::Devices(
        faraday_devices::Press::Understood,
    )));
    if run.draws_where(|p| *p == understood) {
        run.touch_drawn(&|p| *p == understood);
        run.rest();
    }
}

/// Invariant: With a stick in, Explore's Secret eye draws nothing of the key's words, the device check answered or not, under the frame's notice; before the stick and once it is pulled the same press, through the device check, draws the words' row, at a wide display and on the Pi's panel.
/// Regression: Explore's eye showed a key's words with the stick in, by its own state and not the device check.
/// Owner: app
#[test]
fn explores_eye_shows_no_words_with_a_stick_in() {
    use faraday_addresses::{ExplorePress, Eye};
    let eye = Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(
            ExplorePress::Eye(Eye::Secret),
        )),
    )));
    let words = |run: &mut Run| all_texts(run).iter().any(|t| t == EN.explore_words);
    for size in SIZES {
        let kit = Kit::with_an_empty_stick();
        let run = with_a_stick_at_hand(&kit, size);
        let mut run = super::key_typed_on(run, super::ORDINARY);
        open_keys_page(&mut run, faraday_kernel::Tool::Explore);
        assert!(!words(&mut run), "{size:?}: the words start hidden");
        assert!(drawn(&mut run, |p| *p == eye), "{size:?}: the eye");
        through_the_check(&mut run, &eye);
        assert!(words(&mut run), "{size:?}: the eye shows the words");
        assert!(drawn(&mut run, |p| *p == eye), "{size:?}: the eye");
        through_the_check(&mut run, &eye);
        assert!(!words(&mut run), "{size:?}: the eye hides them");
        plug_in_and_stay(&mut run);
        assert!(
            notice_drawn(&run),
            "{size:?}: the notice: {:?}",
            run.texts()
        );
        if drawn(&mut run, |p| *p == eye) {
            through_the_check(&mut run, &eye);
        }
        assert!(
            !words(&mut run),
            "{size:?}: nothing shows with the stick in"
        );
        plug(&mut run, false);
        assert!(drawn(&mut run, |p| *p == eye), "{size:?}: Explore stays");
        through_the_check(&mut run, &eye);
        assert!(
            words(&mut run),
            "{size:?}: the eye shows them once it is out"
        );
    }
}

/// A press on Convert a seed's own controls.
fn convert(p: faraday_convert::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::Convert(FlowPress::Own(p)),
    )))
}

/// Convert opened from Tools on the Pi's panel, its Other forms open, with an empty stick at
/// hand, put in first where `stick_in`.
fn on_converts_other_forms(kit: &Kit, stick_in: bool) -> Run {
    let mut run = with_a_stick_at_hand(kit, SIZES[1]);
    if stick_in {
        plug_in_and_stay(&mut run);
    }
    open_keys_page(&mut run, faraday_kernel::Tool::Convert);
    let other = convert(faraday_convert::Press::Ways(
        faraday_ways_in::Press::OtherForms,
    ));
    run.scroll_to(&other);
    run.touch(&other);
    run.rest();
    run
}

/// "Keys load only with no stick attached", the line of a way in refused with a stick in.
fn keys_load_line() -> faraday_text::Text {
    faraday_text::Text::fill(EN.stick_keys_keys_load, &[EN.medium_stick_inline])
}

/// Invariant: On the device, aezeed words typed in Convert's aezeed card are emptied when a stick is put in, and with the stick in a key typed goes nowhere.
/// Regression: The aezeed's words took typing with a stick attached and stayed in their box when one arrived (main ba111ecdb)
/// Owner: app
#[test]
fn converts_aezeed_words_are_emptied_when_a_stick_arrives() {
    let kit = Kit::with_an_empty_stick();
    let mut run = on_converts_other_forms(&kit, false);
    let aezeed = convert(faraday_convert::Press::Ways(faraday_ways_in::Press::Aezeed));
    run.scroll_to(&aezeed);
    run.touch(&aezeed);
    run.rest();
    keyboard(&mut run, "above judg");
    assert!(
        page_texts(&run).iter().any(|t| t.contains("above judg")),
        "the card takes the words: {:?}",
        run.texts()
    );
    plug_in_and_stay(&mut run);
    assert!(
        !run.texts().iter().any(|t| t.contains("above")),
        "the words are emptied: {:?}",
        run.texts()
    );
    let held = page_texts(&run);
    keyboard(&mut run, "e");
    assert_eq!(
        page_texts(&run),
        held,
        "a key goes nowhere with the stick in"
    );
}

/// Invariant: On the device with a stick in, Convert's aezeed way opens no card, so neither its words nor its passphrase takes a key, and the screen says keys load only with no stick attached.
/// Regression: The aezeed's passphrase took typing with a stick attached, and the screen did not say that keys load only with no stick (main ffe9ed711)
/// Owner: app
#[test]
fn converts_aezeed_way_says_keys_load_only_with_no_stick() {
    let kit = Kit::with_an_empty_stick();
    let mut run = on_converts_other_forms(&kit, true);
    let aezeed = convert(faraday_convert::Press::Ways(faraday_ways_in::Press::Aezeed));
    run.scroll_to(&aezeed);
    run.touch(&aezeed);
    run.rest();
    let line = keys_load_line();
    assert!(
        run.texts().join(" ").contains(line.as_str()),
        "the way says why: {:?}",
        run.texts()
    );
    let pass = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                KeysPress::Convert(FlowPress::Own(faraday_convert::Press::Pass(_)))
            )))
        )
    };
    assert!(
        !run.draws_where(pass),
        "no passphrase box with the stick in"
    );
    let held = page_texts(&run);
    keyboard(&mut run, "pw");
    assert_eq!(
        page_texts(&run),
        held,
        "a key goes nowhere with the stick in"
    );
}

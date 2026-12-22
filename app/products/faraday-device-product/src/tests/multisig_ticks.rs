//! Check a multisig setup's Result, pressed as drawn: the key block's ticks and marks (F286), the
//! first address's QR sheet, the key path lines of a Taproot wallet and a repeated key's line, and
//! Check a seed's words waiting under the Pull sheet (`docs/FLOWS.md`, Check a multisig setup and
//! Check a seed; `docs/KEYS.md`). The wallet is the 2-of-3 test wallet of public test seeds.

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_seed_checks::Press as Check;
use faraday_strings::EN;
use faraday_text::Text;

use super::multisig_pick::{
    check, check_with, drawn_check, pick_file, savings, shows, touch_onward,
};
use super::multisig_setup::open_the_check;
use super::{Kit, Run};
use crate::{AppPress, Press};

/// The small panel's width, tall enough for the Result whole, and a wide window.
const SIZES: [(u16, u16, u16); 2] = [(480, 3200, 286), (1920, 1080, 160)];

/// How many lines of the page read exactly `want`.
fn count(run: &Run, want: &str) -> usize {
    run.texts().iter().filter(|t| *t == want).count()
}

/// The line "{n} keys not checked · compare each with its own device".
fn not_checked_line(n: u64) -> Text {
    Text::fill(EN.keycheck_line_many, &[&Text::num(n)])
}

/// The tick of key `n` (from 0), touched as drawn.
fn tick(run: &mut Run, n: u8) {
    let key = drawn_check(run, |p| *p == Check::Tick(n)).expect("the key's tick is drawn");
    run.touch(&key);
    run.rest();
    run.watch_text();
}

/// Invariant: On a setup's Result every key nothing vouches for reads "Not checked" with the line "3 keys not checked"; a press on a key's tick reads it "Checked by you" and the line says 2, and a second press ticks it off again. On the small panel and a wide window, which says the setup's source and shape at the head of the Result.
/// Regression: Check a multisig setup's keys could not be ticked, so a key compared with its own device stayed counted as not checked.
/// Owner: app
#[test]
fn a_tick_marks_a_key_checked_and_a_second_press_takes_it_off() {
    let wallet = savings();
    for size in SIZES {
        let mut run = check_with(size, &[("savings.txt", &wallet)]);
        pick_file(&mut run);
        assert!(
            run.texts().iter().any(|t| t.starts_with("savings.txt · ")),
            "{size:?}: the setup's source: {:?}",
            run.texts()
        );
        assert_eq!(
            count(&run, EN.keycheck_unchecked),
            3,
            "{size:?}: {:?}",
            run.texts()
        );
        assert!(
            shows(&run, not_checked_line(3).as_str()),
            "{size:?}: {:?}",
            run.texts()
        );
        tick(&mut run, 0);
        assert_eq!(count(&run, EN.keycheck_checked), 1, "{size:?}");
        assert_eq!(count(&run, EN.keycheck_unchecked), 2, "{size:?}");
        assert!(
            shows(&run, not_checked_line(2).as_str()),
            "{size:?}: {:?}",
            run.texts()
        );
        tick(&mut run, 0);
        assert_eq!(count(&run, EN.keycheck_checked), 0, "{size:?}");
        assert!(
            shows(&run, not_checked_line(3).as_str()),
            "{size:?}: {:?}",
            run.texts()
        );
    }
}

/// Invariant: A key ticked on the Result stays ticked in the wallet Add this wallet loads: the note reads "added · 2 keys not checked", and the wallet's page counts 2 keys not checked, not 3.
/// Regression: The key the person compared with its own device was dropped when the wallet was added (the ticks were kept by place, not by key) (main f1129cc72)
/// Owner: app
#[test]
fn a_ticked_key_stays_ticked_in_the_wallet_that_is_added() {
    let wallet = savings();
    for size in SIZES {
        let mut run = check_with(size, &[("savings.txt", &wallet)]);
        pick_file(&mut run);
        tick(&mut run, 1);
        touch_onward(&mut run);
        run.hold(&check(FlowPress::Own(Check::Confirm)));
        // The note stands for a moment: read it before the page comes to rest.
        let note = Text::fill(
            EN.keycheck_added_many,
            &[&Text::of("Savings"), &Text::num(2)],
        );
        let said = run.texts().iter().any(|t| t == note.as_str());
        run.rest();
        run.watch_text();
        assert!(
            said || shows(&run, note.as_str()),
            "{size:?}: the note {:?}: {:?}",
            note.as_str(),
            run.texts()
        );
        touch_onward(&mut run);
        run.rest();
        run.watch_text();
        let want = Text::fill(EN.keycheck_node_many, &[&Text::num(2)]);
        let page = run.texts();
        assert!(
            page.iter().any(|t| t.contains(want.as_str())),
            "{size:?}: the wallet counts 2 keys not checked: {page:?}"
        );
        let wrong = Text::fill(EN.keycheck_node_many, &[&Text::num(3)]);
        assert!(
            !page.iter().any(|t| t.contains(wrong.as_str())),
            "{size:?}: not 3: {page:?}"
        );
    }
}

/// Invariant: The confirmation sheet Add this wallet opens draws each key "Not checked", a press on a key's tick on the sheet reads it "Checked by you" before the hold, and the wallet the hold adds counts that key as checked: the note says 2 keys not checked.
/// Regression: The sheet showed the keys with no tick, so a key compared with its own device could only be ticked before the sheet opened.
/// Owner: app
#[test]
fn a_key_ticked_on_the_sheet_stays_ticked_in_the_added_wallet() {
    let wallet = savings();
    for size in SIZES {
        let mut run = check_with(size, &[("savings.txt", &wallet)]);
        pick_file(&mut run);
        touch_onward(&mut run);
        assert_eq!(
            count(&run, EN.keycheck_unchecked),
            3,
            "{size:?}: the sheet's keys: {:?}",
            run.texts()
        );
        tick(&mut run, 2);
        assert_eq!(count(&run, EN.keycheck_checked), 1, "{size:?}");
        assert_eq!(count(&run, EN.keycheck_unchecked), 2, "{size:?}");
        run.hold(&check(FlowPress::Own(Check::Confirm)));
        let note = Text::fill(
            EN.keycheck_added_many,
            &[&Text::of("Savings"), &Text::num(2)],
        );
        let said = run.texts().iter().any(|t| t == note.as_str());
        run.rest();
        run.watch_text();
        assert!(
            said || shows(&run, note.as_str()),
            "{size:?}: {:?}",
            run.texts()
        );
    }
}

/// Invariant: On the Result of a setup that is a wallet loaded here, a key's tick is the wallet's own: a press reads it "Checked by you", the wallet's page counts one key fewer not checked, and a second press unticks it.
/// Regression: The Result of a loaded wallet drew its own ticks from nothing, so a key ticked there never reached the wallet.
/// Owner: app
#[test]
fn a_tick_on_a_loaded_wallets_result_is_the_wallets() {
    let wallet = savings();
    for size in SIZES {
        let mut run = check_with(size, &[("savings.txt", &wallet)]);
        pick_file(&mut run);
        touch_onward(&mut run);
        run.hold(&check(FlowPress::Own(Check::Confirm)));
        run.rest();
        run.watch_text();
        assert!(
            run.texts().iter().any(|t| t.starts_with("Loaded here as")),
            "{size:?}: {:?}",
            run.texts()
        );
        tick(&mut run, 1);
        assert_eq!(count(&run, EN.keycheck_checked), 1, "{size:?}");
        assert!(
            shows(&run, not_checked_line(2).as_str()),
            "{size:?}: {:?}",
            run.texts()
        );
        tick(&mut run, 1);
        assert_eq!(count(&run, EN.keycheck_checked), 0, "{size:?}");
        tick(&mut run, 1);
        touch_onward(&mut run);
        let want = Text::fill(EN.keycheck_node_many, &[&Text::num(2)]);
        assert!(
            run.texts().iter().any(|t| t.contains(want.as_str())),
            "{size:?}: the wallet counts 2 keys not checked: {:?}",
            run.texts()
        );
    }
}

/// Invariant: The Result's first receive address is a press that opens its QR sheet; the sheet holds the address alone.
/// Regression: The first address was text with no code, so it could not be scanned from the device into the wallet app.
/// Owner: app
#[test]
fn the_first_address_opens_its_qr_sheet() {
    let wallet = savings();
    for size in SIZES {
        let mut run = check_with(size, &[("savings.txt", &wallet)]);
        pick_file(&mut run);
        assert_eq!(run.sheets(), 0, "{size:?}");
        assert!(!shows(&run, EN.qr_public_safe_to_scan), "{size:?}");
        let address = run
            .texts()
            .into_iter()
            .find(|t| t.starts_with("bc1q"))
            .expect("the first receive address is drawn");
        let first = drawn_check(&run, |p| *p == Check::FirstCode).expect("the address is a press");
        run.touch(&first);
        run.rest();
        run.watch_text();
        assert_eq!(run.sheets(), 1, "{size:?}: the QR sheet: {:?}", run.texts());
        assert!(
            shows(&run, EN.qr_public_safe_to_scan),
            "{size:?}: the code of a public address: {:?}",
            run.texts()
        );
        let first_group = address.split(' ').next().expect("a group");
        assert!(
            run.texts().iter().any(|t| t.starts_with(first_group)),
            "{size:?}: the sheet says the address: {:?}",
            run.texts()
        );
    }
}

/// The page turned down by the wheel, as a person turns it, until a line `is` is drawn; whether
/// one is.
fn scrolled_to_where(run: &mut Run, is: impl Fn(&str) -> bool) -> bool {
    for _ in 0..30 {
        if run.texts().iter().any(|t| is(t)) {
            return true;
        }
        for x in [240, 900] {
            run.input(Input::Wheel {
                at: run.over_the_page(x, 320),
                dx: 0,
                dy: 40,
            });
        }
        run.rest();
        run.watch_text();
    }
    run.texts().iter().any(|t| is(t))
}

/// A run on `size` with a camera, the check open on its Setup card, and `setup` read by the
/// camera: its Result shows.
fn scanned(size: (u16, u16, u16), setup: &str) -> Run {
    let mut run = Run::start_cameras(size.0, size.1, size.2, &["Camera"]);
    open_the_check(&mut run);
    let scan = drawn_check(&run, |p| matches!(p, Check::Ways(_))).expect("the Setup card's Scan");
    run.touch(&scan);
    run.fixtures.camera_code(setup.as_bytes());
    run.settle();
    run.rest();
    run.watch_text();
    assert!(
        run.texts().iter().any(|t| t.contains("Step 2 of 2")),
        "{size:?}: the Result: {:?}",
        run.texts()
    );
    run
}

/// Invariant: A Taproot wallet's key that is the single-key account of a key loaded here reads "Yours, can sign · your single-key account" and the key path line names that key alone; a Taproot wallet whose internal key nobody can sign with reads "Key path: none (unspendable)".
/// Regression: The Result showed a key at a single-key path as plainly "Yours", and no line said who could spend a Taproot wallet alone.
/// Owner: app
#[test]
fn a_taproot_setup_says_whose_the_key_path_is() {
    let descriptor = |network, id: &str| {
        faraday_testkit::kits_on(network)
            .into_iter()
            .find(|k| k.id == id)
            .expect("the test wallet")
            .descriptor
    };
    for size in SIZES {
        // The test seed's key is a published sample, which a Mainnet device cautions at: the
        // next process, in Testnet, holds it as any other.
        let tree = descriptor(faraday_bip::keys::Network::Testnet, "tree");
        let run = super::coins_moved::on_testnet(
            super::decode_ways::with_inbox(size, &[("tree.txt", &tree)]),
            None,
        );
        let mut run = super::key_typed_on(run, &faraday_testkit::test_words("bacon"));
        run.fixtures.advance(5_000);
        run.settle();
        to_home(&mut run);
        open_the_check(&mut run);
        run.watch_text();
        pick_file(&mut run);
        assert!(
            shows(&run, EN.mscheck_yours_single),
            "{size:?}: {:?}",
            run.texts()
        );
        assert!(
            scrolled_to_where(&mut run, |t| t.starts_with("Key path: ")
                && t.ends_with(" alone")),
            "{size:?}: {:?}",
            run.texts()
        );
        let mut run = scanned(
            size,
            &descriptor(faraday_bip::keys::Network::Mainnet, "taproot-multisig"),
        );
        assert!(
            scrolled_to_where(&mut run, |t| t == EN.wallet_key_path_none),
            "{size:?}: {:?}",
            run.texts()
        );
    }
}

/// The head of the Pull sheet is drawn.
fn pull_sheet_drawn(run: &Run) -> bool {
    let head = Text::fill(
        EN.pull_medium_to_reason,
        &[EN.medium_stick_inline, EN.pull_default_reason],
    );
    run.texts().join(" ").contains(head.as_str())
}

fn stick() -> faraday_port::storage::StickId {
    faraday_port::storage::StickId(Text::of("stick"))
}

/// The stick put in, or pulled.
fn plug(run: &mut Run, put_in: bool) {
    run.fixtures.input(&[Scripted::Stick(stick(), put_in)]);
    run.settle();
    run.rest();
}

/// The product with an empty stick at hand and a camera, not plugged in.
fn with_a_stick_at_hand(kit: &Kit, size: (u16, u16, u16)) -> Run {
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(size.0, size.1, size.2);
    fixtures.camera(&["Camera"]);
    let mut run = Run::start_with(fixtures, size.0, size.1);
    plug(&mut run, false);
    run.watch_text();
    run
}

/// Home, where the boot stick's visit page is left.
fn to_home(run: &mut Run) {
    let home = Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    )));
    if super::has(run, &home) {
        run.touch(&home);
        run.rest();
    }
}

/// Check a seed's page, open at its Seed card.
fn open_the_seed_check(run: &mut Run) {
    to_home(run);
    super::go_to(
        run,
        faraday_device::Page::Checks(faraday_checks_area::Page::Check),
        faraday_home::Place::Check,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Checks(
        faraday_checks_area::Press::Check(faraday_kernel::Tool::SeedCheck),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
}

/// Whether the Seed card's word grid takes the words: its field is drawn.
fn grid_drawn(run: &Run) -> bool {
    run.draws_where(super::seed_press(|p| matches!(p, Check::WordsField)))
}

/// The Seed card's way in `way` touched as drawn.
fn touch_way(run: &mut Run, way: faraday_seed_checks::Press) {
    let press = Press::App(AppPress::Device(faraday_device::Press::Checks(
        faraday_checks_area::Press::SeedChecks(FlowPress::Own(way)),
    )));
    run.touch(&press);
    run.rest();
}

/// Invariant: With a stick in, Check a seed's Type the words and Scan a SeedQR open the Pull sheet and ask for nothing; once the stick is pulled the press goes on (the word grid opens). The Setup card's Scan of a setup, which is public, waits for nothing.
/// Regression: Check a seed's words were asked for with a stick in the machine, with no sheet asking for it to be pulled.
/// Owner: app
#[test]
fn check_a_seeds_words_wait_under_the_pull_sheet() {
    let words = faraday_seed_checks::Press::Ways(faraday_ways_in::Press::Form(
        faraday_forms::Form::Words.code(),
    ));
    let scan = faraday_seed_checks::Press::Ways(faraday_ways_in::Press::Scan);
    for size in [(1280, 800, 160), (480, 640, 286)] {
        for way in [words.clone(), scan.clone()] {
            let kit = Kit::with_an_empty_stick();
            let mut run = with_a_stick_at_hand(&kit, size);
            plug(&mut run, true);
            open_the_seed_check(&mut run);
            touch_way(&mut run, way.clone());
            assert!(
                pull_sheet_drawn(&run),
                "{size:?}: the Pull sheet: {:?}",
                run.texts()
            );
            assert!(!grid_drawn(&run), "{size:?}: nothing is asked under it");
            plug(&mut run, false);
            assert!(!pull_sheet_drawn(&run), "{size:?}: the sheet goes");
            if way == words {
                assert!(
                    grid_drawn(&run),
                    "{size:?}: the press goes on: {:?}",
                    run.texts()
                );
            }
        }
    }
}

/// Invariant: With a stick in, Scan on Check a multisig setup's Setup card opens no Pull sheet: a setup is public.
/// Regression: The wait for the stick took the Setup card's Scan with it.
/// Owner: app
#[test]
fn the_setup_cards_scan_waits_for_no_stick() {
    for size in [(1280, 800, 160), (480, 640, 286)] {
        let kit = Kit::with_an_empty_stick();
        let mut run = with_a_stick_at_hand(&kit, size);
        plug(&mut run, true);
        to_home(&mut run);
        open_the_check(&mut run);
        let scan = super::multisig_pick::drawn_check(&run, |p| matches!(p, Check::Ways(_)))
            .expect("the Setup card's Scan");
        run.touch(&scan);
        run.rest();
        assert!(
            !pull_sheet_drawn(&run),
            "{size:?}: no Pull sheet: {:?}",
            run.texts()
        );
    }
}

/// Invariant: On a 1280 by 800 window at 160 dpi the wallet's card draws the first receive address of a 2 of 3 native SegWit wallet, the longest kind, whole on one line.
/// Regression: The address wrapped to two lines, so its first line could be read as the whole address (main 1c11e9963).
/// Owner: app
#[test]
fn the_cards_first_receive_address_stands_on_one_line() {
    let wallet = savings();
    let mut run = check_with((1280, 800, 160), &[("savings.txt", &wallet)]);
    pick_file(&mut run);
    touch_onward(&mut run);
    run.hold(&check(FlowPress::Own(Check::Confirm)));
    run.rest();
    touch_onward(&mut run);
    run.rest();
    let lines = run.page_lines();
    let address = |l: &&String| {
        let raw: String = l.chars().filter(|c| !c.is_whitespace()).collect();
        raw.starts_with("bc1q") && raw.len() == 62
    };
    assert!(lines.iter().any(|l| address(&l)), "{lines:?}");
}

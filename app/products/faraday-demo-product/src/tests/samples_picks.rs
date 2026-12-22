//! Load samples in Faraday Demo opens with nothing picked: a person picks each wallet and key by
//! pressing its row, and Load ticked brings in only what was picked.

use faraday_strip::{Menu, Pick, Press as Strip};

use faraday_fixture_adapters::Scripted;

use super::{Run, strip};
use crate::Press;

/// A window tall enough that the sheet shows every row, drawing the text it holds.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn tall() -> Run {
    let mut run = Run::start_at(1024, 3000, 96);
    run.runtime.record_ink(true);
    run
}

fn drawn(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

fn says(run: &Run, text: &str) -> bool {
    drawn(run).iter().any(|t| t == text)
}

/// Lets the sheet's fade and a row's change finish.
fn settled(run: &mut Run) {
    run.fixtures.advance(1_000);
    run.settle();
}

fn open(run: &mut Run) {
    run.touch(&strip(Strip::Menu(Menu::Samples)));
    settled(run);
}

fn pick(run: &mut Run, row: Pick) {
    run.touch(&strip(Strip::Tick(row)));
    settled(run);
}

/// Invariant: Load samples opens with no wallet and no key picked (its list offers Select all, not Unselect all), a press on a row picks it and a second press on the same row drops it, and every time the sheet opens it opens with none picked.
/// Regression: The sheet opens with every sample wallet already picked, each row a solid block, so a person has to drop what they do not want; or a second press leaves the row picked; or the sheet keeps the last pick.
/// Owner: app
#[test]
fn load_samples_opens_with_nothing_picked_and_a_press_toggles_a_row() {
    let mut run = tall();
    open(&mut run);
    let unpicked = run.last.clone();
    assert!(says(&run, faraday_strings::EN.samples_select_all));
    assert!(!says(&run, faraday_strings::EN.samples_unselect_all));

    pick(&mut run, Pick::Wallet(0));
    assert!(says(&run, faraday_strings::EN.samples_unselect_all));
    assert_ne!(run.last, unpicked, "the picked row is drawn picked");
    pick(&mut run, Pick::Key(0));
    pick(&mut run, Pick::Wallet(0));
    assert!(
        says(&run, faraday_strings::EN.samples_unselect_all),
        "the key is still picked"
    );
    pick(&mut run, Pick::Key(0));
    assert!(says(&run, faraday_strings::EN.samples_select_all));
    assert!(!says(&run, faraday_strings::EN.samples_unselect_all));

    // Picked, then closed and opened again: nothing is picked.
    pick(&mut run, Pick::Key(1));
    run.touch(&strip(Strip::NotNow));
    settled(&mut run);
    open(&mut run);
    assert!(says(&run, faraday_strings::EN.samples_select_all));
    assert_eq!(run.last, unpicked, "the sheet opens with none picked");
}

/// Invariant: Load ticked brings in only the rows picked (two keys picked and one dropped load one key), and with nothing picked it loads nothing, says so and leaves the sheet open.
/// Regression: Load samples loads every wallet whether or not it was picked, or loads a row that was dropped, or closes the sheet over an empty pick.
/// Owner: app
#[test]
fn load_ticked_brings_in_only_what_was_picked() {
    let mut run = tall();
    let home = run.page();
    open(&mut run);
    run.touch(&strip(Strip::Load));
    settled(&mut run);
    assert!(
        says(&run, faraday_strings::EN.samples_none_ticked),
        "nothing picked says so"
    );
    assert!(
        run.on_screen(&strip(Strip::Load)),
        "the sheet stays open over an empty pick"
    );
    assert_eq!(run.page(), home);

    pick(&mut run, Pick::Key(0));
    pick(&mut run, Pick::Key(1));
    pick(&mut run, Pick::Key(1));
    run.touch(&strip(Strip::Load));
    settled(&mut run);
    assert!(!run.on_screen(&strip(Strip::Load)), "the sheet closes");
    assert!(says(&run, "Loaded 1 key"), "{:?}", drawn(&run));
    assert_eq!(run.page(), home, "no wallet came in, so none is shown");
}

/// Opens one of Tools' pages by its tile.
fn open_tool(run: &mut Run, tool: faraday_kernel::Tool) {
    use faraday_online::Page;
    run.touch(&Press::App(faraday_online::Press::Open(Page::Device(
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
    ))));
    settled(run);
    run.touch(&Press::App(faraday_online::Press::Device(
        faraday_device::Press::Tools(faraday_tools_area::Press::Catalog(tool)),
    )));
    settled(run);
}

/// Loads one sample key alone from the sheet, over the page open.
fn load_key(run: &mut Run, i: u8) {
    open(run);
    pick(run, Pick::Key(i));
    run.touch(&strip(Strip::Load));
    settled(run);
}

/// Invariant: A sample key loaded with no wallet leaves the page under the sheet open, and that page takes the key in: Explore reads out its address, and Check an address no longer says "Not found" of an address looked for in the other keys alone, until Continue checks it again.
/// Regression: The page under the sheet is not left, so it was told of nothing but the key: Explore drew no address until a press, and the old "Not found" stood beside a key it was not looked for in.
/// Owner: app
#[test]
fn a_sample_key_loaded_over_a_page_is_taken_in_by_it() {
    let mut run = tall();
    open_tool(&mut run, faraday_kernel::Tool::Explore);
    let explore = run.page();
    let address = Press::App(faraday_online::Press::Device(
        faraday_device::Press::Wallets(faraday_wallets_area::Press::Addresses(
            faraday_addresses::Press::Explore(faraday_addresses::ExplorePress::Code(
                faraday_kernel::CodeOf::Address,
            )),
        )),
    ));
    assert!(!run.on_screen(&address));
    load_key(&mut run, 0);
    assert_eq!(run.page(), explore);
    assert!(run.on_screen(&address));

    open_tool(&mut run, faraday_kernel::Tool::CheckAddress);
    let check = run.page();
    run.fixtures.input(&[
        Scripted::Text(faraday_port::Text::of(
            "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx",
        )),
        Scripted::Key(faraday_port::event::Key::Enter),
    ]);
    settled(&mut run);
    let missed = faraday_strings::EN.address_check_missed;
    assert!(says(&run, missed));
    load_key(&mut run, 1);
    assert_eq!(run.page(), check);
    assert!(!says(&run, missed));
    run.fixtures
        .input(&[Scripted::Key(faraday_port::event::Key::Enter)]);
    settled(&mut run);
    assert!(says(&run, missed));
}

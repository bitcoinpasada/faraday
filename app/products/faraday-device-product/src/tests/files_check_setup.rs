//! Files' Check this setup, run whole by drawn presses: a wallet file of several keys offers it in
//! its menu, and the press opens Check a multisig setup on that file, its Result shown at once
//! (`docs/FLOWS.md`, Check a multisig setup; `main`'s `multisig_check::menu_line`).

use faraday_files_area::{FilesPress, Offer};
use faraday_present::Pressed as _;
use faraday_strings::EN;
use faraday_text::Text;

use super::multisig_pick::{one_key, savings};
use super::multisig_setup::multisig_page;
use super::restore_load_wallet::on_files_with;
use super::{AppPress, Press, Run, files_press, has};

/// The small panel's width, tall enough for the Result whole, and a wide window.
const SIZES: [(u16, u16, u16); 2] = [(480, 3200, 286), (1920, 1080, 160)];

/// The file's ⋮ touched on Files, its menu at rest.
fn menu_of_the_file(run: &mut Run) {
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.rest();
}

fn check_setup(p: &Press) -> bool {
    files_press(|f| matches!(f, FilesPress::Offer(Offer::CheckSetup(_))))(p)
}

/// Invariant: A wallet file of several keys in Files has Check this setup in its menu, and the press opens Check a multisig setup on that file with its Result shown at once (the wallet's shape, the file's checksum read as given), on the small panel and on a wide window; Back from it leaves for Files again.
/// Regression: The file's menu offered no Check this setup, so a setup in Files could only be checked by scanning it again from the Check page.
/// Owner: app
#[test]
fn a_setup_file_in_files_is_checked_from_its_menu() {
    let wallet = savings();
    for size in SIZES {
        let mut run = on_files_with(size, "savings.txt", &wallet);
        let files = run.page();
        menu_of_the_file(&mut run);
        assert!(
            run.draws_where(check_setup),
            "{size:?}: the menu offers Check this setup"
        );
        run.touch_where(check_setup);
        run.rest();
        run.watch_text();
        assert_eq!(run.page(), multisig_page(), "{size:?}: the check opens");
        let sum = wallet.rsplit_once('#').map(|(_, c)| c).expect("a checksum");
        let holds = String::from(Text::fill(EN.mscheck_checksum_holds, &[sum]).as_str());
        assert!(
            run.texts().contains(&holds),
            "{size:?}: the Result reads the file's checksum as given: {:?}",
            run.texts()
        );
        // Back, as the bar or the card draws it: the Result goes back to the Setup card, and from
        // there to Files.
        for _ in 0..3 {
            if run.page() == files {
                break;
            }
            let back = Press::App(AppPress::Back);
            if has(&run, &back) {
                run.touch(&back);
            } else {
                run.touch_where(|p| p.kind() == "faraday-present.Back");
            }
            run.rest();
        }
        assert_eq!(run.page(), files, "{size:?}: Back lands on Files");
    }
}

/// Invariant: A wallet file of several keys waiting for the stick has Check this setup in its menu too, and the press shows its Result at once.
/// Regression: Only a file that came from the stick was offered it and read, so a setup Faraday had just made could not be checked from Files (`main` offered it on both).
/// Owner: app
#[test]
fn a_setup_waiting_for_the_stick_is_checked_from_its_menu() {
    let wallet = savings();
    let mut fixtures = faraday_fixture_adapters::Fixtures::device(std::path::Path::new(""));
    fixtures.display_of(1920, 1080, 160);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            Text::of("savings.txt"),
            faraday_port::bytes::Bytes::new(wallet.clone().into_bytes()),
        )],
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 1920, 1080);
    super::stick_visit_routes::open_files(&mut run);
    menu_of_the_file(&mut run);
    run.touch_where(check_setup);
    run.rest();
    run.watch_text();
    assert_eq!(run.page(), multisig_page(), "the check opens");
    let sum = wallet.rsplit_once('#').map(|(_, c)| c).expect("a checksum");
    let holds = String::from(Text::fill(EN.mscheck_checksum_holds, &[sum]).as_str());
    assert!(run.texts().contains(&holds), "{:?}", run.texts());
}

/// Invariant: A wallet file of one key has no Check this setup in its menu, while its other lines are drawn.
/// Regression: Check this setup was offered on every wallet file, and the check refused a single key's file with "One key: not a multisig setup".
/// Owner: app
#[test]
fn a_single_key_wallet_file_has_no_check_this_setup() {
    let mut run = on_files_with((480, 640, 286), "mine.txt", &one_key(&savings()));
    menu_of_the_file(&mut run);
    assert!(
        run.draws_where(files_press(|f| matches!(
            f,
            FilesPress::Offer(Offer::LoadWallet(_))
        ))),
        "the menu is drawn"
    );
    assert!(!run.draws_where(check_setup), "no Check this setup");
}

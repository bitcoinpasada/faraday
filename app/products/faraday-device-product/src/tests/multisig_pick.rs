//! Check a multisig setup's Setup card's pick, pressed as drawn: a setup file of Files, and the
//! checksum it gave, shown as given on the Result and on the confirmation sheet Add this wallet
//! opens (`docs/FLOWS.md`, Check a multisig setup; `docs/WALLETS.md` §3.5). The wallet is the
//! 2-of-3 test wallet of public test seeds.

use faraday_present::FlowPress;
use faraday_seed_checks::Press as Check;
use faraday_strings::EN;
use faraday_text::Text;

use super::decode_ways::with_inbox;
use super::{Run, go_to};
use crate::{AppPress, Press};

pub(super) fn multisig_page() -> (&'static str, u32) {
    let page = faraday_device::anchor(faraday_device::Page::Checks(
        faraday_checks_area::Page::MultisigCheck,
    ));
    (page.scope, page.n)
}

/// The Check page (Home's Check place, or the wide window's own way to it), then its Check a
/// multisig setup row.
pub(super) fn open_the_check(run: &mut Run) {
    go_to(
        run,
        faraday_device::Page::Checks(faraday_checks_area::Page::Check),
        faraday_home::Place::Check,
    );
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Checks(faraday_checks_area::Press::Check(
            faraday_kernel::Tool::MultisigCheck,
        )),
    )));
    run.watch_text();
    assert_eq!(
        run.page(),
        multisig_page(),
        "Check a multisig setup is open"
    );
}

/// A press of the check's flow, as the device sends it.
pub(super) fn check(p: FlowPress<faraday_seed_checks::Step, Check>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Checks(
        faraday_checks_area::Press::SeedChecks(p),
    )))
}

/// The drawn press of the check's flow that `is` picks.
pub(super) fn drawn_check(run: &Run, is: impl Fn(&Check) -> bool) -> Option<Press> {
    run.runtime
        .hits()
        .iter()
        .find(|h| {
            matches!(
                &h.press,
                Press::App(AppPress::Device(faraday_device::Press::Checks(
                    faraday_checks_area::Press::SeedChecks(FlowPress::Own(p)),
                ))) if is(p)
            )
        })
        .map(|h| h.press.clone())
}

/// The 2-of-3 test wallet's descriptor on mainnet, with its checksum: a Sparrow descriptor file.
pub(super) fn savings() -> String {
    faraday_testkit::savings_on(faraday_bip::keys::Network::Mainnet)
}

/// The checksum the descriptor file gives.
fn given(descriptor: &str) -> String {
    descriptor
        .rsplit_once('#')
        .map(|(_, c)| c.to_owned())
        .expect("the file gives its checksum")
}

/// Each key of the descriptor as written: `[fingerprint/path]xpub`.
pub(super) fn keys(descriptor: &str) -> Vec<(String, String, String)> {
    descriptor
        .split('[')
        .skip(1)
        .map(|k| {
            let (origin, rest) = k.split_once(']').expect("an origin");
            let (fp, path) = origin.split_once('/').expect("a path");
            let xpub = rest.split('/').next().expect("a key");
            (fp.to_owned(), path.to_owned(), xpub.to_owned())
        })
        .collect()
}

/// A wallet of one key: the first key of the descriptor alone.
pub(super) fn one_key(descriptor: &str) -> String {
    let (fp, path, xpub) = keys(descriptor).remove(0);
    format!("wpkh([{fp}/{path}]{xpub}/<0;1>/*)")
}

/// The words "worked out here" of the checksum row, as far as a narrow sheet draws them on one
/// line: the row wraps after them.
pub(super) fn worked_out() -> &'static str {
    EN.mscheck_checksum_worked_out
        .split(',')
        .next()
        .and_then(|t| t.strip_prefix("{} "))
        .expect("the template")
}

pub(super) fn shows(run: &Run, want: &str) -> bool {
    run.texts().iter().any(|t| t == want)
}

/// The checksum row's value: `checksum` with "holds", or worked out.
fn checksum(template: &str, checksum: &str) -> String {
    String::from(Text::fill(template, &[checksum]).as_str())
}

/// The check open on a product whose Files hold `inbox`, at `size`.
pub(super) fn check_with(size: (u16, u16, u16), inbox: &[(&str, &str)]) -> Run {
    let mut run = with_inbox(size, inbox);
    open_the_check(&mut run);
    run.watch_text();
    run
}

/// The pick's row of a file touched: the Result shows.
pub(super) fn pick_file(run: &mut Run) {
    let file = drawn_check(run, |p| matches!(p, Check::SetupFile(_))).expect("the file's row");
    run.touch(&file);
    run.rest();
    run.watch_text();
}

/// The container's Continue, Add this wallet or Open the wallet, touched as drawn.
pub(super) fn touch_onward(run: &mut Run) {
    run.touch(&check(FlowPress::continue_hit()));
    run.rest();
    run.watch_text();
}

/// Invariant: A descriptor file in Files with its checksum is a row of the Setup card's pick; a press on it shows the Result, named by the file, with that checksum and "holds", and Add this wallet opens the confirmation sheet with the same checksum and "holds", never "worked out here, none given".
/// Regression: The setup could only be scanned, not taken from Files; and the sheet Add this wallet opened read a checksum the setup gave as "worked out here, none given".
/// Owner: app
#[test]
fn a_setup_file_with_its_checksum_reads_holds_on_the_result_and_on_its_sheet() {
    let wallet = savings();
    let sum = given(&wallet);
    let size = (1920, 1500, 160);
    let mut run = check_with(size, &[("savings.txt", &wallet)]);
    pick_file(&mut run);
    assert_eq!(run.page(), multisig_page(), "{size:?}");
    // Your choices stand beside the card on the wide window alone.
    if size.0 >= 1280 {
        assert!(
            run.texts().iter().any(|t| t.starts_with("savings.txt · ")),
            "{size:?}: the Setup row names the file: {:?}",
            run.texts()
        );
    }
    let holds = checksum(EN.mscheck_checksum_holds, &sum);
    assert!(shows(&run, &holds), "{size:?}: {:?}", run.texts());
    touch_onward(&mut run);
    assert!(
        shows(&run, EN.wallet_confirm_head),
        "{size:?}: the sheet is up: {:?}",
        run.texts()
    );
    assert!(
        shows(&run, EN.wallet_confirm_hold) && shows(&run, &holds),
        "{size:?}: the sheet's checksum: {:?}",
        run.texts()
    );
    assert!(
        !run.texts().iter().any(|t| t.contains(worked_out())),
        "{size:?}: {:?}",
        run.texts()
    );
}

/// Invariant: Once the setup's wallet is added through the sheet's hold, Another setup shows it as a row of the pick, and a press on it shows its Result with "Loaded here as" its name.
/// Regression: A wallet loaded here could not be checked again against a device.
/// Owner: app
#[test]
fn a_wallet_loaded_here_is_picked_and_reads_loaded_here() {
    let mut run = check_with((480, 640, 286), &[("savings.txt", &savings())]);
    pick_file(&mut run);
    touch_onward(&mut run);
    run.hold(&check(FlowPress::Own(Check::Confirm)));
    run.watch_text();
    run.touch(&check(FlowPress::Own(Check::AnotherSetup)));
    run.rest();
    let loaded =
        drawn_check(&run, |p| matches!(p, Check::SetupWallet(_))).expect("the loaded wallet's row");
    run.touch(&loaded);
    run.rest();
    // The line may stand below the panel's foot.
    let page = run.page_lines();
    assert!(
        page.iter().any(|t| t.starts_with("Loaded here as")),
        "{page:?}"
    );
}

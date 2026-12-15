//! Check a multisig setup's Setup card's pick, pressed as drawn: a setup file of Files, a wallet
//! of several keys loaded here, a file of one key refused, nothing to check; and the checksum a
//! setup gave, shown as given on the Result and on the confirmation sheet Add this wallet opens
//! (`docs/FLOWS.md`, Check a multisig setup; `docs/WALLETS.md` §3.5). The wallet is the 2-of-3
//! test wallet of public test seeds.

use faraday_present::FlowPress;
use faraday_seed_checks::Press as Check;
use faraday_strings::EN;
use faraday_text::Text;

use super::Run;
use super::decode_ways::with_inbox;
use super::multisig_setup::{multisig_page, open_the_check};
use crate::{AppPress, Press};

/// The small panel's width, tall enough for the Result whole, and a wide window that holds the
/// sheet of a wallet of three keys whole.
const SIZES: [(u16, u16, u16); 2] = [(480, 3200, 286), (1920, 1080, 160)];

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

/// Coldcard's multisig setup file of the same wallet, which carries no checksum.
fn coldcard(descriptor: &str) -> String {
    let keys = keys(descriptor);
    let mut out = format!(
        "# Coldcard Multisig setup file\n#\nName: savings\nPolicy: 2 of 3\nDerivation: m/{}\nFormat: P2WSH\n\n",
        keys[0].1
    );
    for (fp, _, xpub) in &keys {
        out.push_str(&format!("{}: {xpub}\n", fp.to_uppercase()));
    }
    out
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

/// Invariant: A descriptor file in Files with its checksum is a row of the Setup card's pick; a press on it shows the Result, named by the file, with that checksum and "holds", and Add this wallet opens the confirmation sheet with the same checksum and "holds", never "worked out here, none given". On the small panel's width and a wide window.
/// Regression: The setup could only be scanned, not taken from Files; and the sheet Add this wallet opened read a checksum the setup gave as "worked out here, none given".
/// Owner: app
#[test]
fn a_setup_file_with_its_checksum_reads_holds_on_the_result_and_on_its_sheet() {
    let wallet = savings();
    let sum = given(&wallet);
    for size in SIZES {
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
}

/// Invariant: Coldcard's multisig setup file, which carries no checksum, is a row of the pick; its Result and the sheet Add this wallet opens read the wallet's checksum "worked out here, none given", never "holds".
/// Regression: A setup file with no checksum was shown as if a checksum had been given and held.
/// Owner: app
#[test]
fn a_setup_file_without_a_checksum_reads_worked_out_on_the_result_and_on_its_sheet() {
    let wallet = savings();
    let file = coldcard(&wallet);
    for size in SIZES {
        let mut run = check_with(size, &[("savings-coldcard.txt", &file)]);
        pick_file(&mut run);
        let worked = |run: &Run| run.texts().iter().any(|t| t.contains(worked_out()));
        let holds = |run: &Run| {
            run.texts()
                .iter()
                .any(|t| t.ends_with(&EN.mscheck_checksum_holds[3..]))
        };
        assert!(worked(&run), "{size:?}: {:?}", run.texts());
        assert!(!holds(&run), "{size:?}: {:?}", run.texts());
        touch_onward(&mut run);
        assert!(shows(&run, EN.wallet_confirm_head), "{size:?}");
        assert!(
            shows(&run, EN.wallet_confirm_hold) && worked(&run),
            "{size:?}: the sheet: {:?}",
            run.texts()
        );
        assert!(!holds(&run), "{size:?}: the sheet: {:?}", run.texts());
    }
}

/// Invariant: A file of a wallet of one key stands in the pick with "One key: not a multisig setup" and a press on it opens no Result; with no setup in Files and no wallet of several keys loaded, the pick says "No multisig setup to check".
/// Regression: A single-key wallet file was taken as a setup, or the Setup card showed nothing when there was nothing to check.
/// Owner: app
#[test]
fn a_file_of_one_key_is_refused_and_an_empty_pick_says_so() {
    let wallet = savings();
    let single = one_key(&wallet);
    for size in SIZES {
        let mut run = check_with(size, &[("single.txt", &single)]);
        assert!(
            shows(&run, EN.mscheck_refused_one_key),
            "{size:?}: {:?}",
            run.texts()
        );
        if let Some(file) = drawn_check(&run, |p| matches!(p, Check::SetupFile(_))) {
            run.touch(&file);
            run.rest();
            run.watch_text();
        }
        assert!(
            !run.texts().iter().any(|t| t.contains("Step 2 of 2")),
            "{size:?}: no Result: {:?}",
            run.texts()
        );

        let run = check_with(size, &[]);
        assert!(
            shows(&run, EN.mscheck_nothing_waits),
            "{size:?}: {:?}",
            run.texts()
        );
    }
}

/// Invariant: Once the setup's wallet is added through the sheet's hold, Another setup shows it as a row of the pick, and a press on it shows its Result with "Loaded here as" its name and Open the wallet, which lands on Wallets.
/// Regression: A wallet loaded here could not be checked again against a device.
/// Owner: app
#[test]
fn a_wallet_loaded_here_is_picked_and_reads_loaded_here() {
    let wallet = savings();
    for size in SIZES {
        let mut run = check_with(size, &[("savings.txt", &wallet)]);
        pick_file(&mut run);
        touch_onward(&mut run);
        run.hold(&check(FlowPress::Own(Check::Confirm)));
        run.watch_text();
        run.touch(&check(FlowPress::Own(Check::AnotherSetup)));
        run.rest();
        run.watch_text();
        let loaded = drawn_check(&run, |p| matches!(p, Check::SetupWallet(_)))
            .expect("the loaded wallet's row");
        run.touch(&loaded);
        run.rest();
        run.watch_text();
        assert!(
            run.texts().iter().any(|t| t.starts_with("Loaded here as")),
            "{size:?}: {:?}",
            run.texts()
        );
        assert!(shows(&run, EN.made_wallet_open), "{size:?}");
        touch_onward(&mut run);
        let wallets = faraday_device::anchor(faraday_device::Page::Wallets(
            faraday_wallets_area::Page::Wallets,
        ));
        assert_eq!(run.page(), (wallets.scope, wallets.n), "{size:?}");
    }
}

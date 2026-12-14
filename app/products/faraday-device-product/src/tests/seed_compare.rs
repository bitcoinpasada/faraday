//! My seed makes my wallet's Compare with the wallet app's, pressed as drawn and answered by the
//! real session (`docs/FLOWS.md`, My seed makes my wallet): the phrase typed, an account picked,
//! Compare opened, a value typed and compared, and the one answer line read. The values are
//! `tools/vectors/seed-check/compare.json`, made by btclib and Bitcoin Core's `segwit_addr`, not
//! by Faraday's code.

use faraday_port::event::{Input, Key};
use faraday_present::{FlowPress, Pressed as _};
use faraday_seed_checks::{Account, Press as SeedPress};
use faraday_strings::EN;

use super::{Run, go_to};
use crate::{AppPress, Press};

/// The small panel and a wide window.
const SIZES: [(u16, u16, u16); 2] = [(480, 640, 286), (1280, 800, 160)];

const VECTORS: &str = include_str!("../../../../../tools/vectors/seed-check/compare.json");

/// The first string of the vectors named `key`.
fn vector(key: &str) -> &'static str {
    let field = format!("\"{key}\": \"");
    let start = VECTORS.find(&field).expect("the vector is in the file") + field.len();
    let end = VECTORS[start..].find('"').expect("the vector ends") + start;
    &VECTORS[start..end]
}

/// A press of the seed check's own.
fn seed(is: impl Fn(&SeedPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Checks(
                faraday_checks_area::Press::SeedChecks(FlowPress::Own(own))
            ))) if is(own)
        )
    }
}

fn seed_page() -> (&'static str, u32) {
    let page = faraday_device::anchor(faraday_device::Page::Checks(
        faraday_checks_area::Page::SeedCheck,
    ));
    (page.scope, page.n)
}

/// My seed makes my wallet opened from the Check page, the vectors' phrase typed, No passphrase,
/// `account` picked, and Compare with the wallet app's opened with its field pressed.
pub(super) fn comparing(size: (u16, u16, u16), account: Account) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::Checks(faraday_checks_area::Page::Check),
        faraday_home::Place::Check,
    );
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Checks(faraday_checks_area::Press::Check(
            faraday_kernel::Tool::SeedCheck,
        )),
    )));
    run.rest();
    assert_eq!(run.page(), seed_page(), "{size:?}: the seed check is open");
    run.touch_where(seed(|p| {
        matches!(p, SeedPress::Ways(faraday_ways_in::Press::Form(c))
            if *c == faraday_forms::Form::Words.code())
    }));
    run.rest();
    run.typed(vector("phrase"));
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    run.touch_where(seed(|p| *p == SeedPress::NoPass));
    run.rest();
    run.touch_where(seed(|p| *p == SeedPress::Pick(account)));
    run.rest();
    run.touch_where(seed(|p| *p == SeedPress::Compare));
    run.rest();
    run.touch_where(seed(|p| matches!(p, SeedPress::CompareField(_))));
    run.rest();
    run
}

/// Turns the wheel down the page until `line` is drawn; whether it was.
fn wheels_to(run: &mut Run, line: &str) -> bool {
    for _ in 0..30 {
        if run.texts().join(" ").contains(line) {
            return true;
        }
        // On a wide window the card scrolls apart from the pane beside it: the wheel turns over
        // both, as `Run::wheel_until` turns it.
        for x in [240, 900] {
            run.input(Input::Wheel {
                at: run.over_the_page(x, 320),
                dx: 0,
                dy: 40,
            });
        }
        run.rest();
    }
    run.texts().join(" ").contains(line)
}

/// Invariant: On the small panel and a wide window, BIP-84's change address 7 of the phrase typed in Compare with the wallet app's and compared by the button reads "Matches" and the address's index and path, as the published vector derives it.
/// Regression: The compare cannot be reached or worked on the device, or the session's search does not find an address of the account picked.
/// Owner: app
#[test]
fn a_change_address_typed_matches_its_index_and_path() {
    for size in SIZES {
        let mut run = comparing(size, Account::NativeSegwit);
        run.typed(vector("bip84_change_7"));
        run.rest();
        run.touch_where(seed(|p| *p == SeedPress::CompareGo));
        run.rest();
        assert!(
            wheels_to(&mut run, EN.seed_check_matches),
            "{size:?}: {:?}",
            run.texts()
        );
        let line = faraday_strings::fill(EN.seed_check_found_change, &["7", "m/84h/0h/0h/1/7"]);
        assert!(wheels_to(&mut run, &line), "{size:?}: {:?}", run.texts());
    }
}

/// Invariant: On the small panel and a wide window, the vectors' 2-of-3 wallet typed in Compare with the wallet app's on the Multisig account and compared by Enter reads "Matches" and that this seed is key 2 of the wallet.
/// Regression: Enter in the field does not compare, or a wallet's descriptor is not read as the wallet this seed is a cosigner of.
/// Owner: app
#[test]
fn a_multisig_wallet_typed_names_this_seeds_key() {
    for size in SIZES {
        let mut run = comparing(size, Account::Multisig);
        run.typed(vector("wallet"));
        run.input(Input::Key(Key::Enter));
        run.rest();
        assert!(
            wheels_to(&mut run, EN.seed_check_matches),
            "{size:?}: {:?}",
            run.texts()
        );
        let line = faraday_strings::fill(EN.seed_check_key_of, &["2", "2", "3"]);
        assert!(wheels_to(&mut run, &line), "{size:?}: {:?}", run.texts());
    }
}

/// Invariant: BIP-84's account zpub with no origin, compared, is refused with the no-origin line, on the small panel and a wide window.
/// Regression: A bare xpub is compared by guessing its origin, which Faraday refuses everywhere.
/// Owner: app
#[test]
fn a_key_with_no_origin_is_refused() {
    const BIP84_ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
    for size in SIZES {
        let mut run = comparing(size, Account::NativeSegwit);
        run.typed(BIP84_ZPUB);
        run.rest();
        run.touch_where(seed(|p| *p == SeedPress::CompareGo));
        run.rest();
        assert!(
            wheels_to(&mut run, EN.create_scan_no_origin),
            "{size:?}: {:?}",
            run.texts()
        );
    }
}

//! My seed makes my wallet in Faraday Demo's Practice, run whole by drawn presses: the sample seed
//! its Seed card offers, and the sample key its Compare offers (`docs/MODES.md` §6).

use faraday_present::FlowPress;
use faraday_seed_checks::{Account, Press as Check};
use faraday_strings::EN;

use super::Run;
use super::aids::open_tool;
use super::messages_samples::{settle, texts};
use crate::Press;

fn checks(is: impl Fn(&Check) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(faraday_online::Press::Device(faraday_device::Press::Checks(
            faraday_checks_area::Press::SeedChecks(FlowPress::Own(c))
        ))) if is(c))
    }
}

/// Invariant: In Practice, My seed makes my wallet's Seed card offers a sample seed, whose words are taken as typed; at its Result, Compare's empty field offers the account's own key, which Compare then finds to be the seed's.
/// Regression: Neither was offered, so in Practice a person had to type a sample's words to try the check, and had no value to compare (main's `seed_use_sample` and `seed_compare_use_sample`).
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn the_seed_card_and_compare_offer_practices_samples() {
    let mut run = Run::start_at(1280, 3000, 160);
    run.runtime.record_ink(true);
    settle(&mut run);
    open_tool(&mut run, faraday_kernel::Tool::SeedCheck);
    settle(&mut run);
    let sample = checks(|c| *c == Check::Sample);
    for press in [
        Check::Sample,
        Check::NoPass,
        Check::Pick(Account::NativeSegwit),
    ] {
        run.touch_where(&checks(|c| *c == press));
        settle(&mut run);
    }
    assert!(!run.draws_where(&sample), "no field is open to fill");
    run.touch_where(&checks(|c| *c == Check::Compare));
    settle(&mut run);
    run.touch_where(&sample);
    settle(&mut run);
    assert!(!run.draws_where(&sample), "the field holds it");
    run.touch_where(&checks(|c| *c == Check::CompareGo));
    settle(&mut run);
    assert!(
        texts(&run).iter().any(|t| t == EN.seed_check_matches),
        "{:?}",
        texts(&run)
    );
}

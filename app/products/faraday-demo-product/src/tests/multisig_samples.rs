//! Check a multisig setup in Faraday Demo, run whole by drawn presses: Practice's Use a sample
//! on the Setup card puts the sample wallets of several keys in the pick, and each shows its
//! Result (`docs/MODES.md` §6;
//! `docs/FLOWS.md`, Check a multisig setup).

use faraday_present::FlowPress;
use faraday_seed_checks::Press as Check;

use super::Run;
use super::messages_samples::{settle, texts};
use crate::Press;

fn checks(is: impl Fn(&Check) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(faraday_online::Press::Device(faraday_device::Press::Checks(
            faraday_checks_area::Press::SeedChecks(FlowPress::Own(c))
        ))) if is(c))
    }
}

/// The Demo in Practice, ink recorded, on Check a multisig setup's Setup card.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn on_the_setup_card() -> Run {
    use faraday_present::SearchPress as S;
    let mut run = Run::start_at(1280, 3000, 160);
    run.runtime.record_ink(true);
    settle(&mut run);
    run.touch(&Press::App(faraday_online::Press::Device(
        faraday_device::Press::Find(S::Focus),
    )));
    for c in "multisig".chars() {
        run.fixtures
            .input(&[faraday_fixture_adapters::Scripted::Key(
                faraday_port::event::Key::Char(c),
            )]);
        run.settle();
    }
    run.touch_where(&|p| {
        matches!(p, Press::App(faraday_online::Press::Device(dp))
            if matches!(faraday_device::Msg::from(dp.clone()), faraday_device::Msg::Find(S::Tool(t)) if t == faraday_kernel::Tool::MultisigCheck))
    });
    settle(&mut run);
    run
}

fn result_drawn(run: &Run) -> bool {
    texts(run).iter().any(|t| t.contains("Step 2 of 2"))
}

/// The rows of the Setup card's pick, as drawn, in order.
fn setup_rows(run: &Run) -> Vec<Press> {
    run.runtime
        .hits()
        .iter()
        .filter(|h| checks(|c| matches!(c, Check::SetupFile(_)))(&h.press))
        .map(|h| h.press.clone())
        .collect()
}

/// Invariant: In Practice, Check a multisig setup offers Use a sample; pressed, the sample setups come into the Inbox and stand in the Setup card's pick, and each reads as a Result.
/// Regression: Use a sample was not on Check a multisig setup, so Practice had no setup to check.
/// Owner: app
#[test]
fn practices_sample_setups_stand_in_the_pick_and_each_reads() {
    let mut run = on_the_setup_card();
    let sample = checks(|c| *c == Check::Sample);
    assert!(
        run.draws_where(&sample),
        "Practice offers Use a sample: {:?}",
        texts(&run)
    );
    assert!(setup_rows(&run).is_empty(), "nothing to pick before");
    run.touch_where(&sample);
    settle(&mut run);
    let rows = setup_rows(&run);
    assert!(rows.len() >= 2, "the samples are rows: {:?}", texts(&run));
    for row in &rows {
        run.touch_where(&|p| p == row);
        settle(&mut run);
        assert!(result_drawn(&run), "a sample: {:?}", texts(&run));
        run.touch_where(&checks(|c| *c == Check::AnotherSetup));
        settle(&mut run);
    }
}

//! Check a multisig setup in Faraday Demo, run whole by drawn presses: Practice's Use a sample
//! on the Setup card reads a sample wallet of several keys and shows its Result, and the last
//! sample is the one whose checksum fails, which the Setup card refuses (`docs/MODES.md` §6;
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

/// Invariant: In Practice, Check a multisig setup offers Use a sample; pressed, the first sample wallet's Result opens; Another setup and Use a sample again step through the samples, and the last, whose checksum is wrong, stays on the Setup card with the checksum refusal and opens no Result.
/// Regression: Use a sample was not on Check a multisig setup, so Practice had no setup to check.
/// Owner: app
#[test]
fn practices_sample_setups_open_a_result_and_the_last_is_refused() {
    let mut run = on_the_setup_card();
    let sample = checks(|c| *c == Check::Sample);
    assert!(
        run.draws_where(&sample),
        "Practice offers Use a sample: {:?}",
        texts(&run)
    );
    run.touch_where(&sample);
    settle(&mut run);
    assert!(result_drawn(&run), "the first sample: {:?}", texts(&run));
    let another = checks(|c| *c == Check::AnotherSetup);
    assert!(
        run.draws_where(&another),
        "Another setup is drawn: {:?}",
        texts(&run)
    );
    let mut refused = false;
    for _ in 0..12 {
        run.touch_where(&checks(|c| *c == Check::AnotherSetup));
        settle(&mut run);
        assert!(run.draws_where(&sample), "{:?}", texts(&run));
        run.touch_where(&sample);
        settle(&mut run);
        if !result_drawn(&run) {
            refused = texts(&run)
                .iter()
                .any(|t| t.starts_with("The descriptor checksum is wrong"));
            break;
        }
    }
    assert!(
        refused,
        "the broken sample is refused on the Setup card: {:?}",
        texts(&run)
    );
}

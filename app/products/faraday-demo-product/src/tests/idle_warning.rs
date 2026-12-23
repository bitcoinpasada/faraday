//! The idle warning in Faraday Demo: the next key or Back puts it away and does nothing else,
//! as on the device (both products ask `faraday_device::frame::warning_keys`).

use faraday_port::event::{Input, Key};

use super::Run;
use crate::Press;

/// Whether the idle warning's Keep working is drawn on the top layer.
fn warning_up(run: &Run) -> bool {
    run.draws_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Power(
                faraday_power::Press::Away
            )))
        )
    })
}

/// A Demo holding the sample wallets, left alone until the idle warning comes up.
fn at_the_warning() -> Run {
    let mut run = Run::start();
    run.load_samples();
    let page = run.page();
    for _ in 0..90 {
        if warning_up(&run) {
            break;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    assert!(warning_up(&run), "the idle warning came up");
    assert_eq!(run.page(), page, "the warning did not move the page");
    run
}

/// Invariant: The idle warning takes the next key in Faraday Demo as on the device: the warning goes and the page under it is where it was.
/// Regression: The root loses its call to the device's rule for the warning, so a key leaves the warning up.
/// Owner: app
#[test]
fn the_demos_idle_warning_takes_a_key_and_goes() {
    let mut run = at_the_warning();
    let page = run.page();
    run.input(Input::Key(Key::Char('c')));
    assert!(!warning_up(&run), "the key put the warning away");
    assert_eq!(run.page(), page, "it did nothing else");
}

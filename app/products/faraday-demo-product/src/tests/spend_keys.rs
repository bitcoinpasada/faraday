//! A spend short of a key in Faraday Demo (`docs/WALLETS.md` §4), run whole by drawn presses: the
//! samples loaded, every key removed, and a sample key typed from Signers back to the same spend.

use faraday_present::FlowPress as F;
use faraday_spend::Press as S;
use faraday_ways_in::Press as W;

use super::Run;
use super::messages_samples::settle;
use crate::Press;

fn device(is: impl Fn(&faraday_device::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(faraday_online::Press::Device(d)) if is(d))
}

fn spend(is: impl Fn(&F<faraday_spend::Step, S>) -> bool) -> impl Fn(&Press) -> bool {
    device(
        move |d| matches!(d, faraday_device::Press::Signing(faraday_signing_area::Press::Spend(s)) if is(s)),
    )
}

/// The hold of Remove every key's sheet, held to its end.
fn keys_removed(run: &mut Run) {
    use faraday_port::event::{Input, TouchPhase};
    settle(run);
    let hold = Press::App(faraday_online::Press::Device(faraday_device::Press::Power(
        faraday_power::Press::RemoveKeys,
    )));
    let hits = run.runtime.hits();
    let rect = hits.iter().find(|h| h.press == hold).map(|h| h.rect);
    let rect = rect.expect("the hold is drawn");
    let at = faraday_port::values::Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    let touch = |phase| Input::Touch { at, phase };
    run.input(touch(TouchPhase::Down));
    for _ in 0..30 {
        run.fixtures.advance(100);
        run.settle();
    }
    run.input(touch(TouchPhase::Up));
    settle(run);
}

/// Invariant: In Faraday Demo, Signers of a sample wallet's spend short of a key offers Scan a key and Type the words, and Type the words opens Add a key, from which Back comes back to the spend still on Signers.
/// Regression: The Demo's Signers offered no way to bring a missing key.
/// Owner: app
#[test]
fn the_demos_signers_brings_a_missing_key() {
    {
        let size = (1280, 3000, 160);
        let (unsigned, _) = faraday_testkit::spend().expect("the Savings spend");
        let carry = faraday_port::storage::Carry {
            inbox: vec![(
                faraday_port::Text::of("savings.psbt"),
                faraday_port::bytes::Bytes::new(unsigned),
            )],
            outbox: Vec::new(),
            kept: Vec::new(),
        };
        let mut run = Run::start_with(size.0, size.1, size.2, Some(carry));
        super::open_remove_every_key_sheet(&mut run);
        keys_removed(&mut run);
        run.touch(&Press::App(faraday_online::Press::Open(
            faraday_online::Page::Device(faraday_device::Page::Home),
        )));
        settle(&mut run);
        run.touch_where(&device(|d| {
            matches!(
                d,
                faraday_device::Press::Home(faraday_home::Press::Session(
                    faraday_present::SessionPress::Sign(_)
                ))
            )
        }));
        settle(&mut run);
        let words = spend(|s| {
            let form = faraday_forms::Form::Words.code();
            matches!(s, F::Own(S::Ways(W::Form(f))) if *f == form)
        });
        let scan = spend(|s| matches!(s, F::Own(S::Ways(W::Scan))));
        let forward = spend(|s| matches!(s, F::Forward(_)));
        for _ in 0..30 {
            if run.draws_where(&words) {
                break;
            }
            run.touch_where(&forward);
            settle(&mut run);
        }
        assert!(run.draws_where(&scan), "{size:?}: Scan a key");
        run.touch_where(&words);
        settle(&mut run);
        assert!(!run.draws_where(&words), "{size:?}: Add a key opened");
        run.input(faraday_port::event::Input::Back);
        settle(&mut run);
        assert!(run.draws_where(&words), "{size:?}: back on Signers");
    }
}

//! Tools' GPG key tile in Faraday Demo, which runs in Practice: the question it asks first offers
//! Make a key and Cancel, and Restore from a paperkey is dimmed (`docs/DEMO.md` §4, as `main`).

use super::{Run, wheel_to};
use crate::Press;

fn gpg_ask(is: fn(&faraday_device::GpgAskPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::GpgAsk(a))) if is(a)
        )
    }
}

/// Invariant: In Faraday Demo's Practice, the GPG key tile's question offers Make a key and Cancel and draws Restore from a paperkey dimmed: it has no press there, so no restore begins.
/// Regression: Restore from a paperkey was drawn live in Practice, where main dims it as it dims Make.
/// Owner: app
#[test]
fn the_gpg_key_question_dims_restore_in_practice() {
    let mut run = Run::start();
    let tools = |p: &Press| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Tools)
            )))
        ) || *p
            == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
                faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            )))
    };
    run.touch_where(&tools);
    let tile = |p: &Press| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::GpgKey),
        )))
    };
    wheel_to(&mut run, &tile);
    run.touch_where(&tile);
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
    let make = gpg_ask(|a| *a == faraday_device::GpgAskPress::Make);
    let restore = gpg_ask(|a| *a == faraday_device::GpgAskPress::Restore);
    let cancel = gpg_ask(|a| *a == faraday_device::GpgAskPress::Cancel);
    assert!(run.draws_where(&make), "the question offers Make a key");
    assert!(run.draws_where(&cancel), "the question offers Cancel");
    assert!(
        !run.draws_where(&restore),
        "Restore from a paperkey takes no press in Practice"
    );
}

//! New key from Tools in Faraday Demo ends on its result card as it does on the device: Practice
//! puts a sample in the key made, and the card names that key, with Make a wallet with this key,
//! Another and Done. Walked by presses on the drawn hits, through the quiz.

use faraday_keygen::Press as P;
use faraday_present::FlowPress;

use super::Run;
use crate::Press;

pub(super) fn new_key(p: FlowPress<faraday_keygen::Step, P>) -> Press {
    Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
        faraday_keys_area::Press::KeyGen(p),
    )))
}

pub(super) fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

pub(super) fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

/// New key open on its Start, on a window of this size.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
pub(super) fn on_new_key_at(width: u16, height: u16, dpi: u16) -> Run {
    let mut run = Run::start_at(width, height, dpi);
    run.runtime.record_ink(true);
    // The quiz's order is the system's randomness.
    run.fixtures.randomness([0x5a; 32]);
    settle(&mut run);
    run.touch_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Tools)
            )))
        ) || *p
            == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
                faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            )))
    });
    let tile = |p: &Press| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::NewKey),
        )))
    };
    if width < 600 {
        bring(&mut run, &tile);
    }
    run.touch_where(&tile);
    settle(&mut run);
    run
}

/// Invariant: On the small panel, the reason Practice refuses Continue on Randomness is drawn inside the window as the press is made, with no scrolling to find it.
/// Regression: A refused press's reason was drawn at the card's end, out of sight on the small panel under a card taller than the window.
/// Owner: app
#[test]
fn the_reason_a_refused_press_gives_is_in_view_on_the_small_panel() {
    let mut run = on_new_key_at(480, 640, 286);
    let shares = faraday_keygen::Start::Make(faraday_forms::Form::Slip39).index();
    let next = new_key(FlowPress::continue_hit());
    for press in [
        new_key(FlowPress::Own(P::Others)),
        new_key(FlowPress::Own(P::Start(shares))),
        next.clone(),
    ] {
        bring(&mut run, &|p| *p == press);
        run.touch_where(&|p| *p == press);
        settle(&mut run);
    }
    bring(&mut run, &|p| *p == next);
    run.touch_where(&|p| *p == next);
    let reason = faraday_strings::EN.practice_refused;
    settle(&mut run);
    let at = faraday_app_test::ink_text_rect(run.runtime.seen().ink, reason);
    let (_, y, _, h) = at.unwrap_or_else(|| panic!("the reason is drawn: {:?}", texts(&run)));
    assert!(
        y >= 0 && y + h <= 640,
        "the reason is inside the 640 high window: y {y}, h {h}"
    );
}

/// Wheels the small panel's page, with the pointer over it, until a drawn control's press `is`.
fn bring(run: &mut Run, is: &dyn Fn(&Press) -> bool) {
    for _ in 0..40 {
        if run.draws_where(is) {
            return;
        }
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 320 },
            dx: 0,
            dy: 40,
        });
        settle(run);
    }
}

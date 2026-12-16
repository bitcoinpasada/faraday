//! New key from Tools in Faraday Demo ends on its result card as it does on the device: Practice
//! puts a sample in the key made, and the card names that key, with Make a wallet with this key,
//! Another and Done. Walked by presses on the drawn hits, through the quiz.

use faraday_keygen::Press as P;
use faraday_present::FlowPress;

use super::Run;
use crate::Press;

fn new_key(p: FlowPress<faraday_keygen::Step, P>) -> Press {
    Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
        faraday_keys_area::Press::KeyGen(p),
    )))
}

fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

/// New key open on its Start, from Home's Tools.
fn on_new_key() -> Run {
    on_new_key_at(1280, 800, 96)
}

/// New key open on its Start, on a window of this size.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn on_new_key_at(width: u16, height: u16, dpi: u16) -> Run {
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

/// New key made on coins through Lock in, the words written down and the quiz skipped: on the
/// result card.
fn on_the_card() -> Run {
    let mut run = on_new_key();
    for press in [
        FlowPress::Own(P::Start(0)),
        FlowPress::Own(P::Making(faraday_key_making::Press::Words(12))),
        FlowPress::Own(P::Making(faraday_key_making::Press::Way(
            faraday_key_making::Way::Coins.index(),
        ))),
    ] {
        run.touch(&new_key(press));
        settle(&mut run);
    }
    run.fixtures
        .input(&[faraday_fixture_adapters::Scripted::Text(
            faraday_text::Text::of(&"HTT".repeat(43)[..128]),
        )]);
    settle(&mut run);
    let next = new_key(FlowPress::continue_hit());
    run.touch_where(&|p| *p == next);
    settle(&mut run);
    run.touch_where(&|p| *p == new_key(FlowPress::Own(P::Lock)));
    settle(&mut run);
    // The words written down, the quiz skipped (two presses), the quiz done.
    run.touch_where(&|p| *p == next);
    settle(&mut run);
    let skip = new_key(FlowPress::Own(P::Making(faraday_key_making::Press::Skip)));
    for _ in 0..2 {
        run.touch_where(&|p| *p == skip);
        settle(&mut run);
    }
    run.touch_where(&|p| *p == next);
    settle(&mut run);
    run
}

/// Invariant: In Faraday Demo a key made from Tools ends on its result card after the quiz, with the key's fingerprint, Make a wallet with this key, Another and Done; Another begins New key again on its Start.
/// Regression: The quiz's Done ended the flow at once, so the Demo showed no card and nothing of the key made.
/// Owner: app
#[test]
fn a_key_made_in_the_demo_ends_on_its_result_card_and_another_begins_again() {
    let mut run = on_the_card();
    let drawn = |run: &Run, p: Press| run.draws_where(&|q| *q == p);
    assert!(
        texts(&run)
            .iter()
            .any(|t| t.contains(faraday_strings::EN.keygen_result_made)),
        "the card is titled: {:?}",
        texts(&run)
    );
    assert!(drawn(&run, new_key(FlowPress::Own(P::Wallet))));
    assert!(drawn(&run, new_key(FlowPress::Own(P::Another))));
    assert!(drawn(&run, new_key(FlowPress::continue_hit())));
    run.touch_where(&|p| *p == new_key(FlowPress::Own(P::Another)));
    settle(&mut run);
    assert!(!drawn(&run, new_key(FlowPress::Own(P::Another))));
    assert!(
        drawn(&run, new_key(FlowPress::Own(P::Start(0)))),
        "New key begins on its Start"
    );
}

/// Invariant: In Practice, Make SLIP-39 shares opens its Length, and on Randomness no source is taken and Continue says it is not available in Practice.
/// Regression: Practice dealt a set of shares, a secret a person could take away as if it were a key of their own.
/// Owner: app
#[test]
fn practice_takes_no_source_for_slip39_shares() {
    let mut run = on_new_key();
    let shares = faraday_keygen::Start::Make(faraday_forms::Form::Slip39).index();
    let next = new_key(FlowPress::continue_hit());
    for press in [
        new_key(FlowPress::Own(P::Others)),
        new_key(FlowPress::Own(P::Start(shares))),
        next.clone(),
    ] {
        run.touch_where(&|p| *p == press);
        settle(&mut run);
    }
    let randomness = |run: &Run| {
        texts(run)
            .iter()
            .any(|t| t == faraday_strings::EN.dice_procedure_hashed)
    };
    assert!(randomness(&run), "the sources: {:?}", texts(&run));
    assert!(
        !run.draws_where(&|p| {
            matches!(
                p,
                Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
                    faraday_keys_area::Press::KeyGen(FlowPress::Own(P::Making(
                        faraday_key_making::Press::Way(_)
                    )))
                )))
            )
        }),
        "no source takes a press"
    );
    run.touch_where(&|p| *p == next);
    settle(&mut run);
    assert!(
        texts(&run)
            .join(" ")
            .contains(faraday_strings::EN.practice_refused),
        "{:?}",
        texts(&run)
    );
    assert!(randomness(&run), "the step stays");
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

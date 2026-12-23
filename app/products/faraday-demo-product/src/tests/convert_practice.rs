//! Convert a seed's typed sources in Faraday Demo's Practice, by drawn presses: LND's published
//! aezeed is open, put in by the strip's Use a sample, and a SLIP-39 set is dimmed, as any new
//! set is (`docs/SEED-CONVERSION.md` §7).

use faraday_convert::{Press as C, Target};
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;

use super::Run;
use crate::Press;

/// The 16-byte seed of LND's published aezeed, Practice's sample (its entropy).
const AEZEED_SEED: &str = "81b637d86359e6960de795e41e0b4cfd";

fn convert(is: impl Fn(&C) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::Convert(FlowPress::Own(c))
            ))) if is(c)
        )
    }
}

fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// A wide Demo that records what it draws.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn wide_recording() -> Run {
    let mut run = Run::start_at(1280, 800, 96);
    run.runtime.record_ink(true);
    run
}

fn texts(run: &Run) -> String {
    faraday_app_test::ink_texts(run.runtime.seen().ink).join(" ")
}

/// Convert opened from Home's Tools, with From's Other forms open.
fn at_other_forms(run: &mut Run) {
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
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::Convert),
        )))
    });
    run.touch_where(&convert(|c| {
        *c == C::Ways(faraday_ways_in::Press::OtherForms)
    }));
    settle(run);
}

/// Invariant: In Faraday Demo's Practice, the aezeed's card on Convert's From takes LND's published aezeed from the strip's Use a sample, Enter reads it, and its master seed in hex is the aezeed's 16 bytes; the SLIP-39 set's way stays drawn and takes no press.
/// Regression: Practice refused LND's published aezeed (DEMO §6), or its Use a sample put nothing in the card; or the SLIP-39 set's card opened in Practice, where a share made would look like a real backup.
/// Owner: app
#[test]
fn practice_converts_the_sample_aezeed_and_dims_a_set() {
    let mut run = wide_recording();
    settle(&mut run);
    at_other_forms(&mut run);
    let set = || faraday_ways_in::Press::Form(faraday_forms::Form::Slip39.code());
    assert!(run.draws_where(&convert(|c| *c == C::Ways(set()))));
    run.touch_where(&convert(|c| *c == C::Ways(set())));
    settle(&mut run);
    assert!(
        !run.draws_where(&convert(|c| matches!(
            c,
            C::Ways(faraday_ways_in::Press::Field(_))
        ))),
        "the set's card stays shut in Practice"
    );
    run.touch_where(&convert(|c| *c == C::Ways(faraday_ways_in::Press::Aezeed)));
    settle(&mut run);
    run.touch_where(&convert(|c| *c == C::Sample));
    settle(&mut run);
    run.input(Input::Key(Key::Enter));
    settle(&mut run);
    run.touch_where(&convert(|c| *c == C::To(Target::SeedHex.place())));
    settle(&mut run);
    run.touch_where(&convert(|c| *c == C::Show));
    settle(&mut run);
    run.touch_if_drawn(&|p| {
        use faraday_present::Pressed as _;
        p.kind() == "faraday-devices.Understood"
    });
    settle(&mut run);
    let drawn = texts(&run);
    assert!(drawn.contains(AEZEED_SEED), "the sample's seed: {drawn}");
}

/// The line that says how many words are in the aezeed's box.
fn typed(count: &str) -> String {
    faraday_strings::fill(faraday_strings::EN.lightning_an_aezeed, &[count])
}

/// LND's published aezeed, as a person would copy it: capitals, a line break and double spaces.
const AEZEED_COPIED: &str = "Above judge emerge veteran reform crunch system all snap please\n shoulder vault  hurt city quarter cover enlist swear success suggest drink wagon enrich body\n";

/// Invariant: In Faraday Demo, Ctrl+V in the aezeed's box puts the clipboard's words in as lower case words with single spaces, the count typed says 24, a text with a digit in it is not taken, and Enter reads what was pasted.
/// Regression: The aezeed's box took no paste, so its 24 words could only be typed a letter at a time, or a copy with capitals and a line break went into the box as it was.
/// Owner: app
#[test]
fn the_aezeed_is_pasted_in_as_typed() {
    let mut run = wide_recording();
    settle(&mut run);
    at_other_forms(&mut run);
    run.touch_where(&convert(|c| *c == C::Ways(faraday_ways_in::Press::Aezeed)));
    settle(&mut run);
    run.touch_where(&convert(|c| {
        *c == C::Ways(faraday_ways_in::Press::Field(
            faraday_text_field::Press::Field,
        ))
    }));
    run.fixtures.clipboard("above 4bandon");
    run.input(Input::Key(Key::Paste));
    settle(&mut run);
    assert!(
        !texts(&run).contains("4bandon") && texts(&run).contains(&typed("0")),
        "a text with a digit is not taken: {}",
        texts(&run)
    );
    run.fixtures.clipboard(AEZEED_COPIED);
    run.input(Input::Key(Key::Paste));
    settle(&mut run);
    let drawn = texts(&run);
    assert!(
        drawn.contains(&typed("24")) && drawn.contains("enrich body"),
        "the words as typed: {drawn}"
    );
    run.input(Input::Key(Key::Enter));
    settle(&mut run);
    run.touch_where(&convert(|c| *c == C::To(Target::SeedHex.place())));
    settle(&mut run);
    run.touch_where(&convert(|c| *c == C::Show));
    settle(&mut run);
    run.touch_if_drawn(&|p| {
        use faraday_present::Pressed as _;
        p.kind() == "faraday-devices.Understood"
    });
    settle(&mut run);
    assert!(
        texts(&run).contains(AEZEED_SEED),
        "Enter read the words pasted: {}",
        texts(&run)
    );
}

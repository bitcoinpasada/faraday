//! The caution against a real seed under what Faraday Demo lets a person type a secret in
//! (`docs/MODES.md` §5.4): one line a step, in every mode.

use faraday_forms::Form;
use faraday_kernel::Tool;
use faraday_lightning::{LightningPress, NodeSource};
use faraday_present::FlowPress;
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::Run;
use super::vault_aids::{on_unlock, sample_vault, settle};
use crate::Press;

fn add_key(is: impl Fn(&faraday_add_key::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::AddKey(a)
            ))) if is(a)
        )
    }
}

/// Add a key on `form`, opened from Tools by drawn hits, its Other forms opened first where the
/// form is not among the first ways.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn on_form(form: Form) -> Run {
    let mut run = Run::start_at(1280, 800, 96);
    run.runtime.record_ink(true);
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
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
        )))
    });
    let pick = add_key(move |a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::Form(c)) if *c == form.code()
        )
    });
    if !run.draws_where(&pick) {
        run.touch_where(&add_key(|a| {
            matches!(
                a,
                faraday_add_key::Press::Ways(faraday_ways_in::Press::OtherForms)
            )
        }));
    }
    run.touch_where(&pick);
    settle(&mut run);
    run.touch_where(&add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::Field(
                faraday_text_field::Press::Field
            ))
        )
    }));
    settle(&mut run);
    run
}

/// How many times the line is drawn.
fn cautions(run: &Run) -> usize {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
        .join(" ")
        .matches(EN.never_real_seed)
        .count()
}

#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn read(run: &mut Run) {
    run.runtime.record_ink(true);
    settle(run);
}

/// The Tools tile of `tool`, pressed from the start.
fn on_tool(tool: Tool) -> Run {
    let mut run = Run::start_at(1280, 800, 96);
    read(&mut run);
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
    settle(&mut run);
    let tile = |p: &Press| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(tool),
        )))
    };
    // The tile is turned to over the page, as a person scrolls to it.
    run.touch_where(&tile);
    settle(&mut run);
    run
}

/// Invariant: In Faraday Demo each step a seed or a secret is typed in carries the caution against a real one once: Add a key's words, its one-line forms with their passphrase, a Lightning node's words, a vault's passphrase, and the scanner a seed can be read by.
/// Regression: The line was drawn under no field, so nothing on an online computer told a person not to type a real seed into it.
/// Owner: app
#[test]
fn every_step_that_takes_a_secret_cautions_against_a_real_one_once() {
    for form in [Form::Slip39, Form::Xprv] {
        assert_eq!(cautions(&on_form(form)), 1, "{form:?}");
    }
    assert_eq!(cautions(&on_tool(Tool::AddKey)), 1, "Add a key's words");

    let mut run = on_tool(Tool::LightningNode);
    assert_eq!(cautions(&run), 0, "nothing is typed yet");
    run.touch_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
                faraday_tools_area::Press::Lightning(faraday_lightning::Press::Lightning(
                    FlowPress::Own(LightningPress::Pick(NodeSource::CoreLightning))
                ))
            )))
        )
    });
    settle(&mut run);
    assert_eq!(cautions(&run), 1, "a Lightning node's words");

    let mut run = sample_vault();
    read(&mut run);
    on_unlock(&mut run);
    assert_eq!(cautions(&run), 1, "a vault's passphrase");

    let mut run = Run::start_cameras(1024, 600, 170, &["Camera"]);
    read(&mut run);
    run.touch(&Press::App(faraday_online::Press::Device(
        faraday_device::Press::OpenScan,
    )));
    settle(&mut run);
    assert!(run.draws_where(&|p| p.kind() == "faraday-scan.Cancel"));
    assert_eq!(cautions(&run), 1, "the scanner");
}

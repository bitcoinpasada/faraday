//! The caution against a real seed under what Faraday Demo lets a person type a secret in
//! (`docs/MODES.md` §5.4): one line a step, in every mode.

use faraday_forms::Form;
use faraday_kernel::Tool;
use faraday_lightning::{LightningPress, NodeSource};
use faraday_port::event::Input;
use faraday_port::values::Point;
use faraday_present::FlowPress;
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::Run;
use super::vault_aids::{on_unlock, sample_vault, settle};
use super::ways_in_paste::on_form;
use crate::Press;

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
    // The catalog is at the left; the wheel turns what is under it.
    for _ in 0..40 {
        if run.draws_where(&tile) {
            break;
        }
        run.input(Input::Wheel {
            at: Point { x: 400, y: 400 },
            dx: 0,
            dy: 40,
        });
        settle(&mut run);
    }
    assert!(run.draws_where(&tile), "the tile of {}", tool as u8);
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

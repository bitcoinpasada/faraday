//! Lightning node key's Core Lightning `hsm_secret` file in Files, from the stick to the node
//! id on the Node card and the node key out through the secrets sheet, by presses alone.

use faraday_fixture_adapters::Scripted;
use faraday_lightning::{LightningPress, NodeSource};
use faraday_present::FlowPress;

use super::{Kit, Run, files_press, files_press_visit};
use crate::{AppPress, Page, Press};

/// Core Lightning's node id for the plain `hsm_secret` of 32 0x01 bytes, as its own test names it.
const ONES_ID: &str = "026f61d7ee82f937f9697f4f3e44bfaaa25849cc4f526b3a57326130eba6346002";

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn with_an_hsm_secret() -> Kit {
    let dir = std::env::temp_dir().join(format!("device-product-hsm-{}", std::process::id()));
    let stick = dir.join("stick");
    std::fs::create_dir_all(&stick).expect("the kit folder");
    std::fs::write(stick.join("hsm_secret"), [1u8; 32]).expect("the file");
    Kit(dir)
}

fn lightning(is: impl Fn(&LightningPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Tools(
                faraday_tools_area::Press::Lightning(faraday_lightning::Press::Lightning(
                    FlowPress::Own(l)
                ))
            ))) if is(l)
        )
    }
}

/// Invariant: A plain `hsm_secret` brought into Files is offered on Lightning node key's Core Lightning card, its press shows the node id Core Lightning gives for it, and Out hands the node key to the secrets sheet, which asks before anything is written.
/// Regression: The file never reached the session's read, its node never came back to the page, or Out was dropped by the device instead of reaching the secrets sheet.
/// Owner: app
#[test]
fn an_hsm_secret_in_files_gives_its_node_and_out_asks_first() {
    let kit = with_an_hsm_secret();
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::FILES,
    ))));
    run.rest();
    run.touch_where(files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy)
    }));
    run.rest();
    run.fixtures.input(&[Scripted::Stick(
        faraday_port::storage::StickId(faraday_text::Text::of("stick")),
        false,
    )]);
    run.rest();
    assert!(
        run.draws_where(files_press(|f| matches!(
            f,
            faraday_files_area::FilesPress::Menu(_)
        ))),
        "the file was not brought into Files"
    );
    run.open_tool(faraday_kernel::Tool::LightningNode);
    run.touch_where(lightning(|l| {
        matches!(l, LightningPress::Pick(NodeSource::CoreLightning))
    }));
    run.rest();
    run.watch_text();
    run.touch_where(lightning(|l| matches!(l, LightningPress::File(_))));
    run.rest();
    let drawn: String = run.texts().concat();
    assert!(
        drawn.contains(ONES_ID),
        "the Node card does not show the file's node id: {:?}",
        run.texts()
    );
    let before = run.sheets();
    run.touch_where(lightning(|l| matches!(l, LightningPress::Out)));
    run.rest();
    assert_eq!(
        run.sheets(),
        before + 1,
        "Out did not open the secrets sheet"
    );
}

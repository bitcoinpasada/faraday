//! Where a stick's pull leaves the person (FLOWS, "Pulling the stick"): back on the flow the stick
//! came in during, else on Files.

use faraday_fixture_adapters::Scripted;

use super::{AppPress, Kit, Page, Press, Run, go_to};

/// The Tools catalog, from Home.
pub(super) fn to_tools(run: &mut Run) {
    go_to(
        run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
}

/// Add a key opened from the Tools catalog, nothing typed.
pub(super) fn on_add_a_key(run: &mut Run) {
    to_tools(run);
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
}

/// Home, by its destination.
pub(super) fn to_home(run: &mut Run) {
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
}

/// The stick put in (`true`) or pulled, and the run left to settle.
fn stick(run: &mut Run, id: &faraday_port::storage::StickId, inn: bool) {
    run.fixtures.input(&[Scripted::Stick(id.clone(), inn)]);
    run.settle();
    run.rest();
}

/// Invariant: A stick put in on a flow (Add a key) shows Files and, once pulled, the page Add a key was opened from; put in on Home it shows Files and the pull leaves the person on Files; Files left for Home before the pull stays on Home.
/// Regression: The pull kept the person on Files whatever page the stick came in on, where `main` went back to the flow it came in during.
/// Owner: app
#[test]
fn the_pull_goes_back_to_the_flow_the_stick_came_in_during() {
    let kit = Kit::with_an_empty_stick();
    let id = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    // The kit's stick is in at the start: out, and Home shown.
    stick(&mut run, &id, false);
    run.watch_text();
    to_home(&mut run);
    let home = run.page();

    to_tools(&mut run);
    let tools = run.page();
    on_add_a_key(&mut run);
    let add_a_key = run.page();
    assert_ne!(add_a_key, home);
    stick(&mut run, &id, true);
    let files = run.page();
    assert_ne!(files, add_a_key, "Files shows the stick");
    stick(&mut run, &id, false);
    assert_eq!(run.page(), tools, "back where Add a key was opened from");

    // From Home, a menu page: the pull stays on Files.
    to_home(&mut run);
    assert_eq!(run.page(), home);
    stick(&mut run, &id, true);
    assert_eq!(
        run.page(),
        files,
        "{} sheets: {:?}",
        run.sheets(),
        run.texts()
    );
    stick(&mut run, &id, false);
    assert_eq!(run.page(), files, "the pull stays on Files");

    // Files left before the pull: the page it was left for stays.
    on_add_a_key(&mut run);
    stick(&mut run, &id, true);
    assert_eq!(run.page(), files);
    to_home(&mut run);
    stick(&mut run, &id, false);
    assert_eq!(run.page(), home, "Files was left, so nothing goes back");
}

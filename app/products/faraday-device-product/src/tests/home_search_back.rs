//! Leaving a flow a result of Home's search opened goes back to the results, the words kept.

use faraday_kernel::Tool;
use faraday_port::event::{Input, Key};
use faraday_present::{SearchPress, SessionPress};

use super::{AppPress, Page, Press, Run, has};

/// A result of Home's search.
fn result(tool: Tool) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Session(SessionPress::Search(SearchPress::Tool(tool))),
    )))
}

/// Invariant: Back from the first step of a flow a result of Home's search opened lands on Home with the words still typed and their results drawn.
/// Regression: Leaving the flow landed on Home with the words lost, so the person typed them again (main d52e47f94).
/// Owner: app
#[test]
fn back_from_a_flow_a_search_result_opened_keeps_the_words() {
    let mut run = Run::start_at(1366, 768, 96);
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    for c in "invoice".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    let found = result(Tool::Invoice);
    run.scroll_to(&found);
    run.touch(&found);
    run.rest();
    assert!(!has(&run, &found), "the result opened its flow");
    run.input(Input::Back);
    run.rest();
    run.scroll_to(&found);
    assert!(has(&run, &found), "the result is gone after Back");
}

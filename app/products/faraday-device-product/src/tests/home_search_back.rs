//! Leaving a flow a result of Home's search opened goes back to the results, the words kept.

use faraday_create::{NewKind, Press as C};
use faraday_forms::Form;
use faraday_kernel::Tool;
use faraday_port::event::{Input, Key};
use faraday_present::vault_first::VaultPress;
use faraday_present::{FlowPress, SearchPress, SessionPress};

use super::{AppPress, Page, Press, Run, create_flow, create_press, has, press_cancel};

/// A result of Home's search.
fn result(tool: Tool) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Session(SessionPress::Search(SearchPress::Tool(tool))),
    )))
}

/// The search field's press: in the top bar on a wide window, in Home's page on a phone-size one.
fn field(run: &Run) -> Press {
    let bar = Press::App(AppPress::Device(faraday_device::Press::Find(
        SearchPress::Focus,
    )));
    if has(run, &bar) {
        return bar;
    }
    Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Session(SessionPress::Search(SearchPress::Focus)),
    )))
}

/// The wide window and the phone-size one, the two that hold a search: pixels and dpi.
const SIZES: [(u16, u16, u16); 2] = [(1366, 768, 96), (412, 915, 160)];

/// Invariant: Back from the first step of a flow a result of Home's search opened lands on Home with the words still typed and their results drawn.
/// Regression: Leaving the flow landed on Home with the words lost, so the person typed them again (main d52e47f94).
/// Owner: app
#[test]
fn back_from_a_flow_a_search_result_opened_keeps_the_words() {
    for (w, h, dpi) in SIZES {
        let mut run = Run::start_at(w, h, dpi);
        run.touch(&Press::App(AppPress::Open(Page::Device(
            faraday_device::Page::Home,
        ))));
        run.rest();
        // The field is pressed first: the phone-size window takes typing only then.
        run.touch(&field(&run));
        for c in "invoice".chars() {
            run.input(Input::Key(Key::Char(c)));
        }
        run.rest();
        let found = result(Tool::Invoice);
        run.scroll_to(&found);
        run.touch(&found);
        run.rest();
        assert!(!has(&run, &found), "the result opened its flow at {w}x{h}");
        run.input(Input::Back);
        run.rest();
        run.scroll_to(&found);
        assert!(
            has(&run, &found),
            "the result is gone after Back at {w}x{h}"
        );
    }
}

/// Invariant: Cancel on the flow a result of Home's search opened, with choices made in it, lands on Home with the words still typed and their results drawn.
/// Regression: Leaving the flow landed on Home with the words lost, so the person typed them again (main d52e47f94).
/// Owner: app
#[test]
fn cancel_on_a_flow_a_search_result_opened_keeps_the_words() {
    for (w, h, dpi) in SIZES {
        let mut run = Run::start_at(w, h, dpi);
        run.touch(&Press::App(AppPress::Open(Page::Device(
            faraday_device::Page::Home,
        ))));
        run.rest();
        run.touch(&field(&run));
        for c in "wallet".chars() {
            run.input(Input::Key(Key::Char(c)));
        }
        run.rest();
        let found = result(Tool::CreateWallet);
        run.scroll_to(&found);
        run.touch(&found);
        run.rest();
        assert!(!has(&run, &found), "the result opened its flow at {w}x{h}");
        for press in [
            C::Vault(VaultPress::No),
            C::Kind(NewKind::NativeSegwit.index()),
            C::Backup(Form::Words.code()),
        ] {
            run.rest();
            let press = create_press(press);
            run.scroll_to(&press);
            run.touch(&press);
        }
        run.rest();
        let cancel = create_flow(FlowPress::Cancel);
        press_cancel(&mut run, |p| *p == cancel);
        run.rest();
        let sure = create_flow(FlowPress::CancelSure);
        if has(&run, &sure) {
            run.touch(&sure);
            run.rest();
        }
        run.scroll_to(&found);
        assert!(
            has(&run, &found),
            "the result is gone after Cancel at {w}x{h}"
        );
    }
}

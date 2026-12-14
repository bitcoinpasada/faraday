//! Check a signed message in Faraday Demo, run whole by drawn presses: Practice's Use a sample
//! puts the sample signed message in the Inbox for Check, Paste checks the clipboard's signed
//! message, and Open Files leads to the file's Check the signature (`docs/spec/09-manifest.md`,
//! `faraday-messages`; `docs/guide/check-message.md`; `docs/MODES.md` §6).

use faraday_messages::CheckPress;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::Run;
use crate::Press;

fn device(p: faraday_device::Press) -> Press {
    Press::App(faraday_online::Press::Device(p))
}

fn messages(is: impl Fn(&faraday_messages::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(faraday_online::Press::Device(faraday_device::Press::Signing(
            faraday_signing_area::Press::Messages(m)
        ))) if is(m))
    }
}

pub(super) fn check(is: impl Fn(&CheckPress) -> bool) -> impl Fn(&Press) -> bool {
    messages(move |m| matches!(m, faraday_messages::Press::Check(FlowPress::Own(c)) if is(c)))
}

pub(super) fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// A tool opened through the Demo's search, by `words` typed and its result pressed.
fn open_tool(run: &mut Run, words: &str, tool: faraday_kernel::Tool) {
    use faraday_present::SearchPress as S;
    run.touch(&device(faraday_device::Press::Find(S::Focus)));
    for c in words.chars() {
        run.fixtures
            .input(&[faraday_fixture_adapters::Scripted::Key(
                faraday_port::event::Key::Char(c),
            )]);
        run.settle();
    }
    run.touch_where(&|p| {
        matches!(p, Press::App(faraday_online::Press::Device(dp))
            if matches!(faraday_device::Msg::from(dp.clone()), faraday_device::Msg::Find(S::Tool(t)) if t == tool))
    });
    settle(run);
}

/// The lines of text the last frame drew.
pub(super) fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

/// Whether Check's verdict that the signature is valid is drawn, whatever format it names.
fn valid_drawn(run: &Run) -> bool {
    let head = EN
        .check_signature_valid
        .split("{}")
        .next()
        .unwrap_or_default();
    texts(run).iter().any(|t| t.starts_with(head))
}

/// The Demo in Practice, ink recorded, on Check a signed message.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
pub(super) fn on_check() -> Run {
    let mut run = Run::start();
    run.runtime.record_ink(true);
    settle(&mut run);
    open_tool(
        &mut run,
        "signed message",
        faraday_kernel::Tool::CheckMessage,
    );
    run
}

/// Invariant: In Practice, Check a signed message offers Use a sample; pressed, the sample signed message comes into the Inbox and stands in Check's pick, and checked, the verdict that its signature is valid is drawn.
/// Regression: Use a sample stopped at the feature's edge (no strip took it), so Practice had no signed message to check.
/// Owner: app
#[test]
fn practices_sample_signed_message_is_checked_valid() {
    let mut run = on_check();
    let sample = check(|c| *c == CheckPress::Sample);
    assert!(run.draws_where(&sample), "Practice offers Use a sample");
    run.touch_where(&sample);
    settle(&mut run);
    let file = check(|c| matches!(c, CheckPress::File(_)));
    assert!(
        run.draws_where(&file),
        "the sample signed message stands in the pick"
    );
    run.touch_where(&file);
    settle(&mut run);
    assert!(
        valid_drawn(&run),
        "the sample's signature is checked valid: {:?}",
        texts(&run)
    );
}

/// Invariant: Where the product has a clipboard, Check a signed message draws Paste, and pressing it checks the clipboard's signed message: the verdict that its signature is valid is drawn.
/// Regression: Check had no Paste, or the clipboard's answer was dropped, so a signed message copied on the computer could not be checked.
/// Owner: app
#[test]
fn a_pasted_signed_message_is_checked() {
    let mut run = on_check();
    run.fixtures
        .clipboard(faraday_samples::SAMPLES.inputs.signed_message);
    let paste = check(|c| *c == CheckPress::Paste);
    assert!(
        run.draws_where(&paste),
        "Paste is drawn where a clipboard is"
    );
    run.touch_where(&paste);
    settle(&mut run);
    assert!(
        valid_drawn(&run),
        "the pasted signature is checked valid: {:?}",
        texts(&run)
    );
}

fn files(is: impl Fn(&faraday_files_area::FilesPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(faraday_online::Press::Device(faraday_device::Press::Files(
            faraday_files_area::Press::Files(f)
        ))) if is(f))
    }
}

/// Invariant: Check a signed message's Open Files opens the Files page, where the signed message in the Inbox has Check the signature in its menu; pressed, Check opens on it and draws the verdict that its signature is valid.
/// Regression: Open Files went nowhere past the feature, or a signed message opened from Files did not reach Check's verdict.
/// Owner: app
#[test]
fn a_signed_message_opened_from_files_reaches_the_verdict() {
    let mut run = on_check();
    run.touch_where(&check(|c| *c == CheckPress::Sample));
    settle(&mut run);
    run.touch_where(&check(|c| *c == CheckPress::Files));
    settle(&mut run);
    let page = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(run.page(), (page.scope, page.n), "Open Files opened Files");
    run.touch_where(&files(|f| {
        matches!(f, faraday_files_area::FilesPress::Menu(_))
    }));
    settle(&mut run);
    run.touch_where(&files(|f| {
        matches!(
            f,
            faraday_files_area::FilesPress::Offer(faraday_files_area::Offer::CheckMessage(_))
        )
    }));
    settle(&mut run);
    assert!(
        valid_drawn(&run),
        "the file's signature is checked valid: {:?}",
        texts(&run)
    );
}

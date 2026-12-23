//! Suggest corrections on the codex32 form in Faraday Demo, by drawn presses: what Back closes
//! where a sheet stands over a proposal.

use faraday_add_key::Press as A;
use faraday_keys_area::Press as Keys;
use faraday_port::event::{Input, Key};
use faraday_ways_in::Press as Ways;
use faraday_ways_in::correct::Press as Fix;

use super::Run;
use super::home_scan::rest;
use crate::Press;

/// BIP 93's vector 1 with box 20 mistyped.
const MISTYPED: &str = "ms10testsxxxxxxxxxxqxxxxxxxxxxxxxxx4nzvca9cmczlw";

fn keys(is: impl Fn(&Keys) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(k))) if is(k)
        )
    }
}

fn entry(is: impl Fn(&A) -> bool) -> impl Fn(&Press) -> bool {
    keys(move |k| matches!(k, Keys::AddKey(a) if is(a)))
}

/// Invariant: In Faraday Demo, with a proposal up, Back closes the sheet a Krux code read there opened and the proposal stays; Back again gives the string back as typed.
/// Regression: Back over the sheet closed the proposal under it, or Back over the proposal left the page.
/// Owner: app
#[test]
fn back_closes_a_sheet_over_a_proposal_before_the_proposal_in_the_demo() {
    let mut run = Run::start_cameras(1280, 800, 96, &["Camera"]);
    rest(&mut run);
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
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::Codex32),
        )))
    });
    rest(&mut run);
    run.touch_where(&entry(|p| *p == A::Correct(Fix::Tick)));
    rest(&mut run);
    let line = entry(|p| matches!(p, A::Ways(Ways::Field(_))));
    run.touch_where(&line);
    for c in MISTYPED.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.input(Input::Key(Key::Enter));
    rest(&mut run);
    run.touch_where(&entry(|p| *p == A::Ways(Ways::Scan)));
    rest(&mut run);
    assert!(run.fixtures.camera_running(), "the page's Scan");
    let words = [["abandon"; 11].join(" "), "about".to_owned()].join(" ");
    let code = faraday_testkit::krux_code(words.as_bytes(), "krux test", b"paper");
    let code = code.expect("it is sealed");
    run.fixtures.camera_sees_qr(&code);
    rest(&mut run);
    let asked = keys(|k| matches!(k, Keys::KruxSheet(_)));
    assert!(run.draws_where(&asked), "the code's sheet asks");
    run.input(Input::Back);
    rest(&mut run);
    assert!(!run.draws_where(&asked), "the sheet is away");
    let mistyped = entry(|p| *p == A::Correct(Fix::Mistyped));
    super::wheel_to(&mut run, &mistyped);
    assert!(run.draws_where(&mistyped), "the proposal stays");
    run.input(Input::Back);
    rest(&mut run);
    assert!(!run.draws_where(&mistyped), "Back again closes it");
    super::wheel_to(&mut run, &line);
    assert!(run.draws_where(&line), "the string is back, on the page");
}

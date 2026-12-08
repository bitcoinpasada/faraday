//! Practice's aids in Faraday Demo's host strip (`docs/DESKTOP-HOST.md` §3, `docs/MODES.md` §6),
//! driven by presses on drawn hits: a page's or a sheet's aid stands in the strip only while that
//! page or sheet is on show, a press on it does what it says, a sheet up does not shield it, and
//! where the strip is narrow it goes into More.

use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;

use super::Run;
use crate::Press;

/// A press of the device's keys area, whatever `is` says of it.
fn keys_press(is: impl Fn(&faraday_keys_area::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(k))) if is(k)
        )
    }
}

fn add_key(is: impl Fn(&faraday_add_key::Press) -> bool) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, faraday_keys_area::Press::AddKey(a) if is(a)))
}

fn codex(is: impl Fn(&faraday_codex_shares::Press) -> bool) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, faraday_keys_area::Press::CodexShares(c) if is(c)))
}

/// Add a key's Use faraday, as the strip hands it.
fn use_faraday(p: &Press) -> bool {
    add_key(|a| *a == faraday_add_key::Press::UseFaraday)(p)
}

/// Make codex32 shares' Use a sample, as the strip hands it.
fn use_a_sample(p: &Press) -> bool {
    codex(|c| *c == faraday_codex_shares::Press::Sample)(p)
}

fn more() -> Press {
    Press::App(faraday_online::Press::Strip(faraday_strip::Press::Menu(
        faraday_strip::Menu::More,
    )))
}

/// Whether any drawn control, on any layer, sends a press that `is`.
fn drawn(run: &Run, is: &dyn Fn(&Press) -> bool) -> bool {
    run.runtime.hits().iter().any(|h| is(&h.press))
}

fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// A tool of Tools' catalog opened from Home, by drawn hits.
fn open_tool(run: &mut Run, tool: faraday_kernel::Tool) {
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
            faraday_tools_area::Press::Catalog(tool),
        )))
    });
}

/// Add a key on the Electrum seed words form, which has a passphrase field.
fn on_a_passphrase(run: &mut Run) {
    open_tool(run, faraday_kernel::Tool::AddKey);
    run.touch_where(&add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::OtherForms)
        )
    }));
    run.touch_where(&add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::Form(c))
                if *c == faraday_forms::Form::Electrum.code()
        )
    }));
    settle(run);
}

/// A wide Demo on Add a key's passphrase.
fn wide_on_a_passphrase() -> Run {
    let mut run = Run::start_at(1280, 800, 96);
    settle(&mut run);
    on_a_passphrase(&mut run);
    run
}

/// Make codex32 shares opened from New key, its card of strings to enter open with a
/// character left to enter.
fn on_the_codex32_entry(run: &mut Run) {
    open_tool(run, faraday_kernel::Tool::NewKey);
    let codex32 = faraday_keygen::Start::Make(faraday_forms::Form::Codex32).index();
    run.touch_where(&keys_press(|k| {
        matches!(
            k,
            faraday_keys_area::Press::KeyGen(FlowPress::Own(faraday_keygen::Press::Start(i)))
                if *i == codex32
        )
    }));
    settle(run);
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Next));
    for c in "xyzs".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Next));
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Way(1)));
    run.touch_where(&codex(|c| *c == faraday_codex_shares::Press::Next));
    settle(run);
}

/// Invariant: In Faraday Demo a page's aid (Add a key's Use faraday) stands in the strip while its passphrase field is empty and untouched, a press on it fills the field so it goes, a press in the field hides it for the visit, and it leaves with its page by Back, Escape and a press on the navigation.
/// Regression: No page's aid reaches the strip (the frame reads a sheet's alone), or an aid stays in the strip over another page, or the chip stands over a field the person pressed in to type.
/// Owner: app
#[test]
fn a_pages_aid_stands_in_the_strip_only_while_its_page_is_on_show() {
    let mut run = wide_on_a_passphrase();
    assert!(
        drawn(&run, &use_faraday),
        "the page's aid stands in the strip"
    );
    run.touch_where(&use_faraday);
    settle(&mut run);
    assert!(!drawn(&run, &use_faraday), "Use faraday filled the field");

    let mut run = wide_on_a_passphrase();
    run.touch_where(&add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Pass(faraday_pass_field::Press::Box(
                faraday_pass_field::Which::First
            ))
        )
    }));
    assert!(
        !drawn(&run, &use_faraday),
        "a press in the field hides its aid"
    );

    for leave in [Input::Back, Input::Key(Key::Escape)] {
        let mut run = wide_on_a_passphrase();
        assert!(drawn(&run, &use_faraday));
        run.input(leave);
        settle(&mut run);
        assert!(!drawn(&run, &use_faraday), "the aid leaves with its page");
    }
    let mut run = wide_on_a_passphrase();
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Device(faraday_device::Page::WALLETS),
    )));
    settle(&mut run);
    assert!(
        !drawn(&run, &use_faraday),
        "the aid leaves with its page for another"
    );
}

/// Invariant: In Faraday Demo a sheet's aid (Make codex32 shares' Use a sample) stands in the strip while the sheet is up, takes a press over it, and the press puts BIP 93's sample in, so nothing is left to enter and the aid goes.
/// Regression: The strip under a sheet takes no press, so the aid is drawn but does nothing, or the sample asked for is never answered.
/// Owner: app
#[test]
fn a_sheets_aid_is_pressed_over_the_sheet_and_fills_it() {
    let mut run = Run::start_at(1280, 800, 96);
    settle(&mut run);
    on_the_codex32_entry(&mut run);
    assert!(
        run.on_screen_where(use_a_sample),
        "the sheet's aid takes presses over the sheet"
    );
    run.touch_where(&use_a_sample);
    settle(&mut run);
    assert!(
        !drawn(&run, &use_a_sample),
        "the sample is in: nothing is left to enter"
    );
}

/// Invariant: Where the window is narrow the strip sheds a page's aid into More; More opens over the page, and pressing the aid's row there does what the aid says and closes More.
/// Regression: A narrow strip draws the aid over its neighbours or drops it, or More's row presses nothing or leaves More open over the page.
/// Owner: app
#[test]
fn a_narrow_strip_sheds_the_aid_into_more_and_its_row_acts() {
    let mut run = Run::start_at(300, 800, 96);
    settle(&mut run);
    on_a_passphrase(&mut run);
    assert!(run.on_screen(&more()), "More stands for the aid shed");
    assert!(
        !drawn(&run, &use_faraday),
        "the aid is in More, not in the strip"
    );
    run.touch(&more());
    settle(&mut run);
    assert!(drawn(&run, &use_faraday), "More holds the aid");
    run.touch_where(&use_faraday);
    settle(&mut run);
    assert!(!drawn(&run, &use_faraday), "the row filled the field");
    assert!(
        run.on_screen_where(|p| matches!(p, Press::App(faraday_online::Press::Device(_)))),
        "More closed: the page takes presses again"
    );
}

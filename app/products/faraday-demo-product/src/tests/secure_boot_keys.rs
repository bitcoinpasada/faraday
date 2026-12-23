//! The Secure Boot keys sheet over a vault's record in Faraday Demo, whose root turns pages with the
//! online app's own code: it goes down by Escape and comes back by the record, and waits under Add
//! randomness and not under another page. Add randomness itself, which the sheet opens, offers
//! Pointer and keys here alone.

use faraday_kernel::session::OwnSource;
use faraday_port::event::{Input, Key};
use faraday_randomness::Press as R;
use faraday_secure_boot::Press as S;
use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;

use super::Run;
use super::vault_aids::on_unlock;
use crate::Press;

fn keys(p: faraday_keys_area::Press) -> Press {
    Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
        p,
    )))
}

fn sheet(p: S) -> Press {
    keys(faraday_keys_area::Press::SecureBoot(p))
}

fn own(p: R) -> Press {
    keys(faraday_keys_area::Press::Randomness(p))
}

fn contents(is: impl Fn(&Contents) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::Vaults(faraday_vaults::Press::Contents(c)) if is(c))
}

fn up(run: &Run) -> bool {
    run.on_screen(&sheet(S::Close))
}

/// Add randomness pressed on the sheet, the wheel turned over the sheet until it is drawn.
fn add_randomness(run: &mut Run) {
    let add = sheet(S::Randomness);
    for _ in 0..40 {
        if run.on_screen(&add) {
            break;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 512, y: 320 },
            dx: 0,
            dy: 40,
        });
        run.rest();
    }
    run.touch(&add);
    run.rest();
}

fn press_the_record(run: &mut Run) {
    run.touch_where(&contents(|c| matches!(c, Contents::Kind(5))));
    run.rest();
    run.touch_where(&contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
}

/// A vault of one owner's Secure Boot keys unlocked and its record pressed: the sheet is up.
fn the_sheet() -> Run {
    let mut run = Run::with_a_vault(faraday_testkit::secure_boot_vault().unwrap_or_default());
    on_unlock(&mut run);
    run.typed("test vault");
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.rest();
    press_the_record(&mut run);
    assert!(up(&run), "the sheet is up");
    run
}

/// Invariant: In Faraday Demo a vault's Secure Boot record brings the keys sheet, and Escape takes it down with the vault still shown.
/// Regression: No sheet opened from the record in the Demo, or Escape left the vault under it.
/// Owner: app
#[test]
fn the_record_brings_the_keys_sheet_and_escape_takes_it_down() {
    let mut run = the_sheet();
    let page = run.page();
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(!up(&run), "Escape takes it down");
    assert_eq!(run.page(), page, "the vault stays");
}

/// Invariant: In Faraday Demo, Add randomness opens from the sheet with the sheet off the screen, and Back there brings the sheet back over the record's page.
/// Regression: The Demo's root left the sheet drawn over Add randomness, or closed it there.
/// Owner: app
#[test]
fn the_demos_sheet_waits_under_add_randomness() {
    let mut run = the_sheet();
    let page = run.page();
    add_randomness(&mut run);
    assert!(!up(&run), "the sheet is not over Add randomness");
    assert!(run.on_screen(&own(R::Source(OwnSource::Coins))));
    run.touch(&Press::App(faraday_online::Press::Back));
    run.rest();
    assert!(up(&run), "the sheet is up again");
    assert_eq!(run.page(), page, "over the record's page");
}

/// Invariant: In Faraday Demo, another page opened from Add randomness takes the sheet down for good.
/// Regression: The sheet came up over whichever page was opened next.
/// Owner: app
#[test]
fn the_demos_sheet_does_not_follow_to_another_page() {
    let mut run = the_sheet();
    add_randomness(&mut run);
    for page in [
        faraday_online::Page::Device(faraday_device::Page::Home),
        faraday_online::Page::Vaults(faraday_kernel::vaults::Page::Vaults),
    ] {
        run.touch(&Press::App(faraday_online::Press::Open(page)));
        run.rest();
        assert!(!up(&run), "not over the page opened");
    }
}

/// Invariant: In Faraday Demo Add randomness offers Pointer and keys, and each move of the pointer over its area is counted beside the keys typed; a move beside the area counts nothing, and what was taken is added as the pointer leaves the area.
/// Regression: The page was started with nothing offered and no feature was told of the pointer's moves, so the source was offered nowhere, or would have counted keys alone.
/// Owner: app
#[test]
fn the_pointers_moves_over_the_area_are_counted_and_added() {
    let mut run = the_sheet();
    recording(&mut run);
    add_randomness(&mut run);
    run.touch(&own(R::Source(OwnSource::PointerKeys)));
    run.rest();
    let area = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.press == own(R::Area))
        .map(|h| h.rect)
        .expect("the area is drawn");
    let taken =
        |moves: &str, keys: &str| faraday_strings::fill(EN.own_pointer_keys_taken, &[moves, keys]);
    let to = |x, y| Input::Hover(Some(faraday_port::values::Point { x, y }));
    // Under the area: the pointer is over nothing that counts it.
    run.input(to(area.x + 10, area.y + area.h + 4));
    for i in 1..=3 {
        run.input(to(area.x + 10 * i, area.y + 10));
    }
    run.input(Input::Key(Key::Char('q')));
    run.rest();
    let counted = taken(
        &format!("3 {}", EN.own_pointer_moves),
        &format!("1 {}", EN.own_key),
    );
    assert!(texts(&run).contains(&counted), "{counted}: {}", texts(&run));
    let once = |n: &str| faraday_strings::fill(EN.own_added_once, &[n]);
    let four = once(&format!("4 {}", EN.own_pointer_keys));
    assert!(!texts(&run).contains(&four), "nothing is added yet");
    run.input(to(area.x + 10, area.y + area.h + 4));
    run.rest();
    assert!(texts(&run).contains(&four), "{four}: {}", texts(&run));
}

#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn recording(run: &mut Run) {
    run.runtime.record_ink(true);
}

/// Everything drawn, as one line.
fn texts(run: &Run) -> String {
    faraday_app_test::ink_texts(run.runtime.seen().ink).join(" ")
}

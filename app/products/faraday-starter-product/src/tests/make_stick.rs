//! Making a stick in the Starter, as a person does it: the Make destination, its card, a disk's
//! row, Continue to the write, the window's close and Back while it runs.

use faraday_fixture_adapters::Fixtures;
use faraday_make_stick::{Making, Press as Own};
use faraday_port::Text;
use faraday_port::event::{Key, SystemFact};
use faraday_port::system::{Bus, Disk, FoundImage, ImageFinding, Reason, Volume, WriteStage};
use faraday_present::FlowPress;
use faraday_starter::Page;
use std::path::Path;

use super::Run;
use crate::Press;

pub(super) fn outside(p: faraday_starter::Press) -> impl Fn(&Press) -> bool {
    move |q| *q == Press::Outside(p.clone())
}

fn go_on(p: &Press) -> bool {
    *p == Press::Outside(faraday_starter::Press::Make(FlowPress::continue_hit()))
}

fn flow(own: Own) -> impl Fn(&Press) -> bool {
    move |q| *q == Press::Outside(faraday_starter::Press::Make(FlowPress::Own(own.clone())))
}

fn begin(making: Making) -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Begin(making))
}

fn image() -> ImageFinding {
    ImageFinding::Found(FoundImage {
        path: Text::of("/downloads/faraday-stick.img.xz"),
        name: Text::of("faraday-stick.img.xz"),
        xz_sha256: Text::of("aa"),
        img_sha256: Text::of("bb"),
        inner_size: 39_936,
        build_id: Text::of("0.2.0+4d0680b1a2b3"),
        board: Text::of(""),
        panel: Text::of(""),
        starts: Vec::new(),
        boot_sha256: None,
    })
}

fn disk(id: &str) -> Disk {
    Disk {
        id: Text::of(id),
        device: Text::fill("fixture-disk-{}", &[id]),
        vendor: Text::of("Fixture"),
        model: Text::of("Stick"),
        serial: Text::of("1"),
        size: 32_000_000_000,
        bus: Bus::Usb,
        fixed: false,
        volumes: vec![Volume {
            label: None,
            files: true,
            fs: Text::of("vfat"),
            encrypted: false,
        }],
        in_use: None,
        faraday: None,
    }
}

/// The Starter with the image found and one stick attached, a write held until the test ends it.
pub(super) fn start() -> Run {
    let mut fixtures = Fixtures::starter(Path::new(""));
    fixtures.images_found(vec![image()]);
    fixtures.write_held();
    let mut run = Run::start_with(fixtures);
    run.tell(SystemFact::Disks(vec![disk("usb-1")]));
    run
}

/// Through the rail's Make, its stick card and the disk's row to What to write?.
pub(super) fn to_what(run: &mut Run) {
    run.touch_where(outside(faraday_starter::Press::Open(Page::MakeCards)));
    run.touch_where(begin(Making::Stick));
    run.touch_where(flow(Own::Disk(Text::of("usb-1"))));
}

/// Through Continue twice: What to write?, then Confirm's Write.
fn to_writing(run: &mut Run) {
    to_what(run);
    run.touch_where(go_on);
    run.touch_where(go_on);
}

/// Invariant: The rail's Make shows a card for the stick and one for the Pi card; the stick card begins the flow, a disk's row chooses the stick and Continue goes through What to write? and Confirm to the write, which the operating system is asked for once.
/// Regression: Home's Make a stick and the rail's Make opened nothing, so no stick could be made from the Starter.
/// Owner: app
#[test]
fn the_make_card_walks_to_the_write() {
    let mut run = start();
    run.touch_where(outside(faraday_starter::Press::Open(Page::MakeCards)));
    assert!(run.on_screen_where(begin(Making::Stick)));
    assert!(run.on_screen_where(begin(Making::PiCard)));
    run.touch_where(begin(Making::Stick));
    assert!(run.on_screen_where(flow(Own::Disk(Text::of("usb-1")))));
    assert!(!run.on_screen_where(go_on));
    run.touch_where(flow(Own::Disk(Text::of("usb-1"))));
    assert!(run.on_screen_where(go_on));
    run.touch_where(go_on);
    assert!(!run.fixtures.write_asked());
    run.touch_where(go_on);
    assert!(run.fixtures.write_asked());
    // The write runs: nothing to continue to, and Back is refused.
    assert!(!run.on_screen_where(go_on));
}

/// Invariant: Enter does what Continue does on What to write?, and the Back key goes a step back through the flow, leaving it at its first step for the page it was begun from.
/// Regression: Back from What to write? left the whole flow for the page behind, losing the chosen disk, as the bar's arrow does.
/// Owner: app
#[test]
fn back_goes_a_step_back_and_leaves_at_the_first_step() {
    let mut run = start();
    to_what(&mut run);
    run.key(Key::Escape);
    assert!(run.on_screen_where(flow(Own::Disk(Text::of("usb-1")))));
    assert!(!run.on_screen_where(begin(Making::Stick)));
    run.key(Key::Escape);
    assert!(run.on_screen_where(begin(Making::Stick)));
}

/// Invariant: A write under way is not ended by the window's close or by Back: the close waits and the Starter ends when the write does, done or failed; Back leaves the Writing step where it is.
/// Regression: The window's close ended the Starter in the middle of a write, or Back left the Writing page, so the person could not see how it ended. (main e48785ec0)
/// Owner: app
#[test]
fn the_close_and_back_wait_for_a_write_under_way() {
    let mut run = start();
    to_writing(&mut run);
    run.fixtures.write_progress(WriteStage::Writing, 5, 10);
    run.settle();
    run.key(Key::Escape);
    assert!(!run.on_screen_where(begin(Making::Stick)));
    run.close();
    assert!(!run.fixtures.ended());
    run.fixtures.write_ends(Err(Reason::NotCarried));
    run.settle();
    assert!(run.fixtures.ended());
}

/// Invariant: A write that fails shows Try again, and Try again returns to the disks with none chosen.
/// Regression: A failed write left the person on the Writing page with nothing to press.
/// Owner: app
#[test]
fn a_failed_write_offers_try_again_and_the_disks() {
    let mut run = start();
    to_writing(&mut run);
    run.fixtures.write_ends(Err(Reason::NotCarried));
    run.settle();
    assert!(run.on_screen_where(flow(Own::TryAgain)));
    run.touch_where(flow(Own::TryAgain));
    assert!(run.on_screen_where(flow(Own::Disk(Text::of("usb-1")))));
}

/// Invariant: Home's card, whose button is Make a Faraday stick while no stick is attached, begins the flow at its disks.
/// Regression: Home's Make a Faraday stick row opened nothing.
/// Owner: app
#[test]
fn homes_make_a_stick_opens_the_flow() {
    let mut run = start();
    run.touch_where(outside(faraday_starter::Press::Home(
        faraday_starter_home::Press::Card,
    )));
    assert!(run.on_screen_where(flow(Own::Disk(Text::of("usb-1")))));
}

/// Invariant: The mouse's forward button opens again the step Back left in the make flow, with the chosen disk kept; Back from Confirm is not undone by it, as a confirmation is made afresh.
/// Regression: Forward moved only the page history, so the step Back left stayed unopened; and Forward reopened Confirm as if still confirmed. (main ce10d1c41)
/// Owner: app
#[test]
fn forward_opens_the_step_back_left_but_not_confirm() {
    let mut run = start();
    to_what(&mut run);
    // Back from What to write? to the disks, then Forward to What to write? again.
    run.key(Key::Escape);
    assert!(!run.on_screen_where(go_on));
    run.forward();
    assert!(run.on_screen_where(go_on));
    assert!(!run.on_screen_where(flow(Own::Disk(Text::of("usb-1")))));
    // Continue to Confirm, then Back: Forward does not open Confirm again.
    run.touch_where(go_on);
    run.key(Key::Escape);
    run.forward();
    assert!(!run.fixtures.write_asked());
    run.touch_where(go_on);
    assert!(!run.fixtures.write_asked());
}

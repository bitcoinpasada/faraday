//! The guides the Starter opens from its links: each link on Home, on the Start page and on the
//! Restart sheet reads its own guide on the reading sheet over the page, and the Guide
//! destination lists the guides to starting a computer from the stick, this computer's first.

use faraday_port::Text;
use faraday_port::event::{Key, SystemFact};
use faraday_port::system::{Bus, Camera, Computer, Concern, ConcernKind, Disk, FaradayStick, Os};
use faraday_starter::Page;

use super::Run;
use crate::Press;

fn outside(p: faraday_starter::Press) -> impl Fn(&Press) -> bool {
    move |q| *q == Press::Outside(p.clone())
}

fn home(p: faraday_starter_home::Press) -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Home(p))
}

fn start(p: faraday_starter_start::Press) -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Start(p))
}

/// The Guide destination's row, or the sheet's Done.
fn guide(p: faraday_starter_guide::Press) -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Guide(p))
}

fn read(id: &str) -> impl Fn(&Press) -> bool {
    guide(faraday_starter_guide::Press::Read(Text::of(id)))
}

fn done() -> impl Fn(&Press) -> bool {
    guide(faraday_starter_guide::Press::Close)
}

/// The title of the start guide `id`, as its page says it.
fn title(id: &str) -> &'static str {
    faraday_guide::start::page(id).map_or("", |p| p.title)
}

/// The first heading under the title of the guide `id`, which only its own sheet draws.
fn heading(id: &str) -> &'static str {
    match faraday_guide::start::page(id) {
        Some(page) => page.sections.first().map_or("", |s| s.heading),
        None => faraday_guide::guide_page(id)
            .and_then(|page| page.sections.get(1))
            .map_or("", |s| s.heading.as_str()),
    }
}

/// Whether the reading sheet is up and reads the guide `id`: Done is drawn, and so is the guide's
/// own first heading.
fn reads(run: &mut Run, id: &str) -> bool {
    run.on_screen_where(done()) && says(run, heading(id))
}

/// Whether the screen draws a line of text that is `text`.
pub(super) fn says(run: &mut Run, text: &str) -> bool {
    run.settle();
    faraday_app_test::ink_texts(run.runtime.seen().ink)
        .iter()
        .any(|t| t == text)
}

/// A run that keeps the text the page draws, as these tests read it.
#[expect(
    clippy::disallowed_methods,
    reason = "the tests read the text the page drew"
)]
fn started() -> Run {
    // Tall, so every row of the Guide destination is on the screen.
    let mut run = Run::start_at(1280, 2400, 160);
    run.runtime.record_ink(true);
    run
}

fn computer(os: Os, maker: &str) -> Computer {
    Computer {
        os,
        maker: Text::of(maker),
        model: Text::of("Model"),
        family: Text::of("Family"),
        uefi: true,
        arm: false,
        secure_boot: Some(false),
        tpm_unlock: false,
        camera: Camera::Usable,
    }
}

fn stick() -> Disk {
    Disk {
        id: Text::of("usb-1"),
        device: Text::of("/dev/sdz"),
        vendor: Text::of("Maker"),
        model: Text::of("Stick"),
        serial: Text::of("1"),
        size: 8_000_000_000,
        bus: Bus::Usb,
        fixed: false,
        volumes: Vec::new(),
        in_use: None,
        faraday: Some(FaradayStick {
            release: None,
            read: true,
            boot_sha256: None,
        }),
    }
}

/// Invariant: The link on Home's card to the guide of screens and devices that can record reads that guide on a sheet over Home, whose Done and whose Escape leave Home as it was.
/// Regression: Every guide link opened the Guide destination's list, because the start guides were not carried and a link led to no page.
/// Owner: app
#[test]
fn home_links_to_the_guide_of_screens_that_can_record() {
    let mut run = started();
    run.tell(SystemFact::Computer(computer(Os::Linux, "Maker")));
    run.tell(SystemFact::Concerns(vec![Concern {
        kind: ConcernKind::Tv,
        name: Text::of("Living room TV"),
        id: Text::of("tv-1"),
    }]));
    let link = home(faraday_starter_home::Press::Guide(Text::of(
        "screens-that-record",
    )));
    assert!(!run.on_screen_where(done()));
    run.touch_where(&link);
    assert!(reads(&mut run, "screens-that-record"));
    run.touch_where(done());
    assert!(!run.on_screen_where(done()));
    assert!(run.on_screen_where(&link));
    run.touch_where(&link);
    run.key(Key::Escape);
    assert!(!run.on_screen_where(done()));
    assert!(run.on_screen_where(&link));
}

/// Invariant: Each guide link on the Start page reads its own guide, and this computer's link is titled as its maker's page.
/// Regression: The Start page's links to the Secure Boot guide and to this computer's guide opened no page, and the computer's link was titled with the general Windows or Linux words.
/// Owner: app
#[test]
fn the_start_page_links_to_its_guides_and_this_computers_is_its_makers() {
    let mut run = started();
    run.tell(SystemFact::Computer(computer(Os::Windows, "Dell Inc.")));
    run.touch_where(home(faraday_starter_home::Press::Item(
        faraday_starter_home::Item::Start,
    )));
    assert!(says(&mut run, title("maker-dell")));
    for id in ["secure-boot-bitlocker", "maker-dell"] {
        run.touch_where(start(faraday_starter_start::Press::Guide(Text::of(id))));
        assert!(reads(&mut run, id), "{id}");
        run.touch_where(done());
        assert!(run.on_screen_where(start(faraday_starter_start::Press::Print)));
    }
}

/// Invariant: The Restart sheet's link to the boot entry's guide reads that guide over the sheet, and Done returns to the Restart sheet with its Restart still offered.
/// Regression: The link on the Restart sheet led to no guide, or closed the sheet under it.
/// Owner: app
#[test]
fn the_restart_sheets_link_reads_its_guide_over_the_sheet() {
    let mut run = started();
    run.tell(SystemFact::Computer(computer(Os::Linux, "Maker")));
    run.tell(SystemFact::Disks(vec![stick()]));
    run.touch_where(home(faraday_starter_home::Press::Card));
    let restart = start(faraday_starter_start::Press::RestartNow);
    assert!(run.on_screen_where(&restart));
    run.touch_where(start(faraday_starter_start::Press::Guide(Text::of(
        "boot-entry",
    ))));
    assert!(reads(&mut run, "boot-entry"));
    run.touch_where(done());
    assert!(!run.on_screen_where(done()));
    assert!(run.on_screen_where(&restart));
}

/// Invariant: The Guide destination lists every guide to starting a computer from the stick, this computer's maker page among them, and each row reads its own guide; a row of the Starter's own pages reads that page.
/// Regression: The Guide destination listed only the Starter's own pages, so no start guide could be read from it.
/// Owner: app
#[test]
fn the_guide_destination_lists_the_start_guides_and_each_reads() {
    let mut run = started();
    run.tell(SystemFact::Computer(computer(Os::Windows, "Dell Inc.")));
    run.touch_where(outside(faraday_starter::Press::Open(Page::Guide)));
    for id in faraday_guide::start::BOOT.into_iter().chain(["maker-dell"]) {
        assert!(run.on_screen_where(read(id)), "{id}");
    }
    for id in ["not-starting", "maker-dell", "starter-home"] {
        run.touch_where(read(id));
        assert!(reads(&mut run, id), "{id}");
        run.touch_where(done());
    }
}

/// Invariant: The Guide destination's Cryptography row reads the blocks of the Starter's computing actions on a sheet over the page, and its Close leaves the page as it was.
/// Regression: The Guide destination had no Cryptography row, so no How block of the Starter could be read.
/// Owner: app
#[test]
fn the_cryptography_row_reads_the_blocks_of_the_starters_actions() {
    let mut run = started();
    run.touch_where(outside(faraday_starter::Press::Open(Page::Guide)));
    let how = read(faraday_starter_guide::HOW_ID);
    assert!(!run.on_screen_where(done()));
    run.touch_where(&how);
    assert!(run.on_screen_where(done()));
    let first = faraday_guide::how::block("starter-write");
    assert!(says(&mut run, faraday_strings::EN.starter_how_title));
    assert!(says(&mut run, first.map_or("", |b| b.name)));
    run.touch_where(done());
    assert!(!run.on_screen_where(done()));
    assert!(run.on_screen_where(&how));
}

/// Whether a control sends the Guide icon's press, whichever section it names.
fn any_help(p: &Press) -> bool {
    matches!(p, Press::Outside(faraday_starter::Press::Help(_)))
}

fn help(key: &str) -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Help(Text::of(key)))
}

/// Invariant: The Start page and each step of Make a stick carry the Guide icon on the top app bar, which reads the guide at that page's section; Home and the Guide destination carry none.
/// Regression: The Starter's pages had no Guide icon, so the guide of a step could be read only by finding its row in the Guide destination.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test reads the text the page drew"
)]
fn the_guide_icon_reads_the_guide_at_the_step_the_page_is_at() {
    let mut run = super::make_stick::start();
    run.runtime.record_ink(true);
    run.touch_where(outside(faraday_starter::Press::Open(Page::Guide)));
    assert!(!run.on_screen_where(any_help));
    // Make's first step, the disk, and the one after it.
    super::make_stick::to_what(&mut run);
    run.touch_where(help("starter-stick.mode"));
    assert!(reads(&mut run, "starter-stick"));
    run.touch_where(done());
    assert!(run.on_screen_where(help("starter-stick.mode")));
    // The Start page.
    run.touch_where(outside(faraday_starter::Press::Open(Page::Home)));
    assert!(!run.on_screen_where(any_help));
    run.tell(SystemFact::Computer(computer(Os::Windows, "Dell Inc.")));
    run.touch_where(home(faraday_starter_home::Press::Item(
        faraday_starter_home::Item::Start,
    )));
    run.touch_where(help("starter-start.steps"));
    assert!(reads(&mut run, "starter-start"));
    run.key(Key::Escape);
    assert!(!run.on_screen_where(done()));
}

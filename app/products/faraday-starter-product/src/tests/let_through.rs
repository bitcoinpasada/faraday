//! The Let through sheet and the Restart sheet's BitLocker hold: Continue anyway on a TV or a
//! KVM switch asks once, naming the item, and the restart waits for a hold where Windows may ask
//! for the recovery key.

use faraday_port::Text;
use faraday_port::event::{Key, SystemFact};
use faraday_port::system::{Bus, Camera, Computer, Concern, ConcernKind, Disk, FaradayStick, Os};

use super::Run;
use crate::Press;

pub(super) fn home(p: faraday_starter_home::Press) -> impl Fn(&Press) -> bool {
    move |q| *q == Press::Outside(faraday_starter::Press::Home(p.clone()))
}

pub(super) fn start(p: faraday_starter_start::Press) -> impl Fn(&Press) -> bool {
    move |q| *q == Press::Outside(faraday_starter::Press::Start(p.clone()))
}

fn computer(os: Os) -> Computer {
    Computer {
        os,
        maker: Text::of("Maker"),
        model: Text::of("Model"),
        family: Text::of("Family"),
        uefi: true,
        arm: false,
        secure_boot: Some(false),
        tpm_unlock: false,
        camera: Camera::Usable,
    }
}

/// A computer of `os` that starts by UEFI with Secure Boot off and a Faraday stick attached.
pub(super) fn ready_to_restart(run: &mut Run, os: Os) {
    run.tell(SystemFact::Computer(computer(os)));
    run.tell(SystemFact::Disks(vec![Disk {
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
    }]));
}

fn tv() -> Concern {
    Concern {
        kind: ConcernKind::Tv,
        name: Text::of("Living room TV"),
        id: Text::of("tv-1"),
    }
}

fn continue_anyway() -> impl Fn(&Press) -> bool {
    home(faraday_starter_home::Press::ContinueAnyway(Text::of(
        "tv-1",
    )))
}

/// Invariant: A TV attached holds the card's restart and its line offers Continue anyway; Continue anyway asks once on a sheet whose Cancel and whose Escape leave the TV holding, and whose hold lets it through until the app is closed, so the card then restarts; a tap on the hold does not let it through.
/// Regression: Continue anyway on the card let every hold through at once, or was not offered on Home at all, so a TV could not be let through there and the sheet never asked.
/// Owner: app
#[test]
fn continue_anyway_on_a_tv_asks_once_and_lets_it_through_by_a_hold() {
    let mut run = Run::start();
    ready_to_restart(&mut run, Os::Linux);
    run.tell(SystemFact::Concerns(vec![tv()]));
    assert!(run.on_screen_where(continue_anyway()));
    run.touch_where(continue_anyway());
    assert!(run.on_screen_where(start(faraday_starter_start::Press::LetThrough)));
    run.touch_where(start(faraday_starter_start::Press::CancelLetThrough));
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::LetThrough)));
    assert!(run.on_screen_where(continue_anyway()));
    run.touch_where(continue_anyway());
    run.key(Key::Escape);
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::LetThrough)));
    assert!(run.on_screen_where(continue_anyway()));
    run.touch_where(continue_anyway());
    // A tap is not a hold.
    run.touch_where(start(faraday_starter_start::Press::LetThrough));
    assert!(run.on_screen_where(start(faraday_starter_start::Press::LetThrough)));
    run.hold_where(start(faraday_starter_start::Press::LetThrough));
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::LetThrough)));
    assert!(!run.on_screen_where(continue_anyway()));
    // Nothing holds the card's restart now: it asks on its sheet.
    run.touch_where(home(faraday_starter_home::Press::Card));
    assert!(run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
}

/// Invariant: A virtual machine is never offered Continue anyway, and the Let through sheet goes when its item is pulled out.
/// Regression: The sheet stayed over a TV that was already unplugged, or a virtual machine could be asked about.
/// Owner: app
#[test]
fn a_virtual_machine_is_never_let_through_and_a_pulled_tv_takes_its_sheet_away() {
    let mut run = Run::start();
    ready_to_restart(&mut run, Os::Linux);
    run.tell(SystemFact::Concerns(vec![Concern {
        kind: ConcernKind::VirtualMachine,
        name: Text::of("VM"),
        id: Text::of("vm-1"),
    }]));
    assert!(!run.on_screen_where(|p| matches!(
        p,
        Press::Outside(faraday_starter::Press::Home(
            faraday_starter_home::Press::ContinueAnyway(_)
        ))
    )));
    run.tell(SystemFact::Concerns(vec![tv()]));
    run.touch_where(continue_anyway());
    assert!(run.on_screen_where(start(faraday_starter_start::Press::LetThrough)));
    run.tell(SystemFact::Concerns(Vec::new()));
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::LetThrough)));
}

/// Invariant: On Windows with BitLocker not read or on, the Restart sheet has no Restart button but a hold: a tap leaves the sheet up, the hold restarts; on Linux the Restart button restarts at once; and a TV attached while the sheet is up takes the sheet away.
/// Regression: The restart on a BitLocker computer was one tap, so Windows could ask for the recovery key at the next start with the person unwarned (main 343a31117)
/// Owner: app
#[test]
fn the_restart_on_a_bitlocker_computer_takes_a_hold() {
    let mut run = Run::start();
    ready_to_restart(&mut run, Os::Windows);
    run.touch_where(home(faraday_starter_home::Press::Card));
    let now = start(faraday_starter_start::Press::RestartNow);
    assert!(run.on_screen_where(&now));
    run.touch_where(&now);
    assert!(run.on_screen_where(&now));
    run.hold_where(&now);
    assert!(!run.on_screen_where(&now));
}

/// Invariant: A TV attached while the Restart sheet is up takes the sheet away, so the restart waits again.
/// Regression: The sheet stayed over a restart that something now held (main's facts-changed rule).
/// Owner: app
#[test]
fn a_tv_attached_over_the_restart_sheet_takes_it_away() {
    let mut run = Run::start();
    ready_to_restart(&mut run, Os::Linux);
    run.touch_where(home(faraday_starter_home::Press::Card));
    assert!(run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
    run.tell(SystemFact::Concerns(vec![tv()]));
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
}

pub(super) fn open_start(run: &mut Run) {
    run.touch_where(home(faraday_starter_home::Press::Item(
        faraday_starter_home::Item::Start,
    )));
}

/// Invariant: The Start page prints the sheet to take to the computer, and the page's first step opens the Restart sheet, whose Cancel leaves the page as it was.
/// Regression: The Start page had one Restart button and nothing to write down or print.
/// Owner: app
#[test]
fn the_start_page_prints_its_notes_and_its_first_step_asks_on_the_sheet() {
    let mut run = Run::start();
    ready_to_restart(&mut run, Os::Linux);
    open_start(&mut run);
    assert!(run.on_screen_where(start(faraday_starter_start::Press::Print)));
    assert!(run.fixtures.printed().is_empty());
    run.touch_where(start(faraday_starter_start::Press::Print));
    let printed = run.fixtures.printed();
    assert_eq!(printed.len(), 1);
    assert!(!printed[0].1, "the notes hold no secret");
    run.touch_where(start(faraday_starter_start::Press::RestartFirmware));
    assert!(run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
    run.touch_where(start(faraday_starter_start::Press::CancelRestart));
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
    assert!(run.on_screen_where(start(faraday_starter_start::Press::Print)));
}

/// Invariant: The Start page's step to choose a device asks on the Restart sheet, and a TV attached holds the page's restarts and offers its Continue anyway there too.
/// Regression: A TV attached held the page's Restart with no way to let it through from the page.
/// Owner: app
#[test]
fn the_start_page_lets_a_tv_through_on_its_own_sheet() {
    let mut run = Run::start();
    ready_to_restart(&mut run, Os::Linux);
    run.tell(SystemFact::Concerns(vec![tv()]));
    open_start(&mut run);
    let ask = start(faraday_starter_start::Press::LetThroughAsk(Text::of(
        "tv-1",
    )));
    assert!(run.on_screen_where(&ask));
    run.touch_where(start(faraday_starter_start::Press::RestartFirmware));
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
    run.touch_where(&ask);
    run.hold_where(start(faraday_starter_start::Press::LetThrough));
    assert!(!run.on_screen_where(&ask));
    run.touch_where(start(faraday_starter_start::Press::RestartFirmware));
    assert!(run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
}

/// Invariant: Another encryption product's rescue disk or password is confirmed once, on Home or on the Start page, and neither asks again.
/// Regression: The Start page had no confirmation, so Home's and the page's could disagree.
/// Owner: app
#[test]
fn the_rescue_confirmation_on_home_and_on_the_start_page_is_one_answer() {
    let mut run = Run::start();
    ready_to_restart(&mut run, Os::Linux);
    run.tell(SystemFact::OtherEncryption(Some(Text::of("VeraCrypt"))));
    open_start(&mut run);
    let rescue = start(faraday_starter_start::Press::Rescue);
    assert!(run.on_screen_where(&rescue));
    run.touch_where(&rescue);
    assert!(!run.on_screen_where(&rescue));
    // Back on Home, the card restarts: it does not ask for the confirmation again.
    run.key(Key::Escape);
    run.touch_where(home(faraday_starter_home::Press::Card));
    assert!(run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
}

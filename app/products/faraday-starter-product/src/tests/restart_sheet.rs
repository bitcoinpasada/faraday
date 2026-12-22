//! The Restart sheet over Home: the card's restart asks once, on the frame's sheet.

use faraday_port::Text;
use faraday_port::event::{Key, SystemFact};
use faraday_port::system::{Bus, Camera, Computer, Disk, FaradayStick, Os};

use super::Run;
use crate::Press;

fn home(p: faraday_starter_home::Press) -> impl Fn(&Press) -> bool {
    move |q| *q == Press::Outside(faraday_starter::Press::Home(p.clone()))
}

fn start(p: faraday_starter_start::Press) -> impl Fn(&Press) -> bool {
    move |q| *q == Press::Outside(faraday_starter::Press::Start(p.clone()))
}

/// A Linux computer that starts by UEFI with Secure Boot off, a Faraday stick attached: the card's
/// button is Restart from the stick.
fn ready_to_restart(run: &mut Run) {
    run.tell(SystemFact::Computer(Computer {
        os: Os::Linux,
        maker: Text::of("Maker"),
        model: Text::of("Model"),
        family: Text::of("Family"),
        uefi: true,
        arm: false,
        secure_boot: Some(false),
        tpm_unlock: false,
        camera: Camera::Usable,
    }));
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

/// Invariant: The card's restart asks once on a sheet, whose Cancel and whose Back key put it away without restarting, and whose Restart asks the computer and puts the sheet away; where the stick's restart does not happen the card offers its sheet again.
/// Regression: Home's restart opens the Start page, which restarts from the stick at once, so there is no sheet to cancel and the firmware's restart is never asked.
/// Owner: app
#[test]
fn the_cards_restart_asks_once_on_a_sheet() {
    let mut run = Run::start();
    ready_to_restart(&mut run);
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
    run.touch_where(home(faraday_starter_home::Press::Card));
    assert!(run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
    run.touch_where(start(faraday_starter_start::Press::CancelRestart));
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
    assert!(run.on_screen_where(home(faraday_starter_home::Press::Card)));
    run.touch_where(home(faraday_starter_home::Press::Card));
    run.key(Key::Escape);
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
    assert!(
        run.restarts.is_empty(),
        "nothing restarts on Cancel or Back"
    );
    // Restart now asks; the fixture's computer does not restart, so the sheet is gone and the
    // card can be pressed again.
    run.touch_where(home(faraday_starter_home::Press::Card));
    run.touch_where(start(faraday_starter_start::Press::RestartNow));
    assert_eq!(run.restarts, ["stick"]);
    assert!(!run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
    run.touch_where(home(faraday_starter_home::Press::Card));
    assert!(run.on_screen_where(start(faraday_starter_start::Press::RestartNow)));
}

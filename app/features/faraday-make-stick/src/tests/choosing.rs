//! Which disks Make a stick lists, which it refuses, and that none is chosen for the person.

use faraday_kernel::{Onward, StepFlow};
use faraday_port::Text;
use faraday_port::system::{Bus, Disk, InUse};

use super::{GB, fixture, fixture_named, flow, press, usb, with_cx};
use crate::pick::{self, Making, Refused};
use crate::{Own, Press, Refusal, Step};

/// The ids of the disks listed, in the order shown.
fn listed(disks: &[Disk], making: Making) -> Vec<&str> {
    pick::offered(disks, making)
        .into_iter()
        .map(|(d, _)| d.id.as_str())
        .collect()
}

/// Invariant: Make a stick lists USB disks alone and Make a Pi card adds the computer's SD card reader; a disk on any other bus (the computer's own) is never listed, and a press naming it chooses nothing.
/// Regression: The computer's internal disk, or its SD card reader for a stick, is offered as a place to write Faraday.
/// Owner: app
#[test]
fn only_usb_disks_are_listed_and_the_sd_reader_only_for_a_pi_card() {
    let reader = Disk {
        bus: Bus::SdReader,
        ..usb("reader", 16 * GB)
    };
    let internal = Disk {
        bus: Bus::Other,
        fixed: true,
        ..usb("internal", 512 * GB)
    };
    let disks = vec![usb("stick", 32 * GB), reader, internal];
    assert_eq!(listed(&disks, Making::Stick), ["stick"]);
    assert_eq!(listed(&disks, Making::PiCard), ["reader", "stick"]);
    with_cx(|cx| {
        let mut f = flow(
            Making::Stick,
            disks.clone(),
            vec![fixture(super::BUILD)],
            cx,
        );
        for id in ["internal", "reader"] {
            let own = Own::Press(Press::Disk(Text::of(id)));
            assert_eq!(
                f.refuses(&own, &cx.view),
                Some(Refusal::NoDisk(Making::Stick))
            );
            press(&mut f, Press::Disk(Text::of(id)), cx);
            assert!(f.disk.is_none(), "{id} was chosen");
            assert_eq!(f.at, Step::Disk);
        }
        let mut card = flow(
            Making::PiCard,
            disks,
            vec![fixture_named("faraday-pi-fixture.img.xz", super::BUILD)],
            cx,
        );
        press(&mut card, Press::Disk(Text::of("internal")), cx);
        assert!(card.disk.is_none());
        press(&mut card, Press::Disk(Text::of("reader")), cx);
        assert_eq!(card.chosen_disk().map(|d| d.id.as_str()), Some("reader"));
    });
}

/// Invariant: A listed disk that is mounted outside the desktop's removable-disk places, used as swap, held by another device, holding the running system, not checked, or smaller than the image is shown with why and cannot be chosen; a stick mounted where the desktop mounts removable disks can.
/// Regression: A disk the computer is using, or one too small for the image, is chosen and the write fails halfway or erases what the computer runs on. (main 983987833)
/// Owner: app
#[test]
fn a_disk_in_use_or_too_small_is_shown_but_never_chosen() {
    let using = |id: &str, how: InUse| Disk {
        in_use: Some(how),
        ..usb(id, 32 * GB)
    };
    let disks = vec![
        using("mounted", InUse::Mounted(Text::of("/srv/data"))),
        using("swap", InUse::Swap),
        using("held", InUse::Held),
        using("system", InUse::System),
        using("unchecked", InUse::Unchecked),
        usb("small", 100_000_000),
        using(
            "desktop",
            InUse::Mounted(Text::of("/run/media/fixture/STICK")),
        ),
    ];
    let offered = pick::offered(&disks, Making::Stick);
    assert_eq!(offered.len(), disks.len(), "every listed disk is shown");
    with_cx(|cx| {
        let mut f = flow(
            Making::Stick,
            disks.clone(),
            vec![fixture(super::BUILD)],
            cx,
        );
        for (id, why) in [
            ("mounted", Refused::Mounted(Text::of("/srv/data"))),
            ("swap", Refused::Swap),
            ("held", Refused::Held),
            ("system", Refused::System),
            ("unchecked", Refused::Unchecked),
            ("small", Refused::TooSmall(Making::Stick.least())),
        ] {
            let own = Own::Press(Press::Disk(Text::of(id)));
            assert_eq!(f.refuses(&own, &cx.view), Some(Refusal::Disk(why)), "{id}");
            press(&mut f, Press::Disk(Text::of(id)), cx);
            assert!(f.disk.is_none(), "{id} was chosen");
        }
        press(&mut f, Press::Disk(Text::of("desktop")), cx);
        assert_eq!(f.chosen_disk().map(|d| d.id.as_str()), Some("desktop"));
        assert_eq!(f.at, Step::What);
    });
}

/// Invariant: With one suitable stick attached and the image found, Make a stick still opens with no disk chosen and no Continue; only a press on a disk's row chooses it, and no write order can be made before that.
/// Regression: The only stick attached is chosen for the person, so one press of Continue writes over a disk they never picked.
/// Owner: app
#[test]
fn no_disk_is_chosen_for_the_person() {
    with_cx(|cx| {
        let mut f = flow(
            Making::Stick,
            vec![usb("stick", 32 * GB)],
            vec![fixture(super::BUILD)],
            cx,
        );
        assert!(f.disk.is_none());
        assert_eq!(f.at, Step::Disk);
        assert!(matches!(f.onward(&cx.view), Onward::Hidden));
        assert!(matches!(f.forward(cx), Err(Refusal::NoDisk(Making::Stick))));
        assert_eq!(f.order(), Err(Refusal::NotConfirmed(Making::Stick)));
        press(&mut f, Press::Disk(Text::of("stick")), cx);
        assert_eq!(f.chosen_disk().map(|d| d.id.as_str()), Some("stick"));
    });
}

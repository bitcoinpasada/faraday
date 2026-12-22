//! What Confirm draws: the Name there alone, and the Write a hold where it erases more than a
//! new stick's contents.

use faraday_app_test::{TestView, with_show};
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_port::system::{Disk, Volume};
use faraday_present::ShowFlow;

use super::{BUILD, GB, faraday_stick, fixture, flow, press, usb, with_cx};
use crate::pick::Making;
use crate::{MakeStick, Press, Step, Write};

/// Whether the card the flow draws now holds a text field.
fn draws_a_field(f: &MakeStick) -> bool {
    TestView::device().showing(|v, s| {
        ShowFlow::card(f, v, s)
            .0
            .iter()
            .any(|b| matches!(b, Block::Field(_)))
    })
}

/// Invariant: The Name field is drawn on Confirm for a new stick, and neither on What to write? nor for keep data.
/// Regression: The Name sits on What to write? as on main, before the person has seen what will be erased, or keep data offers a Name it never writes.
/// Owner: app
#[test]
fn the_name_is_drawn_on_confirm_for_a_new_stick_only() {
    with_cx(|cx| {
        let older = "6.6.84-faraday-0.1.0+ef24784b48d8";
        let mut f = flow(
            Making::Stick,
            vec![usb("stick", 32 * GB), faraday_stick("old", older)],
            vec![fixture(BUILD)],
            cx,
        );
        press(&mut f, Press::Disk(Text::of("stick")), cx);
        assert_eq!(f.at, Step::What);
        assert!(!draws_a_field(&f));
        assert!(faraday_kernel::StepFlow::forward(&mut f, cx).is_ok());
        assert!(draws_a_field(&f));
        press(&mut f, Press::ChooseAgain, cx);
        press(&mut f, Press::Disk(Text::of("old")), cx);
        assert_eq!(f.write, Write::Keep);
        assert!(faraday_kernel::StepFlow::forward(&mut f, cx).is_ok());
        assert!(!draws_a_field(&f));
    });
}

/// Invariant: Confirm's Write is a hold where it erases a Faraday stick's data partition, writes over a disk that looks unlike a stick (fixed, over 128 GB, or holding an encrypted volume or a file system a stick does not use, the hold then naming its size), or puts an older release over a newer one; a new stick's plain write is a press.
/// Regression: One tap erases a stick's data partition or a disk that is likely not a stick, or the older-release write goes through without the hold that marks it. (main eca68fbed)
/// Owner: app
#[test]
fn confirm_holds_the_write_that_erases_data_or_an_unlike_disk() {
    let newer = "6.6.84-faraday-0.9.0+ef24784b48d8";
    let fixed = Disk {
        fixed: true,
        ..usb("fixed", 32 * GB)
    };
    let large = usb("large", 256 * GB);
    let foreign = Disk {
        volumes: vec![Volume {
            label: None,
            files: true,
            fs: Text::of("ext4"),
            encrypted: false,
        }],
        ..usb("foreign", 32 * GB)
    };
    let locked = Disk {
        volumes: vec![Volume {
            label: None,
            files: false,
            fs: Text::of(""),
            encrypted: true,
        }],
        ..usb("locked", 32 * GB)
    };
    let disks = vec![
        usb("stick", 32 * GB),
        locked,
        faraday_stick("faraday", newer),
        fixed,
        large,
        foreign,
    ];
    with_cx(|cx| {
        let confirm = |id: &str, write: Write| {
            let mut f = flow(Making::Stick, disks.clone(), vec![fixture(BUILD)], cx);
            press(&mut f, Press::Disk(Text::of(id)), cx);
            press(&mut f, Press::Write(write), cx);
            assert!(
                faraday_kernel::StepFlow::forward(&mut f, cx).is_ok(),
                "{id}"
            );
            with_show(|show| {
                (
                    f.onward_held(Step::Confirm, &cx.view, show),
                    f.onward_text(Step::Confirm, &cx.view, show)
                        .map(|t| t.as_str().to_string()),
                )
            })
        };
        assert_eq!(confirm("stick", Write::Whole), (false, None));
        assert_eq!(confirm("faraday", Write::Whole), (true, None));
        assert_eq!(confirm("faraday", Write::Keep), (true, None));
        for (id, size) in [
            ("fixed", "32 GB"),
            ("large", "256 GB"),
            ("foreign", "32 GB"),
            ("locked", "32 GB"),
        ] {
            let (held, text) = confirm(id, Write::Whole);
            assert!(held, "{id}");
            // A size keeps its unit on its line with a no-break space.
            let size = size.replace(' ', "\u{a0}");
            assert!(
                text.as_ref().is_some_and(|t| t.contains(&size)),
                "{id} {text:?}"
            );
        }
    });
}

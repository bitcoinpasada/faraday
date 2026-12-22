//! The write order Confirm's Write sends: the disk chosen and confirmed, the fixture image with
//! its sums, and only what that write takes.

use faraday_app_test::with_show;
use faraday_kernel::{FactsChanged, Notice, Onward, StepFlow};
use faraday_port::Text;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_port::system::{
    BootFile, BootSigner, Disk, ImageFinding, InUse, Mode, Reason, Source, WriteStage,
};
use faraday_present::ShowFlow;

use super::{
    BUILD, FIXTURE, FIXTURE_IMG_SHA256, FIXTURE_XZ, GB, faraday_stick, fixture, fixture_named,
    flow, hex, press, usb, with_cx,
};
use crate::pick::{Making, NameRefused, Refused};
use crate::state::Boot;
use crate::{Answer, MakeStick, Own, Press, Refusal, Step, Write};

/// The flow at Confirm, the disk `id` chosen and What to write? passed.
fn at_confirm(f: &mut MakeStick, id: &str, cx: &faraday_kernel::Ctx<'_>) {
    press(f, Press::Disk(Text::of(id)), cx);
    assert_eq!(f.at, Step::What);
    assert!(f.forward(cx).is_ok());
    assert_eq!(f.at, Step::Confirm);
}

/// `text` typed into the Name, after a press on the field.
fn type_name(f: &mut MakeStick, text: &str, cx: &faraday_kernel::Ctx<'_>) {
    press(f, Press::NameField, cx);
    for c in text.chars() {
        let key = Typed {
            key: Key::Char(c),
            by: KeyBy::Hardware,
        };
        press(f, Press::NameKey(key), cx);
    }
}

/// Invariant: Confirm's write order names exactly the disk the person chose (its id, device, serial and size as listed) and the fixture image found, with the SHA-256 of the file itself and of the image inside; a new stick is written whole, cleared first only when that is ticked, with the release's boot file and no name unless one is typed.
/// Regression: The order names another disk than the one chosen, or carries sums that are not the image's, so the adapter writes a disk or a file nobody confirmed.
/// Owner: app
#[test]
fn the_order_names_the_chosen_disk_and_the_fixture_image() {
    with_cx(|cx| {
        let disks = vec![usb("other", 64 * GB), usb("stick", 32 * GB)];
        let mut f = flow(Making::Stick, disks, vec![fixture(BUILD)], cx);
        at_confirm(&mut f, "stick", cx);
        let Ok(order) = f.order() else {
            panic!("no order at Confirm");
        };
        let stick = usb("stick", 32 * GB);
        assert_eq!(order.disk, stick.id);
        assert_eq!(order.device, stick.device);
        assert_eq!(order.serial, stick.serial);
        assert_eq!(order.size, stick.size);
        assert_eq!(
            order.source,
            Source::Found {
                path: Text::of(FIXTURE),
                xz_sha256: Text::of(&hex(&faraday_crypto::sha256(FIXTURE_XZ))),
                img_sha256: Text::of(FIXTURE_IMG_SHA256),
            }
        );
        assert_eq!(order.mode, Mode::Whole);
        assert!(!order.clear_first);
        assert_eq!(order.boot_file, None);
        assert_eq!(order.name, None);
        assert!(matches!(f.onward(&cx.view), Onward::Ready));
        press(&mut f, Press::Clear, cx);
        assert!(f.order().is_ok_and(|o| o.clear_first));
    });
}

/// Invariant: A disk removed, replaced by another with the same id, or put in use after Confirm is not written: the order is refused (not the one confirmed, or in use) and Write is not pressable.
/// Regression: A stick swapped for another between Confirm and Write is erased, because the order was made from what was chosen rather than from what is attached at the press.
/// Owner: app
#[test]
fn a_disk_changed_after_confirm_is_not_written() {
    with_cx(|cx| {
        let mut f = flow(
            Making::Stick,
            vec![usb("stick", 32 * GB)],
            vec![fixture(BUILD)],
            cx,
        );
        at_confirm(&mut f, "stick", cx);
        assert!(f.order().is_ok());
        let not_confirmed = Err(Refusal::NotConfirmed(Making::Stick));
        // Another stick under the same id: another serial.
        f.seen.disks = vec![Disk {
            serial: Text::of("ANOTHER"),
            ..usb("stick", 32 * GB)
        }];
        assert_eq!(f.order(), not_confirmed);
        assert!(matches!(f.onward(&cx.view), Onward::Refused(_)));
        // The same stick, mounted where the computer uses it.
        f.seen.disks = vec![Disk {
            in_use: Some(InUse::Mounted(Text::of("/srv/data"))),
            ..usb("stick", 32 * GB)
        }];
        assert_eq!(
            f.order(),
            Err(Refusal::Disk(Refused::Mounted(Text::of("/srv/data"))))
        );
        // Removed: the device's facts list no disk at all.
        let _ = f.notice(&Notice::Facts(FactsChanged::System), cx);
        assert!(f.seen.disks.is_empty());
        assert_eq!(f.order(), not_confirmed);
        assert!(f.forward(cx).is_err());
        assert_eq!(f.at, Step::Confirm);
    });
}

/// Invariant: Replace Faraday, keep data is offered only over a Faraday stick and never for a Pi card, is ticked first there unless the stick already holds this build, is refused over the same build, and writes the boot partition alone: never cleared first and never named.
/// Regression: Keep data is offered on a stick that holds no Faraday, or rewrites a stick that already holds this build, or a keep-data write clears or renames the stick and so loses the data partition.
/// Owner: app
#[test]
fn keep_data_is_only_over_a_faraday_stick_and_never_the_same_build() {
    with_cx(|cx| {
        let older = "6.6.84-faraday-0.1.0+ef24784b48d8";
        let mut f = flow(
            Making::Stick,
            vec![faraday_stick("old", older), usb("plain", 32 * GB)],
            vec![fixture(BUILD)],
            cx,
        );
        press(&mut f, Press::Disk(Text::of("old")), cx);
        assert_eq!(f.write, Write::Keep);
        assert!(f.forward(cx).is_ok());
        type_name(&mut f, "renamed", cx);
        press(&mut f, Press::Clear, cx);
        let Ok(order) = f.order() else {
            panic!("no keep-data order");
        };
        assert_eq!(order.mode, Mode::KeepData);
        assert!(!order.clear_first);
        assert_eq!(order.name, None);

        // A stick without Faraday: keep data is not offered.
        press(&mut f, Press::ChooseAgain, cx);
        press(&mut f, Press::Disk(Text::of("plain")), cx);
        assert_eq!(f.write, Write::Whole);
        press(&mut f, Press::Write(Write::Keep), cx);
        assert_eq!(f.write, Write::Whole);

        // A stick holding this very build: New Faraday stick is ticked, keep data refused.
        let same = Text::fill("6.6.84-faraday-{}", &[BUILD]);
        let mut f = flow(
            Making::Stick,
            vec![faraday_stick("same", &same)],
            vec![fixture(BUILD)],
            cx,
        );
        press(&mut f, Press::Disk(Text::of("same")), cx);
        assert_eq!(f.write, Write::Whole);
        let keep = Own::Press(Press::Write(Write::Keep));
        assert_eq!(f.refuses(&keep, &cx.view), Some(Refusal::SameBuild));
        press(&mut f, Press::Write(Write::Keep), cx);
        assert_eq!(f.order(), Err(Refusal::SameBuild));
        assert!(f.forward(cx).is_err());
        assert_eq!(f.at, Step::What);

        // A Pi card: never keep data, never cleared first.
        let mut card = flow(
            Making::PiCard,
            vec![faraday_stick("card", older)],
            vec![fixture_named("faraday-pi-fixture.img.xz", BUILD)],
            cx,
        );
        press(&mut card, Press::Disk(Text::of("card")), cx);
        assert_eq!(card.write, Write::Whole);
        press(&mut card, Press::Write(Write::Keep), cx);
        press(&mut card, Press::Clear, cx);
        assert!(card.forward(cx).is_ok());
        let Ok(order) = card.order() else {
            panic!("no card order");
        };
        assert_eq!(order.mode, Mode::Whole);
        assert!(!order.clear_first);
        assert_eq!(order.boot_file, None);
    });
}

/// Invariant: The Name is typed on Confirm, not before, and is written as FAT writes it, in capitals; a name longer than 11 characters, with a character FAT cannot hold, or a boot partition's own name, refuses the write and says why; an empty Name writes none.
/// Regression: A Name typed on What to write? is lost or ignored, a lower-case name is written as typed, or a stick is named EFI and taken for a boot partition.
/// Owner: app
#[test]
fn the_name_is_typed_on_confirm_and_written_in_capitals() {
    with_cx(|cx| {
        let mut f = flow(
            Making::Stick,
            vec![usb("stick", 32 * GB)],
            vec![fixture(BUILD)],
            cx,
        );
        press(&mut f, Press::Disk(Text::of("stick")), cx);
        type_name(&mut f, "early", cx);
        assert!(f.name.read(0).text().is_empty(), "typed before Confirm");
        assert!(f.forward(cx).is_ok());
        type_name(&mut f, "my stick", cx);
        assert_eq!(f.order().map(|o| o.name), Ok(Some(Text::of("MY STICK"))));
        for (typed, why) in [
            ("a name too long", NameRefused::Long),
            ("efi", NameRefused::BootName),
            ("a*b", NameRefused::Character),
        ] {
            f.name = faraday_text_field::State::new(
                faraday_text_field::Rules::public().capped(crate::state::NAME_CAP),
            );
            type_name(&mut f, typed, cx);
            assert_eq!(f.order(), Err(Refusal::Name(why)), "{typed}");
            assert!(matches!(f.onward(&cx.view), Onward::Refused(_)));
        }
    });
}

/// Invariant: A write's progress or its answer that comes when no write was asked changes nothing: the flow never shows Written, or Not written, for a write it did not ask.
/// Regression: A late answer of an earlier write, or a progress fact, moves the flow to Written and tells the person a stick is ready that was never written. (main 698c7b8e0)
/// Owner: app
#[test]
fn an_answer_with_no_write_asked_changes_nothing() {
    with_cx(|cx| {
        let mut f = flow(
            Making::Stick,
            vec![usb("stick", 32 * GB)],
            vec![fixture(BUILD)],
            cx,
        );
        at_confirm(&mut f, "stick", cx);
        let _ = f.own(Own::Progress(WriteStage::Writing, 10, 100), cx);
        assert!(f.writing.is_none());
        let _ = f.own(Own::Written(Ok(())), cx);
        assert!(f.ended.0.is_none());
        assert_eq!(f.at, Step::Confirm);
    });
}

/// Invariant: A stick is written with a boot file the person signed only once the check of the file taken last, against the image chosen, has passed; with none, the write is refused.
/// Regression: An earlier file's late answer passes the file taken since, a file checked against one image is written with another, or a failed check still writes.
/// Owner: app
#[test]
fn a_signed_boot_file_is_written_only_once_checked_against_the_image_chosen() {
    let (one, two) = (
        Text::of("/downloads/one.efi"),
        Text::of("/downloads/two.efi"),
    );
    let passed = |path: &Text| {
        Ok((
            BootFile {
                path: path.duplicate(),
                sha256: Text::of("e1"),
            },
            BootSigner {
                subject: Text::of("Me"),
                fingerprint: Text::of("f1"),
            },
        ))
    };
    with_cx(|cx| {
        let mut other = fixture_named("other.img.xz", BUILD);
        if let ImageFinding::Found(found) = &mut other {
            found.img_sha256 = Text::of("another");
        }
        let images = vec![fixture(BUILD), other];
        let mut f = flow(Making::Stick, vec![usb("stick", 32 * GB)], images, cx);
        press(&mut f, Press::Disk(Text::of("stick")), cx);
        press(&mut f, Press::Boot(Boot::Signed), cx);
        let files = vec![one.duplicate(), two.duplicate()];
        let _ = f.own(Own::BootFiles(Text::of("/downloads"), files), cx);
        assert_eq!(f.forward(cx).err(), Some(Refusal::NoBootFile));
        press(&mut f, Press::BootFile(one.duplicate()), cx);
        press(&mut f, Press::BootFile(two.duplicate()), cx);
        // The first file's answer comes late.
        let _ = f.own(Own::BootChecked(one.duplicate(), passed(&one)), cx);
        assert_eq!(f.forward(cx).err(), Some(Refusal::Checking));
        let _ = f.own(Own::BootChecked(two.duplicate(), Err(Reason::Adapter)), cx);
        assert_eq!(f.forward(cx).err(), Some(Refusal::NoBootFile));
        press(&mut f, Press::BootFile(two.duplicate()), cx);
        let _ = f.own(Own::BootChecked(two.duplicate(), passed(&two)), cx);
        assert!(f.forward(cx).is_ok());
        let Ok(order) = f.order() else {
            panic!("no order with the checked file");
        };
        assert_eq!(order.boot_file.map(|b| b.path), Some(two.duplicate()));
        // Another image is taken: the file was checked against the first.
        press(&mut f, Press::Image(Text::of("another")), cx);
        assert_eq!(f.order(), Err(Refusal::NoBootFile));
    });
}

/// Invariant: A stick is written from a stick image and a Pi card from a Pi image, though both are in Downloads.
/// Regression: A Pi image is written to a stick, which then starts no computer, or a stick image to a card.
/// Owner: app
#[test]
fn the_image_written_is_for_what_is_being_made() {
    with_cx(|cx| {
        let mut pi = fixture_named("faraday-pi-fixture.img.xz", BUILD);
        if let ImageFinding::Found(found) = &mut pi {
            found.img_sha256 = Text::of("the-pi-image");
        }
        for (making, sum) in [
            (Making::Stick, FIXTURE_IMG_SHA256),
            (Making::PiCard, "the-pi-image"),
        ] {
            let images = vec![pi.clone(), fixture(BUILD)];
            let images = match making {
                Making::Stick => images,
                Making::PiCard => images.into_iter().rev().collect(),
            };
            let mut f = flow(making, vec![usb("stick", 32 * GB)], images, cx);
            at_confirm(&mut f, "stick", cx);
            let Ok(Source::Found { img_sha256, .. }) = f.order().map(|o| o.source) else {
                panic!("no order at Confirm");
            };
            assert_eq!(img_sha256.as_str(), sum);
        }
    });
}

/// Invariant: A write that failed is shown as not written, with Try again and no offer to start from the stick; one that ended well offers no Try again, and Try again alone goes back to the disks.
/// Regression: A failed write is taken as written, so the person starts the computer from a stick that is not one.
/// Owner: app
#[test]
fn only_a_write_that_ended_well_is_shown_as_written() {
    for result in [Ok(()), Err(Reason::NotCarried)] {
        let written = result.is_ok();
        with_cx(|cx| {
            let disks = vec![usb("stick", 32 * GB)];
            let mut f = flow(Making::Stick, disks, vec![fixture(BUILD)], cx);
            at_confirm(&mut f, "stick", cx);
            assert!(f.forward(cx).is_ok());
            assert_eq!(f.at, Step::Writing);
            let _ = f.own(Own::Written(result), cx);
            assert!(matches!(f.answer(Step::Done), Some(Answer::Written(w)) if w == written));
            let ways: Vec<Press> = with_show(|show| {
                ShowFlow::ways_on(&f, Step::Done, &cx.view, show)
                    .into_iter()
                    .map(|(_, p)| p)
                    .collect()
            });
            let offered = if written {
                Press::Start
            } else {
                Press::TryAgain
            };
            assert!(ways == [offered]);
            press(&mut f, Press::TryAgain, cx);
            assert_eq!(f.at, if written { Step::Done } else { Step::Disk });
        });
    }
}

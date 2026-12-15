//! A Faraday stick whose version was not read (Windows reads it through the elevated copy):
//! ticking Keep data asks for it, Continue waits, and a read that fails unticks Keep data.

use faraday_kernel::StepFlow;
use faraday_port::Text;
use faraday_port::system::{FaradayStick, Reason};

use super::{BUILD, GB, fixture, flow, press, usb, with_cx};
use crate::pick::Making;
use crate::{MakeStick, Own, Press, Refusal, Step, Write};

/// A Faraday stick whose listing carried no version.
fn unread(id: &str) -> faraday_port::system::Disk {
    faraday_port::system::Disk {
        faraday: Some(FaradayStick {
            release: None,
            read: false,
            boot_sha256: None,
        }),
        ..usb(id, 32 * GB)
    }
}

/// The adapter's answer to the read of stick `id`.
fn answer(
    f: &mut MakeStick,
    id: &str,
    read: Result<(Option<Text>, Option<Text>), Reason>,
    cx: &faraday_kernel::Ctx<'_>,
) {
    let _ = f.own(
        Own::VersionRead(
            Text::of(id),
            Text::fill("SERIAL-{}", &[id]),
            32 * GB,
            read,
        ),
        cx,
    );
}

/// Invariant: Keep data ticked on a stick whose version was not read makes Continue wait for the read, and a read that fails unticks Keep data, so a write never goes ahead on a version nobody knows; a read that succeeds lets Continue go on with Keep data still ticked.
/// Regression: An unreadable stick version read as "0.1.0 or earlier" and switched off Keep data's rules (dba7f1240), or Continue went on to Confirm before the read answered. (main dba7f1240)
/// Owner: app
#[test]
fn keep_data_waits_for_a_version_read_and_a_failed_read_unticks_it() {
    with_cx(|cx| {
        let mut f = flow(Making::Stick, vec![unread("old")], vec![fixture(BUILD)], cx);
        press(&mut f, Press::Disk(Text::of("old")), cx);
        assert_eq!(f.at, Step::What);
        // An unread stick starts on a new stick: nothing is read until Keep data is ticked.
        assert_eq!(f.write, Write::Whole);
        assert!(f.reading.is_none());
        press(&mut f, Press::Write(Write::Keep), cx);
        assert_eq!(f.write, Write::Keep);
        assert!(f.reading.is_some());
        assert_eq!(f.forward(cx).err(), Some(Refusal::Reading));
        answer(&mut f, "old", Err(Reason::NotCarried), cx);
        assert!(f.reading.is_none());
        assert_eq!(f.write, Write::Whole);
        assert!(f.forward(cx).is_ok());
        assert_eq!(f.at, Step::Confirm);
    });
    with_cx(|cx| {
        let older = Text::of("6.6.84-faraday-0.1.0+ef24784b48d8");
        let mut f = flow(Making::Stick, vec![unread("old")], vec![fixture(BUILD)], cx);
        press(&mut f, Press::Disk(Text::of("old")), cx);
        press(&mut f, Press::Write(Write::Keep), cx);
        answer(&mut f, "old", Ok((Some(older), None)), cx);
        assert_eq!(f.write, Write::Keep);
        assert!(f.forward(cx).is_ok());
        assert_eq!(f.at, Step::Confirm);
    });
}

/// Invariant: A version read that arrives for a stick no longer attached is not kept.
/// Regression: The Starter kept a version read for a stick rewritten elsewhere and plugged back, so Keep data judged it by what it held before.
/// Owner: app
#[test]
fn a_version_read_for_a_stick_no_longer_attached_is_not_kept() {
    with_cx(|cx| {
        let mut f = flow(Making::Stick, vec![unread("old")], vec![fixture(BUILD)], cx);
        press(&mut f, Press::Disk(Text::of("old")), cx);
        press(&mut f, Press::Write(Write::Keep), cx);
        answer(&mut f, "gone", Ok((Some(Text::of("x")), None)), cx);
        assert!(f.versions.0.is_empty());
        assert_eq!(f.write, Write::Keep);
    });
}

/// Invariant: Keep data is not refused as the same build while the stick's boot partition is not the release's, so a keep-data write that stopped part way can be written again.
/// Regression: A keep-data write that stopped part way left the new version at the boot partition's start, and Again refused keep data as the same build. (main dc63f6353)
/// Owner: app
#[test]
fn a_keep_data_write_that_stopped_part_way_is_written_again() {
    with_cx(|cx| {
        let same = Text::fill("6.6.84-faraday-{}", &[BUILD]);
        let mut image = fixture(BUILD);
        if let faraday_port::system::ImageFinding::Found(found) = &mut image {
            found.boot_sha256 = Some(Text::of("release-sum"));
        }
        let mut half = super::faraday_stick("half", &same);
        if let Some(f) = half.faraday.as_mut() {
            f.boot_sha256 = Some(Text::of("another-sum"));
        }
        let mut f = flow(Making::Stick, vec![half], vec![image], cx);
        press(&mut f, Press::Disk(Text::of("half")), cx);
        assert_eq!(f.write, Write::Keep);
        assert!(f.forward(cx).is_ok());
        assert_eq!(f.at, Step::Confirm);
    });
}

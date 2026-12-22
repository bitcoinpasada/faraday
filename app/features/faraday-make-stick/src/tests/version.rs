//! A Faraday stick whose version was not read (Windows reads it through the elevated copy):
//! ticking Keep data asks for it, Continue waits, and a read that fails unticks Keep data.

use faraday_kernel::{FactsChanged, Notice, StepFlow};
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
        Own::VersionRead(Text::of(id), Text::fill("SERIAL-{}", &[id]), 32 * GB, read),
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

/// Invariant: A version read is kept only while its stick stays attached: one for a stick not attached is dropped, and one read earlier is forgotten once the stick is pulled out.
/// Regression: The Starter kept a version read for a stick rewritten elsewhere and plugged back, so Keep data judged it by what it held before.
/// Owner: app
#[test]
fn a_version_read_is_forgotten_with_its_stick() {
    with_cx(|cx| {
        let mut f = flow(Making::Stick, vec![unread("old")], vec![fixture(BUILD)], cx);
        press(&mut f, Press::Disk(Text::of("old")), cx);
        press(&mut f, Press::Write(Write::Keep), cx);
        answer(&mut f, "gone", Ok((Some(Text::of("x")), None)), cx);
        assert!(f.versions.0.is_empty());
        assert_eq!(f.write, Write::Keep);
        answer(&mut f, "old", Ok((Some(Text::of("x")), None)), cx);
        assert_eq!(f.versions.0.len(), 1);
    });
    // Pulled out, then plugged back: the version is read afresh.
    with_cx(|cx| {
        let mut f = flow(Making::Stick, vec![unread("old")], vec![fixture(BUILD)], cx);
        press(&mut f, Press::Disk(Text::of("old")), cx);
        press(&mut f, Press::Write(Write::Keep), cx);
        answer(&mut f, "old", Ok((Some(Text::of("x")), None)), cx);
        let _ = f.notice(&Notice::Facts(FactsChanged::System), cx);
        with_listed(vec![unread("old")], |cx| {
            let _ = f.notice(&Notice::Facts(FactsChanged::System), cx);
            press(&mut f, Press::Disk(Text::of("old")), cx);
            assert_eq!(shown_read(&f), Some(false));
        });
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

/// A device's context whose computer lists these disks, as the view's facts do after a write.
fn with_listed<R>(
    disks: Vec<faraday_port::system::Disk>,
    f: impl FnOnce(&faraday_kernel::Ctx<'_>) -> R,
) -> R {
    let view = faraday_app_test::TestView::device().with_disks(disks);
    let cx = view.ctx();
    f(&cx)
}

/// What the person sees of the stick's version: whether the flow shows it read.
fn shown_read(f: &MakeStick) -> Option<bool> {
    f.chosen_disk()?.faraday.as_ref().map(|s| s.read)
}

/// Invariant: A stick just written, done or failed, shows the version its own listing carries again, not the one read before the write, so Keep data is judged by what the stick holds now.
/// Regression: The version the elevated copy read stayed on a rewritten stick, which showed its old version and Keep data was judged by it. (main dba7f1240)
/// Owner: app
#[test]
fn a_written_stick_shows_its_own_version_again_done_or_failed() {
    for result in [Ok(()), Err(Reason::NotCarried)] {
        let disks = vec![unread("old")];
        with_listed(disks.clone(), |cx| {
            let older = Text::of("6.6.84-faraday-0.1.0+ef24784b48d8");
            let mut f = flow(Making::Stick, disks, vec![fixture(BUILD)], cx);
            press(&mut f, Press::Disk(Text::of("old")), cx);
            press(&mut f, Press::Write(Write::Keep), cx);
            answer(&mut f, "old", Ok((Some(older), None)), cx);
            assert_eq!(shown_read(&f), Some(true));
            assert!(f.forward(cx).is_ok());
            assert!(f.forward(cx).is_ok());
            assert_eq!(f.at, Step::Writing);
            let _ = f.own(Own::Written(result), cx);
            assert_eq!(f.at, Step::Done);
            assert_eq!(shown_read(&f), Some(false));
        });
    }
}

/// Invariant: A version read asked before a write is not believed after it, done or failed: it saw the stick as it was before, so the stick keeps showing its own listing.
/// Regression: A read asked before the write and answered after it was taken, and the rewritten stick showed its old version. (main e48785ec0)
/// Owner: app
#[test]
fn a_version_read_asked_before_the_write_is_dropped_after_it() {
    for result in [Ok(()), Err(Reason::NotCarried)] {
        let disks = vec![unread("old")];
        with_listed(disks.clone(), |cx| {
            let mut f = flow(Making::Stick, disks, vec![fixture(BUILD)], cx);
            press(&mut f, Press::Disk(Text::of("old")), cx);
            // Keep data ticked asks the read; ticking a new stick again leaves it unanswered.
            press(&mut f, Press::Write(Write::Keep), cx);
            assert!(f.reading.is_some());
            press(&mut f, Press::Write(Write::Whole), cx);
            assert!(f.forward(cx).is_ok());
            assert!(f.forward(cx).is_ok());
            assert_eq!(f.at, Step::Writing);
            let _ = f.own(Own::Written(result), cx);
            answer(
                &mut f,
                "old",
                Ok((Some(Text::of("6.6.84-faraday-0.1.0+x")), None)),
                cx,
            );
            assert_eq!(shown_read(&f), Some(false));
        });
    }
}

//! Check this stick (Windows), where the boot partition is the elevated copy's to read, and the
//! line it shows against the release: a judgement belongs to the release it was asked for, and a
//! stick that could not be judged says so and is not offered the check again.

use faraday_kernel::{Ctx, StepFlow};
use faraday_port::Text;
use faraday_port::system::{
    BootCheck, Camera, Computer, Disk, FaradayStick, FoundImage, ImageFinding, Os, Reason,
};

use super::{BUILD, GB, fixture_named, seen, usb, with_cx};
use crate::pick::Making;
use crate::{MakeStick, Own, Press};

const RELEASE_SUM: &str = "aa11";
const OTHER_SUM: &str = "bb22";

fn windows() -> Computer {
    Computer {
        os: Os::Windows,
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

/// The release's image, listing `sum` as its boot partition's.
fn release(name: &str, sum: &str) -> ImageFinding {
    match fixture_named(name, BUILD) {
        ImageFinding::Found(f) => ImageFinding::Found(FoundImage {
            boot_sha256: Some(Text::of(sum)),
            ..f
        }),
        other => other,
    }
}

/// A Faraday stick the listing did not read, as Windows lists it.
fn unread() -> Disk {
    Disk {
        faraday: Some(FaradayStick {
            release: None,
            read: false,
            boot_sha256: None,
        }),
        ..usb("old", 32 * GB)
    }
}

/// The flow on Windows with the unread stick attached and the release `sum` found.
fn on_windows(sum: &str, cx: &Ctx<'_>) -> MakeStick {
    let mut s = seen(vec![unread()]);
    s.computer = Some(windows());
    let mut f = MakeStick::new(Making::Stick, s);
    let _ = f.own(Own::Images(vec![release("fixture.img.xz", sum)]), cx);
    f
}

fn answer(
    f: &mut MakeStick,
    read: Result<(Option<Text>, Option<Text>), Reason>,
    signed: Option<bool>,
    cx: &Ctx<'_>,
) {
    let _ = f.own(
        Own::Checked(
            Text::of("old"),
            Text::fill("SERIAL-{}", &["old"]),
            32 * GB,
            read,
            signed,
        ),
        cx,
    );
}

fn press_check(f: &mut MakeStick, cx: &Ctx<'_>) {
    let _ = f.own(Own::Press(Press::CheckStick), cx);
}

/// Invariant: A judgement of a stick's boot partition belongs to the release it was asked against: the line shows while that release is the one listed, and another release in its place shows none and offers the check again.
/// Regression: On Linux the check answer was not filed under the release asked for, so another release's answer showed under this one, and a Windows stick's answer was not tied to its release (main c2dab4804, 0e7f27169)
/// Owner: app
#[test]
fn a_judgement_is_filed_under_the_release_it_was_asked_for() {
    with_cx(|cx| {
        let mut f = on_windows(RELEASE_SUM, cx);
        assert!(f.can_check());
        assert_eq!(f.boot_check(), None);
        press_check(&mut f, cx);
        // Asked once: the button is not offered while the read is under way.
        assert!(!f.can_check());
        let read = Ok((None, Some(Text::of(OTHER_SUM))));
        answer(&mut f, read, Some(true), cx);
        assert_eq!(f.boot_check(), Some(BootCheck::MatchesSigned));
        assert!(!f.can_check());
        // Another release is listed: the judgement was of the first, so no line shows.
        let _ = f.own(Own::Images(vec![release("other.img.xz", "cc33")]), cx);
        assert_eq!(f.boot_check(), None);
        assert!(f.can_check());
    });
}

/// Invariant: A stick that Check this stick cannot judge against the release says so on the card and is not offered the check again, and a check that failed says why on the card alone, never on the Keep data page.
/// Regression: A stick that could not be judged was offered the check again, and a failed check did not say why (main c2dab4804, 0e7f27169)
/// Owner: app
#[test]
fn a_stick_that_cannot_be_judged_says_so_and_is_not_offered_again() {
    with_cx(|cx| {
        let mut f = on_windows(RELEASE_SUM, cx);
        press_check(&mut f, cx);
        // The partition read is not the release's and came back with no judgement.
        answer(&mut f, Ok((None, Some(Text::of(OTHER_SUM)))), None, cx);
        assert_eq!(f.boot_check(), None);
        assert_eq!(f.card(Making::Stick).failure, Some(Reason::NotJudged));
        assert!(!f.can_check());
    });
    with_cx(|cx| {
        let mut f = on_windows(RELEASE_SUM, cx);
        press_check(&mut f, cx);
        answer(&mut f, Err(Reason::Adapter), None, cx);
        // A declined or refused check says why on the card, and is offered again.
        assert_eq!(f.card(Making::Stick).failure, Some(Reason::Adapter));
        assert!(f.can_check());
        assert!(f.unread.0.is_none());
        // A read that is the release's own sum is a match, never a failure.
        press_check(&mut f, cx);
        answer(&mut f, Ok((None, Some(Text::of(RELEASE_SUM)))), None, cx);
        assert_eq!(f.boot_check(), Some(BootCheck::Matches));
        assert_eq!(f.card(Making::Stick).failure, None);
    });
}

/// Invariant: On Linux a boot partition unlike the release's is judged once it is asked about, the line showing only for an answer to what was asked and only while that release is listed.
/// Regression: An answer nobody asked for marks a stick as matching the release, or a judgement of one release shows under another (main c2dab4804, 0e7f27169).
/// Owner: app
#[test]
fn a_judgement_on_linux_is_taken_only_for_what_was_asked() {
    with_cx(|cx| {
        let mut read = unread();
        if let Some(f) = read.faraday.as_mut() {
            f.read = true;
            f.boot_sha256 = Some(Text::of(OTHER_SUM));
        }
        let mut s = seen(vec![read]);
        s.computer = Some(Computer {
            os: Os::Linux,
            ..windows()
        });
        let mut f = MakeStick::new(Making::Stick, s);
        let _ = f.own(
            Own::Images(vec![release("fixture.img.xz", RELEASE_SUM)]),
            cx,
        );
        assert_eq!(f.boot_check(), None);
        let answered = |f: &mut MakeStick, want: &str, cx: &Ctx<'_>| {
            let judged = Own::BootJudged(
                Text::of("old"),
                Text::fill("SERIAL-{}", &["old"]),
                32 * GB,
                Text::of(OTHER_SUM),
                Text::of(want),
                Some(true),
            );
            let _ = f.own(judged, cx);
        };
        answered(&mut f, "cc33", cx);
        assert_eq!(f.boot_check(), None);
        answered(&mut f, RELEASE_SUM, cx);
        assert_eq!(f.boot_check(), Some(BootCheck::MatchesSigned));
        let _ = f.own(Own::Images(vec![release("other.img.xz", "cc33")]), cx);
        assert_eq!(f.boot_check(), None);
    });
}

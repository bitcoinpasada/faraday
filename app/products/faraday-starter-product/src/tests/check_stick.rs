//! Check this stick on Make's stick card, as a person presses it on Windows.

use faraday_fixture_adapters::Fixtures;
use faraday_port::Text;
use faraday_port::event::SystemFact;
use faraday_port::system::{
    Bus, Camera, Computer, Disk, FaradayStick, FoundImage, ImageFinding, Os, Volume,
};
use faraday_present::FlowPress;
use faraday_starter::Page;
use std::path::Path;

use super::Run;
use crate::Press;

fn outside(p: faraday_starter::Press) -> impl Fn(&Press) -> bool {
    move |q| *q == Press::Outside(p.clone())
}

fn check() -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Make(FlowPress::Own(
        faraday_make_stick::Press::CheckStick,
    )))
}

/// Invariant: On Windows a Faraday stick whose boot partition was not read offers Check this stick on Make's stick card, and a check the adapter could not answer says why there and offers the check again.
/// Regression: Make's stick card had no Check this stick, so a stick read through the elevated copy was never judged against the release (main c2dab4804)
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test reads the text the page drew"
)]
fn check_this_stick_is_offered_on_the_card_and_a_failure_says_why() {
    let mut fixtures = Fixtures::starter(Path::new(""));
    fixtures.images_found(vec![ImageFinding::Found(FoundImage {
        path: Text::of("/downloads/faraday-stick.img.xz"),
        name: Text::of("faraday-stick.img.xz"),
        xz_sha256: Text::of("aa"),
        img_sha256: Text::of("bb"),
        inner_size: 39_936,
        build_id: Text::of("0.2.0+4d0680b1a2b3"),
        board: Text::of(""),
        panel: Text::of(""),
        starts: Vec::new(),
        boot_sha256: Some(Text::of("cc")),
    })]);
    let mut run = Run::start_with(fixtures);
    run.runtime.record_ink(true);
    run.tell(SystemFact::Computer(Computer {
        os: Os::Windows,
        maker: Text::of("Maker"),
        model: Text::of("Model"),
        family: Text::of("Family"),
        uefi: true,
        arm: false,
        secure_boot: Some(false),
        tpm_unlock: false,
        camera: Camera::Usable,
    }));
    run.touch_where(outside(faraday_starter::Press::Open(Page::MakeCards)));
    assert!(!run.on_screen_where(check()));
    run.tell(SystemFact::Disks(vec![Disk {
        id: Text::of("usb-1"),
        device: Text::of("fixture-disk-1"),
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
        faraday: Some(FaradayStick {
            release: None,
            read: false,
            boot_sha256: None,
        }),
    }]));
    assert!(run.on_screen_where(check()));
    run.touch_where(check());
    // The fixture adapter has no elevated copy: the answer is a refusal, said on the card.
    let why = faraday_present::system_reason_words(
        &faraday_port::system::Reason::NotCarried,
        &faraday_strings::EN,
    );
    assert!(super::guides::says(&mut run, why.as_str()));
    assert!(run.on_screen_where(check()));
}

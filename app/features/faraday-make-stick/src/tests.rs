//! Make a stick's rules on fixture disks and the repository's fixture image alone: no device is
//! listed, opened or written here. Every disk below is a value the test makes, and the one image
//! is `core/faraday-payload/tests/vectors/fixture.img.xz`, whose sums the write order must carry.
//! No test makes an ask: a write is the operating-system adapter's, and only its order is
//! checked.

use faraday_app_test::TestView;
use faraday_kernel::{Ctx, StepFlow};
use faraday_port::Text;
use faraday_port::system::{Bus, Disk, FaradayStick, FoundImage, ImageFinding, Volume};

use crate::pick::Making;
use crate::state::Seen;
use crate::{MakeStick, Own, Press};

mod boot_check;
mod choosing;
mod drawing;
mod ordering;
mod version;

/// The fixture image, as the finder would name its path.
const FIXTURE: &str = "core/faraday-payload/tests/vectors/fixture.img.xz";

/// Its bytes, to check the sums the order carries against the file itself.
const FIXTURE_XZ: &[u8] =
    include_bytes!("../../../../core/faraday-payload/tests/vectors/fixture.img.xz");

/// The SHA-256 of the image inside it, as `vectors/README.md` makes it.
const FIXTURE_IMG_SHA256: &str = "c3a69d3c8e5599d5dc08dc6780f76b30a8e4d53082a85d40c6cd2effd28dfb0c";

/// A gigabyte, as disks are sold.
const GB: u64 = 1_000_000_000;

/// The release the fixture image is taken to be.
const BUILD: &str = "0.2.0+4d0680b1a2b3";

/// Lower-case hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The fixture image as the finder reports it, under `name`, carrying build `build`.
fn fixture_named(name: &str, build: &str) -> ImageFinding {
    ImageFinding::Found(FoundImage {
        path: Text::of(FIXTURE),
        name: Text::of(name),
        xz_sha256: Text::of(&hex(&faraday_crypto::sha256(FIXTURE_XZ))),
        img_sha256: Text::of(FIXTURE_IMG_SHA256),
        inner_size: 39_936,
        build_id: Text::of(build),
        board: Text::of(""),
        panel: Text::of(""),
        starts: Vec::new(),
        boot_sha256: None,
    })
}

/// The fixture image as a stick's image.
fn fixture(build: &str) -> ImageFinding {
    fixture_named("fixture.img.xz", build)
}

/// A USB stick of `size` bytes with one FAT volume of files on it, named by `id`; its device is
/// a fixture name, never a device of the computer that runs the test.
fn usb(id: &str, size: u64) -> Disk {
    Disk {
        id: Text::of(id),
        device: Text::fill("fixture-disk-{}", &[id]),
        vendor: Text::of("Fixture"),
        model: Text::of("Stick"),
        serial: Text::fill("SERIAL-{}", &[id]),
        size,
        bus: Bus::Usb,
        fixed: false,
        volumes: vec![Volume {
            label: None,
            files: true,
            fs: Text::of("vfat"),
            encrypted: false,
        }],
        in_use: None,
        faraday: None,
    }
}

/// A Faraday stick holding the release `release` (a kernel release string).
fn faraday_stick(id: &str, release: &str) -> Disk {
    Disk {
        faraday: Some(FaradayStick {
            release: Some(Text::of(release)),
            read: true,
            boot_sha256: None,
        }),
        ..usb(id, 32 * GB)
    }
}

/// The operating system's facts with these disks attached and a writer present.
fn seen(disks: Vec<Disk>) -> Seen {
    Seen {
        disks,
        no_writer: false,
        given: None,
        wanted: Vec::new(),
        computer: None,
    }
}

/// The flow making `making` with `disks` attached, once the finder has answered with `images`.
fn flow(making: Making, disks: Vec<Disk>, images: Vec<ImageFinding>, cx: &Ctx<'_>) -> MakeStick {
    let mut f = MakeStick::new(making, seen(disks));
    let _ = f.own(Own::Images(images), cx);
    f
}

/// A press of the flow's own, as the page sends it; none of those used here asks anything.
fn press(f: &mut MakeStick, p: Press, cx: &Ctx<'_>) {
    let _ = f.own(Own::Press(p), cx);
}

/// Runs `f` with a device's context.
fn with_cx<R>(f: impl FnOnce(&Ctx<'_>) -> R) -> R {
    let view = TestView::device();
    let cx = view.ctx();
    f(&cx)
}

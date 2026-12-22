//! What an EDID says of a screen: its size (`docs/ORIENTATION.md` §2), the
//! native pixels, how large it is, and so how dense; and whether it is a
//! television or a KVM's capture side (`docs/STARTER.md` §3.1a).

use faraday_paper::edid::{Display, Size, display, edid_name, size};

/// Real screens' EDIDs, of the stick adapter's collection (`README.md` there says where each is
/// from): a television of Samsung's, and an MStar screen, no television maker's, that lists the
/// same HDMI block and broadcast timings.
pub const TELEVISION: &[u8] = include_bytes!(
    "../../../../adapters/faraday-stick-adapter/tests/edid/samsung-tv-1920x1080.edid"
);
const MSTAR: &[u8] = include_bytes!(
    "../../../../adapters/faraday-stick-adapter/tests/edid/mstar-11.6in-1920x1080.edid"
);

/// A 7-inch 800 × 1280 handheld's panel, as captured in the public EDID
/// database `linuxhw/EDID` (`Digital/Valve/VLV3001`). Its detailed timing
/// gives 60 × 60 mm, which is not the shape of its pixels; its screen
/// size is 10 × 15 cm.
const HANDHELD: &str = "\
00 ff ff ff ff ff ff 00 59 96 01 30 01 00 00 00
1e 1c 01 04 a5 0a 0f 78 16 00 00 00 00 00 00 00
00 00 00 00 00 00 01 00 01 00 01 00 01 00 01 00
01 00 01 00 01 00 0f 1b 20 48 30 00 2c 50 20 14
02 04 3c 3c 00 00 00 1e 00 00 00 fc 00 41 4e 58
37 35 33 30 20 55 0a 20 20 20 00 00 00 10 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 10
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 93";

fn bytes(hex: &str) -> Vec<u8> {
    hex.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("hex"))
        .collect()
}

/// A base block whose first detailed timing is `pixels` and `mm`, with a
/// screen size of `cm`.
fn block(pixels: (u16, u16), mm: (u16, u16), cm: (u8, u8)) -> Vec<u8> {
    let mut b = vec![0u8; 128];
    b[..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
    b[21] = cm.0;
    b[22] = cm.1;
    let d = &mut b[54..72];
    d[0] = 0x01; // a pixel clock: a timing
    d[2] = pixels.0 as u8;
    d[4] = ((pixels.0 >> 8) as u8) << 4;
    d[5] = pixels.1 as u8;
    d[7] = ((pixels.1 >> 8) as u8) << 4;
    d[12] = mm.0 as u8;
    d[13] = mm.1 as u8;
    d[14] = (((mm.0 >> 8) as u8) << 4) | ((mm.1 >> 8) as u8 & 0x0f);
    b
}

/// Invariant: A panel whose timing gives a placeholder for its image size is measured by its screen size in centimetres, and its pixels are the native mode's.
/// Regression: The timing's image size is read whatever its shape, so a 7-inch panel reads as three inches and everything is drawn large.
/// Owner: domain
#[test]
fn a_captured_handheld_panel_is_portrait_seven_inches_and_dense() {
    let s = size(&bytes(HANDHELD)).expect("an EDID");
    assert_eq!(s.pixels, Some((800, 1280)), "native portrait");
    // The detailed timing's 60 × 60 mm is not the panel's shape: the
    // screen size is read instead.
    assert_eq!(s.mm, Some((100, 150)));
    let inches = f64::from(s.diagonal_tenth_mm().expect("a size")) / 254.0;
    assert!((7.0..7.2).contains(&inches), "{inches}");
    assert_eq!(s.dpi(), Some(213));
}

/// Invariant: A panel's density is its pixels over its inches along the diagonal, rounded, whichever way it stands.
/// Regression: A diagonal is cut to a whole number before the division, or the image size's high bits are read from the wrong half of their byte, and the density is off.
/// Owner: domain
#[test]
fn a_panel_is_as_dense_as_its_pixels_over_its_inches() {
    // A 7-inch 1024 × 600 panel, landscape natively.
    let s = size(&block((1024, 600), (154, 90), (15, 9))).expect("an EDID");
    assert_eq!(s.pixels, Some((1024, 600)));
    assert_eq!(s.mm, Some((154, 90)), "the timing's size, the finer one");
    assert_eq!(s.dpi(), Some(169));
    // A 10-inch 800 × 1280 panel, portrait natively.
    let s = size(&block((800, 1280), (135, 216), (14, 22))).expect("an EDID");
    // 1509.97 pixels over 10.03 inches: 150.6.
    assert_eq!(s.dpi(), Some(151));
    // Over 255 mm both ways, whose high bits share a byte.
    let s = size(TELEVISION).expect("an EDID");
    assert_eq!(s.mm, Some((930, 530)));
}

/// Invariant: An EDID that gives no size, or no timing, gives no density, and bytes that are not an EDID give nothing.
/// Regression: A size of zero is divided by, or a display descriptor in the timing's place is read as pixels.
/// Owner: domain
#[test]
fn a_block_without_a_size_gives_no_density() {
    // A projector or a capture device: no size at all.
    let s = size(&block((1920, 1080), (0, 0), (0, 0))).expect("an EDID");
    assert_eq!(
        s,
        Size {
            pixels: Some((1920, 1080)),
            mm: None
        }
    );
    assert_eq!(s.dpi(), None);
    // No detailed timing first: no pixels, the size still read.
    let mut b = block((0, 0), (0, 0), (30, 20));
    b[54] = 0;
    let s = size(&b).expect("an EDID");
    assert_eq!(s.pixels, None);
    assert_eq!(s.mm, Some((300, 200)));
    assert_eq!(s.dpi(), None);
    // Not an EDID.
    assert_eq!(size(&[0u8; 128]), None);
    assert_eq!(size(&[]), None);
}

/// `edid` with its monitor name changed to `name`.
fn named(edid: &[u8], name: &str) -> Vec<u8> {
    let mut b = edid.to_vec();
    let at = (0..4)
        .map(|i| 54 + 18 * i)
        .find(|&at| b[at..at + 4] == [0, 0, 0, 0xfc])
        .expect("a name");
    b[at + 5..at + 18].copy_from_slice(format!("{name:<13}").as_bytes());
    assert_eq!(edid_name(&b).as_deref(), Some(name));
    b
}

/// Invariant: A screen that names itself something else is a television when its maker makes televisions and it has an HDMI block and an interlaced broadcast timing, and is not without any one of the three.
/// Regression: The walk over the extension's data blocks steps wrong and misses the block, or a maker alone makes a monitor a television.
/// Owner: domain
#[test]
fn a_television_is_known_by_its_maker_its_hdmi_block_and_a_broadcast_timing() {
    let tv = named(TELEVISION, "SAMSUNG");
    assert_eq!(display(&tv), Some(Display::Tv));
    // The same blocks under a maker of no televisions.
    assert_eq!(display(MSTAR), None);
    let without = |of: &[u8]| {
        let mut b = tv.clone();
        let at = b
            .windows(of.len())
            .rposition(|w| w == of)
            .expect("the block");
        (b[at], b[at + 1]) = (0xff, 0xff);
        b
    };
    // The HDMI block's maker's number, in the extension.
    assert_eq!(display(&without(&[0x03, 0x0c, 0x00])), None);
    // Its video codes changed to 1080p's; 5 and 7 are 1080i's and 480i's.
    let mut progressive = tv.clone();
    let video = 128 + 4;
    assert_eq!(progressive[video] >> 5, 2, "a video block first");
    let codes = usize::from(progressive[video] & 0x1f);
    progressive[video + 1..=video + codes].fill(16);
    assert_eq!(display(&progressive), None);
    // A code marked as the native one is the same timing.
    progressive[video + 1] = 0x80 | 5;
    assert_eq!(display(&progressive), Some(Display::Tv));
}

/// Invariant: A screen's name says it is a television or a KVM's capture side only by a word that does.
/// Regression: Any name with the letters TV in it is taken for a television, or a KVM is told as its maker's television.
/// Owner: domain
#[test]
fn a_screens_name_says_what_it_is() {
    for (name, want) in [
        ("SAM-TV", Some(Display::Tv)),
        ("LGTV", Some(Display::Tv)),
        ("HDTVBOX", None),
        ("MULTIVIEWTV", None),
        ("PiKVM V4", Some(Display::Kvm)),
        ("TinyPilot TV", Some(Display::Kvm)),
    ] {
        assert_eq!(display(&named(MSTAR, name)), want, "{name}");
    }
}

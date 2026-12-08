//! The density a real screen's EDID gives (`docs/ORIENTATION.md` §2.1), over the kept EDIDs of
//! `tests/edid`: a screen of 11 inches or less is laid out at its own density, a larger one and
//! one whose size is not believed keep `faraday.dpi`.

use std::path::PathBuf;

use faraday_paper::edid;

use crate::orient::edid_dpi;

/// The kept EDID called `name`.
fn edid_of(name: &str) -> Vec<u8> {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "tests", "edid", name]
        .iter()
        .collect();
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The density the screen in `name` gives at its native mode, `pixels`.
fn density(name: &str, pixels: (u16, u16)) -> Option<u16> {
    edid_dpi(edid::size(&edid_of(name)), pixels)
}

/// Invariant: a screen of 11 inches or less whose EDID gives its size is laid out at the density of its diagonal, and a diagonal just over 11 inches keeps the default.
/// Regression: a small panel laid out at `faraday.dpi`, or the 11-inch edge moved so a laptop-sized screen is taken for a small panel.
/// Owner: adapter
#[test]
fn a_small_screen_gets_the_density_of_its_diagonal_up_to_eleven_inches() {
    for (name, pixels, dpi) in [
        ("hannstar-7in-800x480.edid", (800, 480), 135),
        ("cpt-7in-1280x800.edid", (1280, 800), 215),
        ("displaylink-7in-1024x600.edid", (1024, 600), 170),
        ("eve-10.1in-1280x800.edid", (1280, 800), 150),
        ("vizta-10.1in-1024x600.edid", (1024, 600), 118),
        ("waveshare-8.9in-2560x1600.edid", (2560, 1600), 339),
        ("waveshare-10.1in-1920x1200.edid", (1920, 1200), 226),
        ("samsung-10.79in-1920x1080.edid", (1920, 1080), 204),
        ("boe-10.99in-2160x1440.edid", (2160, 1440), 236),
    ] {
        assert_eq!(density(name, pixels), Some(dpi), "{name}");
    }
    for (name, pixels) in [
        ("boe-11.02in-2160x1440.edid", (2160, 1440)),
        ("mstar-11.6in-1920x1080.edid", (1920, 1080)),
        ("waveshare-11.9in-2560x1600.edid", (2560, 1600)),
        ("dell-24in-1920x1080.edid", (1920, 1080)),
        ("samsung-tv-1920x1080.edid", (1920, 1080)),
    ] {
        assert_eq!(density(name, pixels), None, "{name}");
    }
}

/// Invariant: a detailed timing's image size that is not the shape of its pixels is not believed, and the screen's size in centimetres takes its place where that is the shape.
/// Regression: a placeholder image size (60 x 60 mm for an 800 x 1280 panel) read as the screen's, laying it out at more than twice its density.
/// Owner: adapter
#[test]
fn a_placeholder_image_size_gives_way_to_the_screen_size() {
    assert_eq!(
        density("valve-7in-800x1280-placeholder.edid", (800, 1280)),
        Some(213)
    );
    assert_eq!(
        density("vizta-10.1in-1024x600-wrong-image-size.edid", (1024, 600)),
        density("vizta-10.1in-1024x600.edid", (1024, 600)),
    );
    for (name, pixels) in [
        ("sunplus-tv-1920x540.edid", (1920, 540)),
        ("waveshare-portrait-1080x1920.edid", (1080, 1920)),
    ] {
        assert_eq!(density(name, pixels), None, "{name}");
    }
}

/// Invariant: an EDID's density is used only when the framebuffer is at the screen's native mode.
/// Regression: a screen the firmware drove at another mode laid out at the density of pixels it is not showing.
/// Owner: adapter
#[test]
fn a_framebuffer_at_another_mode_keeps_the_default() {
    assert_eq!(density("cpt-7in-1280x800.edid", (1024, 600)), None);
    assert_eq!(density("cpt-7in-1280x800.edid", (800, 1280)), None);
}

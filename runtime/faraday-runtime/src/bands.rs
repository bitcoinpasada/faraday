//! A frame's passes over its pixels in bands of rows across the cores (05 §2.5 step 4,
//! `docs/DRAW-COST.md` §6).
//!
//! A kept frame shown over the frame drawn, a step's card fading and a pane's glide read and
//! write each pixel alone; the canvas splits their rows into bands and runs them here, the first
//! on the root's thread and the others on threads started for the pass and joined before it ends
//! (`std::thread::scope`, since a band borrows the frame's rows). A frame of a product that asks
//! for it ([`crate::Root::BANDS_ON_ARM`], the device app) is recorded as a call list and painted
//! in bands the same way on an ARM target (the Pi); elsewhere it is painted as it is drawn, as
//! measured on a PC before the frame was made cheaper, to be measured again
//! (`docs/DRAW-COST.md` §6). A band panicking is the frame panicking: every band is joined
//! first, then the panic goes on.

use faraday_draw::canvas::{Band, RowBand};

/// The most bands a frame is painted in.
const MOST: usize = 4;

/// The fewest rows of a band: below it a thread costs more than it saves.
const ROWS: usize = 64;

/// The target is ARM: the Pi's.
pub(crate) const ARM: bool = cfg!(any(target_arch = "arm", target_arch = "aarch64"));

/// Whether a whole frame is recorded and painted in bands of rows: the product asks for it on
/// ARM (`asks`), the target is ARM (`arm`) and the machine gives more than one band.
pub(crate) fn records(asks: bool, arm: bool, bands: usize) -> bool {
    asks && arm && bands > 1
}

/// The bands the machine's cores allow, at most [`MOST`]; 1 on one core.
pub(crate) fn for_machine() -> usize {
    std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(MOST)
}

/// How many of `most` bands a canvas of `rows` visible rows is painted in: each at least
/// [`ROWS`] rows, and 1 at the least.
pub(crate) fn for_rows(most: usize, rows: i32) -> usize {
    most.min(usize::try_from(rows).unwrap_or(0) / ROWS).max(1)
}

/// The fewest pixels of a band a frame is compared in, as the kit's blends in bands.
const PIXELS: usize = 256 * 1024;

/// How many of `most` bands a frame `width` by `rows` is compared in: each at least [`ROWS`]
/// rows and [`PIXELS`] pixels, and 1 at the least.
pub(crate) fn for_pixels(most: usize, width: u16, rows: u16) -> usize {
    let pixels = usize::from(width) * usize::from(rows);
    for_rows(most, i32::from(rows)).min(pixels / PIXELS).max(1)
}

/// Paints the bands, the first on this thread and the others on threads joined before it
/// returns.
pub(crate) fn paint(bands: &mut [Band<'_>]) {
    let Some((mine, others)) = bands.split_first_mut() else {
        return;
    };
    if others.is_empty() {
        mine.paint();
        return;
    }
    std::thread::scope(|s| {
        for band in others {
            s.spawn(|| band.paint());
        }
        mine.paint();
    });
}

/// Runs a pass over the pixels in its bands, the first on this thread and the others on threads
/// joined before it returns.
pub(crate) fn rows(bands: &mut [RowBand<'_>]) {
    let Some((mine, others)) = bands.split_first_mut() else {
        return;
    };
    std::thread::scope(|s| {
        for band in others {
            s.spawn(|| band.run());
        }
        mine.run();
    });
}

#[cfg(test)]
mod tests {
    use super::records;

    /// Invariant: A frame is recorded and painted in bands only for a product that asks for it on ARM, on an ARM target, with more than one core; anywhere else it is painted as it is drawn.
    /// Regression: The device app on the Pi painted every frame on one core while three stood idle (main painted it in bands: 13.1 to 9.5 ms a frame on a Pi 3B+), or the desktop recorded frames it paints faster as drawn.
    /// Owner: runtime
    #[test]
    fn a_frame_is_recorded_in_bands_only_for_the_device_app_on_arm_with_cores_to_spare() {
        assert!(records(true, true, 4), "the device app on the Pi");
        assert!(records(true, true, 2), "two cores");
        assert!(!records(true, true, 1), "one core");
        assert!(!records(true, false, 4), "the device app on a PC");
        assert!(!records(false, true, 4), "another product on ARM");
        assert!(!records(false, false, 4), "another product on a PC");
    }
}

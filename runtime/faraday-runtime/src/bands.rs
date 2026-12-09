//! A frame's passes over its pixels in bands of rows across the cores (05 §2.5 step 4,
//! `docs/DRAW-COST.md` §6).
//!
//! A kept frame shown over the frame drawn and a pane's glide read and write each pixel alone;
//! the canvas splits their rows into bands and runs them here, the first on the root's thread and
//! the others on threads started for the pass and joined before it ends (`std::thread::scope`,
//! since a band borrows the frame's rows). A call list recorded and painted in bands is painted
//! the same way; the runtime does not record one, since it measured slower (`docs/DRAW-COST.md`
//! §6). A band panicking is the frame panicking: every band is joined first, then the panic goes
//! on.

use faraday_draw::canvas::{Band, RowBand};

/// The most bands a frame is painted in.
const MOST: usize = 4;

/// The fewest rows of a band: below it a thread costs more than it saves.
const ROWS: usize = 64;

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

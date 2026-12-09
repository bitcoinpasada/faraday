//! The rows a frame changed (`docs/FRAMES.md` §1 step 4, spec 02 §5): the frame drawn is
//! compared with the one kept a row at a time, in bands of rows across the cores, and only the
//! rows that differ are copied into it. What the frames drawn since the shell last took one
//! changed is said to the shell as bands of whole rows, so the window converts and damages those
//! rows alone and the stick's panel takes those rows alone.

use core::ops::Range;

use faraday_port as port;

/// The most bands a changed list holds: past it, one band from the first changed row to the last.
const MOST: usize = 32;

/// Costs a pass over both frames' pixels, and a copy of the rows that differ. Copies each row of
/// `drawn` that differs from the same row of `kept` into `kept`, both `width` pixels wide and the
/// same length, in at most `bands` bands of rows (the first on this thread, the others on threads
/// joined before it returns). Gives the rows copied, as `(first, end)` runs, top to bottom.
pub(crate) fn copy_changed(
    kept: &mut [u8],
    drawn: &[u8],
    width: usize,
    bands: usize,
) -> Vec<(usize, usize)> {
    let stride = width * 4;
    if stride == 0 || kept.len() != drawn.len() {
        return Vec::new();
    }
    let rows = kept.len() / stride;
    let bands = bands.clamp(1, rows.max(1));
    let per = rows.div_ceil(bands).max(1) * stride;
    let mut runs: Vec<Vec<(usize, usize)>> = Vec::new();
    let parts: Vec<(usize, &mut [u8], &[u8])> = kept
        .chunks_mut(per)
        .zip(drawn.chunks(per))
        .enumerate()
        .map(|(i, (k, d))| (i * per / stride, k, d))
        .collect();
    if parts.len() <= 1 {
        for (top, k, d) in parts {
            runs.push(copy_band(k, d, stride, top));
        }
    } else {
        std::thread::scope(|s| {
            let mut parts = parts.into_iter();
            let mine = parts.next();
            let others: Vec<_> = parts
                .map(|(top, k, d)| s.spawn(move || copy_band(k, d, stride, top)))
                .collect();
            if let Some((top, k, d)) = mine {
                runs.push(copy_band(k, d, stride, top));
            }
            // A band panicking is the frame panicking: every band is joined first.
            let joined: Vec<_> = others.into_iter().map(|h| h.join()).collect();
            for j in joined {
                match j {
                    Ok(r) => runs.push(r),
                    Err(e) => std::panic::resume_unwind(e),
                }
            }
        });
    }
    let mut all: Vec<(usize, usize)> = Vec::new();
    for (first, end) in runs.into_iter().flatten() {
        match all.last_mut() {
            Some(last) if last.1 == first => last.1 = end,
            _ => all.push((first, end)),
        }
    }
    all
}

/// Costs a pass over the band's pixels. [`copy_changed`] for one band whose first row is `top`.
fn copy_band(kept: &mut [u8], drawn: &[u8], stride: usize, top: usize) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (i, (k, d)) in kept
        .chunks_exact_mut(stride)
        .zip(drawn.chunks_exact(stride))
        .enumerate()
    {
        if k != d {
            k.copy_from_slice(d);
            let y = top + i;
            match runs.last_mut() {
                Some(last) if last.1 == y => last.1 = y + 1,
                _ => runs.push((y, y + 1)),
            }
        }
    }
    runs
}

/// Costs a pass over the bytes compared. The rows `rows` of two frames `width` pixels wide whose
/// bytes `cols` differ, as `(first, end)` runs top to bottom, compared in at most `bands` bands
/// of rows (the first on this thread, the others on threads joined before it returns). None
/// where the frames are not the same length or the rows are not inside them.
pub(crate) fn differing(
    (a, b): (&[u8], &[u8]),
    width: usize,
    rows: Range<usize>,
    cols: Range<usize>,
    bands: usize,
) -> Vec<(usize, usize)> {
    let stride = width * 4;
    if stride == 0 || a.len() != b.len() || rows.end * stride > a.len() || cols.end > stride {
        return Vec::new();
    }
    let count = rows.len();
    let bands = bands.clamp(1, count.max(1));
    let per = count.div_ceil(bands).max(1);
    let band = |first: usize| {
        let end = (first + per).min(rows.end);
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for y in first..end {
            let at = y * stride;
            let span = at + cols.start..at + cols.end;
            if a[span.clone()] != b[span] {
                match runs.last_mut() {
                    Some(last) if last.1 == y => last.1 = y + 1,
                    _ => runs.push((y, y + 1)),
                }
            }
        }
        runs
    };
    let firsts: Vec<usize> = rows.clone().step_by(per).collect();
    let parts: Vec<Vec<(usize, usize)>> = if firsts.len() <= 1 {
        firsts.iter().map(|&f| band(f)).collect()
    } else {
        std::thread::scope(|s| {
            let others: Vec<_> = firsts[1..]
                .iter()
                .map(|&f| s.spawn(move || band(f)))
                .collect();
            let mut parts = vec![band(firsts[0])];
            // A band panicking is the frame panicking: every band is joined first.
            let joined: Vec<_> = others.into_iter().map(|h| h.join()).collect();
            for j in joined {
                match j {
                    Ok(r) => parts.push(r),
                    Err(e) => std::panic::resume_unwind(e),
                }
            }
            parts
        })
    };
    let mut all: Vec<(usize, usize)> = Vec::new();
    for (first, end) in parts.into_iter().flatten() {
        match all.last_mut() {
            Some(last) if last.1 == first => last.1 = end,
            _ => all.push((first, end)),
        }
    }
    all
}

/// Costs a pass over the rows `runs` of both frames, and a copy of those that differ.
/// [`copy_changed`] over the rows `runs` (`(first, end)`, top to bottom) alone: the rows a
/// fade's step wrote, each run in as many bands of `most` as its pixels allow. Gives the rows
/// copied.
pub(crate) fn copy_changed_in(
    kept: &mut [u8],
    drawn: &[u8],
    width: usize,
    runs: &[(usize, usize)],
    most: usize,
) -> Vec<(usize, usize)> {
    let stride = width * 4;
    let mut all = Vec::new();
    if stride == 0 || kept.len() != drawn.len() {
        return all;
    }
    for &(first, end) in runs {
        let end = end.min(kept.len() / stride);
        if first >= end {
            continue;
        }
        let span = first * stride..end * stride;
        let bands = crate::bands::for_pixels(
            most,
            u16::try_from(width).unwrap_or(u16::MAX),
            u16::try_from(end - first).unwrap_or(u16::MAX),
        );
        let copied = copy_changed(&mut kept[span.clone()], &drawn[span], width, bands);
        all.extend(copied.into_iter().map(|(a, b)| (a + first, b + first)));
    }
    all
}

/// Adds the rows `runs` (`(first, end)`, top to bottom) of a frame `width` pixels wide to
/// `changed`, the bands of whole rows said so far: bands that touch become one, and past
/// [`MOST`] bands they become one band from the first row to the last.
pub(crate) fn add_rows(changed: &mut Vec<port::frame::Rect>, runs: &[(usize, usize)], width: u16) {
    let mut all: Vec<(i32, i32)> = changed
        .iter()
        .map(|r| (r.y, r.y + r.h))
        .chain(
            runs.iter()
                .filter_map(|&(a, b)| Some((i32::try_from(a).ok()?, i32::try_from(b).ok()?))),
        )
        .filter(|(a, b)| b > a)
        .collect();
    all.sort_unstable();
    let mut merged: Vec<(i32, i32)> = Vec::new();
    for (a, b) in all {
        match merged.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    if merged.len() > MOST
        && let (Some(first), Some(last)) = (merged.first().copied(), merged.last().copied())
    {
        merged = vec![(first.0, last.1)];
    }
    changed.clear();
    changed.extend(merged.into_iter().map(|(a, b)| port::frame::Rect {
        x: 0,
        y: a,
        w: i32::from(width),
        h: b - a,
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: The rows a frame copies into the one kept are exactly the rows that differ, however the rows fall into bands, and the kept frame then equals the frame drawn.
    /// Regression: A row that changed at a band's edge is left out of the changed list, and the window keeps showing its old pixels.
    /// Owner: runtime
    #[test]
    fn the_rows_copied_are_the_rows_that_differ_in_any_bands() {
        let (w, h) = (5usize, 300usize);
        let old: Vec<u8> = (0..w * h * 4).map(|i| (i % 251) as u8).collect();
        let mut new = old.clone();
        let differ = [0usize, 1, 74, 75, 76, 149, 150, 225, 299];
        for &y in &differ {
            new[y * w * 4 + 3] ^= 0x55;
        }
        for bands in 1..=5 {
            let mut kept = old.clone();
            let runs = copy_changed(&mut kept, &new, w, bands);
            assert_eq!(kept, new, "{bands} bands");
            let rows: Vec<usize> = runs.iter().flat_map(|&(a, b)| a..b).collect();
            assert_eq!(rows, differ, "{bands} bands");
        }
    }
}

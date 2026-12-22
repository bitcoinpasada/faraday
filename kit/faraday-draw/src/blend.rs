//! A cross-fade's blend of two frames (`docs/MOTION.md` §3.5), in bands
//! of rows.
//!
//! [`Canvas::blend_noting_banded`] and [`Canvas::blend_within_banded`]
//! split the rows they blend into bands, each a `&mut [u8]` of the
//! canvas's rows of its own with the same rows of the two frames, and
//! hand them to a caller that blends them side by side (threads, or one
//! after the other), as a recorded frame is painted in bands
//! (`docs/FRAMES.md` §4). A band reads the two frames and writes its own
//! rows and the spans of its own rows, nothing else, so it is `Send`.
//! Each pixel is blended from the same pixel of the two frames alone, so
//! the bytes are the same for any count of bands.

use alloc::vec;
use alloc::vec::Vec;
use core::ops::Range;

use faraday_crypto::work::Work;

use super::{Canvas, lerp};
use crate::geom::Rect;
use crate::skia::ToSkia;
use faraday_tokens::palette::Color;

/// One band of rows of a fade's blend: the canvas's rows it writes, the
/// same rows of the frame faded from and the frame faded to, and what it
/// blends there.
pub struct BlendBand<'a> {
    now: &'a mut [u8],
    was: &'a [u8],
    will: &'a [u8],
    /// The canvas row of the band's first row.
    top: usize,
    /// A row's bytes.
    stride: usize,
    /// Of 256, how far from `was` to `will`.
    t: u16,
    what: What<'a>,
}

/// One band of rows of a pass that reads and writes each pixel alone (a kept frame shown over
/// the frame drawn, a pane's glide): the canvas's rows it writes, its first row, and the pass.
pub struct RowBand<'a> {
    /// The band's runs of rows, each with the canvas row of its first.
    rows: Vec<(&'a mut [u8], usize)>,
    work: &'a (dyn Fn(&mut [u8], usize) + Sync),
}

impl RowBand<'_> {
    /// Runs the pass over the band's rows.
    pub fn run(&mut self) {
        for (rows, top) in &mut self.rows {
            (self.work)(rows, *top);
        }
    }
}

/// The fewest pixels a band of a pass over the pixels is given: under it a
/// thread costs more than it saves.
const ROW_BAND_PIXELS: usize = 256 * 1024;

/// What a band blends.
enum What<'a> {
    /// Every pixel; for each of its rows, the span inside a ring `ring`
    /// pixels wide round a canvas of `rows` rows where the two frames
    /// differ.
    Noting {
        ring: usize,
        rows: usize,
        spans: &'a mut [Option<(usize, usize)>],
    },
    /// The pixels of these rectangles, each inside the canvas, alone;
    /// where the two frames agree the pixel is written too only when
    /// the flag is set.
    Within(&'a [Rect], bool),
}

/// Blends the bands one after the other, on this thread.
fn each(bands: &mut [BlendBand<'_>]) {
    for band in bands {
        band.blend();
    }
}

/// One band of [`split`]: its first row, its canvas rows, and the same
/// rows of the two frames.
type Part<'a> = (usize, &'a mut [u8], &'a [u8], &'a [u8]);

/// `rows` of the canvas's pixels and of the two frames, split into `n`
/// bands of about as many rows each, as (first row, canvas rows, rows of
/// `was`, rows of `will`).
fn split<'a>(
    data: &'a mut [u8],
    was: &'a [u8],
    will: &'a [u8],
    stride: usize,
    rows: Range<usize>,
    n: usize,
) -> Vec<Part<'a>> {
    let count = rows.len();
    let n = n.clamp(1, count.max(1));
    let mut rest = &mut data[rows.start * stride..rows.end * stride];
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let a = rows.start + i * count / n;
        let b = rows.start + (i + 1) * count / n;
        let (mine, tail) = core::mem::take(&mut rest).split_at_mut((b - a) * stride);
        rest = tail;
        let at = a * stride..b * stride;
        out.push((a, mine, &was[at.clone()], &will[at]));
    }
    out
}

impl Canvas {
    /// Runs `work` over the canvas's `rows`, split into the bands
    /// [`Canvas::set_bands`] names, at most one for each 256 Ki pixels, each
    /// given its rows (from their first byte) and the canvas row of the first.
    /// The pass reads and writes each pixel alone, so any split gives the same
    /// bytes.
    pub(super) fn over_rows(
        &mut self,
        rows: Range<usize>,
        work: &(dyn Fn(&mut [u8], usize) + Sync),
    ) {
        self.over_runs(&[(rows.start, rows.end)], work);
    }

    /// [`Canvas::over_rows`] over `runs` of rows (`(first, end)`, top to bottom, apart), their
    /// rows shared out among the bands as one: a band may hold the end of one run and the start
    /// of the next.
    pub(super) fn over_runs(
        &mut self,
        runs: &[(usize, usize)],
        work: &(dyn Fn(&mut [u8], usize) + Sync),
    ) {
        let stride = self.pixmap.width() as usize * 4;
        let count: usize = runs.iter().map(|&(a, b)| b.saturating_sub(a)).sum();
        if count == 0 {
            return;
        }
        #[cfg(feature = "test-support")]
        if self.unpainted {
            return;
        }
        let pixels = count * self.pixmap.width() as usize;
        let (most, run) = (self.bands.0, self.bands.2);
        let n = most.min(pixels / ROW_BAND_PIXELS).clamp(1, count);
        self.painted_in = self.painted_in.max(n);
        let mut rest = self.pixmap.data_mut();
        // The canvas row `rest` starts at.
        let mut at = 0;
        let mut bands: Vec<RowBand<'_>> = (0..n)
            .map(|_| RowBand {
                rows: Vec::new(),
                work,
            })
            .collect();
        // Rows given out so far, over all the runs.
        let mut given = 0;
        for &(first, end) in runs {
            if first >= end || first < at {
                continue;
            }
            let tail = core::mem::take(&mut rest)
                .split_at_mut((first - at) * stride)
                .1;
            rest = tail;
            at = first;
            while at < end {
                // The band the next row falls in, and the rows left to it.
                let i = (0..n)
                    .find(|&i| given < (i + 1) * count / n)
                    .unwrap_or(n - 1);
                let left = (i + 1) * count / n - given;
                let take = left.min(end - at).max(1);
                let (mine, tail) = core::mem::take(&mut rest).split_at_mut(take * stride);
                rest = tail;
                bands[i].rows.push((mine, at));
                at += take;
                given += take;
            }
        }
        if n == 1 {
            for band in &mut bands {
                band.run();
            }
            return;
        }
        run(&mut bands);
    }

    /// Shows `t` (0 to 1) of the way from `before` to `after`, two
    /// [`Canvas::snapshot`]s of this canvas, without drawing either
    /// again: a step of a cross-fade whose new frame is kept aside
    /// ([`Canvas::swap_pixels`]). Every pixel is written; snapshots of
    /// another size leave the canvas as it is.
    pub fn blend_between(&mut self, before: &[u8], after: &[u8], t: f32) {
        let mut bands = Vec::new();
        self.blend_noting(before, after, t, 0, &mut bands);
    }

    /// Costs a pass over the whole canvas. [`Canvas::blend_between`],
    /// which also sets `bands` to rectangles that hold every pixel where
    /// `before` and `after` differ, but for a ring `inset` pixels wide
    /// round the canvas's edge, which whoever holds the canvas draws over
    /// every frame and is never noted: for the fade's later steps to blend
    /// those alone ([`Canvas::blend_within`]). Differences are found 16
    /// pixels at a time from the ring's inner edge, so a band may hold a
    /// few pixels that agree; rows next to each other whose differences
    /// span about the same columns share a band.
    pub fn blend_noting(
        &mut self,
        before: &[u8],
        after: &[u8],
        t: f32,
        inset: i32,
        bands: &mut Vec<Rect>,
    ) {
        self.blend_noting_banded(before, after, (t, inset), bands, 1, &mut each);
    }

    /// Costs a pass over the whole canvas, in `n` bands of rows.
    /// [`Canvas::blend_noting`] with `t` and `inset` as `how`: `run` is
    /// given the bands, each ready to [`BlendBand::blend`], and must blend
    /// them all (on any threads, in any order) before it returns.
    pub fn blend_noting_banded(
        &mut self,
        before: &[u8],
        after: &[u8],
        how: (f32, i32),
        bands: &mut Vec<Rect>,
        n: usize,
        run: &mut dyn FnMut(&mut [BlendBand<'_>]),
    ) {
        let (t, inset) = how;
        self.sync();
        (self.counter)(Work::FullCanvas);
        bands.clear();
        let len = self.visible().len();
        if before.len() != len || after.len() != len {
            return;
        }
        // Each channel of a premultiplied pixel on its own, in 16 bits:
        // 255 x 256 fits, and a loop over bytes is one the compiler runs
        // many lanes at a time. A frosted page under a sheet differs
        // from the page before it everywhere, so most pixels of such a
        // fade are blended.
        let t = (t.clamp(0.0, 1.0) * 256.0) as u16;
        self.damaged(self.bounds());
        let (w, h) = (self.pixmap.width() as usize, self.rows as usize);
        let ring = usize::try_from(inset.max(0))
            .unwrap_or(0)
            .min(w / 2)
            .min(h / 2);
        let stride = w * 4;
        let mut spans = vec![None; h];
        {
            let mut left = spans.as_mut_slice();
            let data = self.pixmap.data_mut();
            let mut parts: Vec<BlendBand<'_>> = split(data, before, after, stride, 0..h, n)
                .into_iter()
                .map(|(top, now, was, will)| {
                    let (mine, tail) = core::mem::take(&mut left).split_at_mut(now.len() / stride);
                    left = tail;
                    BlendBand {
                        now,
                        was,
                        will,
                        top,
                        stride,
                        t,
                        what: What::Noting {
                            ring,
                            rows: h,
                            spans: mine,
                        },
                    }
                })
                .collect();
            run(&mut parts);
        }
        let mut gathered = Bands::default();
        for (y, span) in spans.into_iter().enumerate() {
            gathered.row(y, span);
        }
        gathered.into_rects(bands);
    }

    /// Costs a pass over the pixels of `bands`. The next step of a fade
    /// [`Canvas::blend_noting`] began: `t` of the way from `before` to
    /// `after` inside `bands`, the rectangles that call noted, the rest
    /// left as it is, where the two agree and the canvas already shows
    /// them (or the ring it left out, which is drawn over). Snapshots of
    /// another size leave the canvas as it is.
    pub fn blend_within(&mut self, before: &[u8], after: &[u8], t: f32, bands: &[Rect]) {
        self.blend_within_banded(before, after, t, bands, 1, &mut each);
    }

    /// Costs a pass over the pixels of `bands`, in `n` bands of the rows
    /// they span. [`Canvas::blend_within`]: `run` is given the bands of
    /// rows, each ready to [`BlendBand::blend`], and must blend them all
    /// (on any threads, in any order) before it returns.
    pub fn blend_within_banded(
        &mut self,
        before: &[u8],
        after: &[u8],
        t: f32,
        bands: &[Rect],
        n: usize,
        run: &mut dyn FnMut(&mut [BlendBand<'_>]),
    ) {
        self.within_banded(before, after, t, (bands, false), n, run);
    }

    /// Costs a pass over the pixels of `rects`, in `n` bands of the rows
    /// they span. [`Canvas::blend_within_banded`], but every pixel of
    /// `rects` is written, where the two frames agree too, whatever the
    /// canvas showed there: for a step of a fade whose canvas does not
    /// already show the frames' common pixels (a fade through, whose
    /// middle moves between two frames).
    pub fn blend_all_within_banded(
        &mut self,
        before: &[u8],
        after: &[u8],
        t: f32,
        rects: &[Rect],
        n: usize,
        run: &mut dyn FnMut(&mut [BlendBand<'_>]),
    ) {
        self.within_banded(before, after, t, (rects, true), n, run);
    }

    /// [`Canvas::blend_within_banded`] with `agreeing` set in `to`'s
    /// second field as [`Canvas::blend_all_within_banded`] has it.
    fn within_banded(
        &mut self,
        before: &[u8],
        after: &[u8],
        t: f32,
        to: (&[Rect], bool),
        n: usize,
        run: &mut dyn FnMut(&mut [BlendBand<'_>]),
    ) {
        let (bands, agreeing) = to;
        self.sync();
        (self.counter)(Work::FullCanvas);
        let len = self.visible().len();
        if before.len() != len || after.len() != len {
            return;
        }
        let t = (t.clamp(0.0, 1.0) * 256.0) as u16;
        let bounds = self.bounds();
        let mut rows: Option<(i32, i32)> = None;
        for band in bands {
            let b = band.intersect(&bounds);
            if b.is_empty() {
                continue;
            }
            self.damaged(b);
            rows = Some(rows.map_or((b.y, b.bottom()), |(a, z)| (a.min(b.y), z.max(b.bottom()))));
        }
        let Some((a, z)) = rows else {
            return;
        };
        let stride = self.pixmap.width() as usize * 4;
        let data = self.pixmap.data_mut();
        let rows = a as usize..z as usize;
        let mut parts: Vec<BlendBand<'_>> = split(data, before, after, stride, rows, n)
            .into_iter()
            .map(|(top, now, was, will)| BlendBand {
                now,
                was,
                will,
                top,
                stride,
                t,
                what: What::Within(bands, agreeing),
            })
            .collect();
        run(&mut parts);
    }
}

impl Canvas {
    /// Costs a pass over the pixels of `to`. Draws a pane that moves from
    /// one place to another: inside `to`, every pixel is the old frame's
    /// pixel of the pane `from.0` moved by the same offset as `to` is from
    /// it, `t` of 256's worth faded into the new frame's pixel of the pane
    /// `from.1` moved the same way; where the moved pane does not reach,
    /// `fill`. No scaling. Frames of another size leave the canvas as it
    /// is.
    pub fn blend_shifted(
        &mut self,
        frames: (&[u8], &[u8]),
        from: (Rect, Rect),
        to: Rect,
        t: f32,
        fill: [u8; 4],
    ) {
        self.sync();
        (self.counter)(Work::FullCanvas);
        let len = self.visible().len();
        if frames.0.len() != len || frames.1.len() != len {
            return;
        }
        let drawn = to.intersect(&self.bounds());
        if drawn.is_empty() {
            return;
        }
        self.damaged(drawn);
        let t = (t.clamp(0.0, 1.0) * 256.0) as u32;
        let width = self.pixmap.width() as i32;
        let height = self.rows as i32;
        let fill = u32::from_le_bytes(fill);
        let wanted = drawn;
        let seen = |frame: &[u8], pane: Rect, shift: (i32, i32), x: i32, y: i32| -> u32 {
            let (sx, sy) = (x - shift.0, y - shift.1);
            if sx < 0 || sy < 0 || sx >= width || sy >= height || !pane.contains(sx, sy) {
                return fill;
            }
            let i = (sy as usize * width as usize + sx as usize) * 4;
            u32::from_le_bytes([frame[i], frame[i + 1], frame[i + 2], frame[i + 3]])
        };
        let (go, come) = (
            (to.x - from.0.x, to.y - from.0.y),
            (to.x - from.1.x, to.y - from.1.y),
        );
        let stride = width as usize * 4;
        let work = |data: &mut [u8], top: usize| {
            for (k, row) in data.chunks_exact_mut(stride).enumerate() {
                let y = (top + k) as i32;
                for x in wanted.x..wanted.right() {
                    let was = seen(frames.0, from.0, go, x, y);
                    let will = seen(frames.1, from.1, come, x, y);
                    let i = x as usize * 4;
                    row[i..i + 4].copy_from_slice(&lerp(was, will, t).to_le_bytes());
                }
            }
        };
        self.over_rows(wanted.y as usize..wanted.bottom() as usize, &work);
    }
}

/// How a kept frame shows over the frame just drawn, inside a rectangle: a change of page or of
/// sheets, or a step's fade through (04 §8.3).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kept {
    /// The kept frame blended into what was drawn, this share (0 to 1) of the way.
    Blend(f32),
    /// The kept frame, this share (0 to 1) of the way from the surface towards it: going out.
    Out(f32),
    /// What was drawn, this share (0 to 1) of the way from the surface towards it: coming in.
    In(f32),
}

impl Canvas {
    /// Costs a pass over the pixels of `rect`. Shows the kept frame `kept` (a
    /// [`Canvas::snapshot`] of a frame of this size) over what was drawn inside `rect` as `how`
    /// says, `surface` being the page's surface a fade through goes through. A pixel the same in
    /// both frames is left as it is: what the two frames share is never touched. Frames of
    /// another size leave the canvas as it is.
    pub fn show_kept(&mut self, rect: Rect, kept: &[u8], surface: Color, how: Kept) {
        self.sync();
        (self.counter)(Work::FullCanvas);
        let r = rect.intersect(&self.bounds());
        if r.is_empty() || kept.len() != self.visible().len() {
            return;
        }
        self.damaged(r);
        let bg = premultiplied(surface);
        let stride = self.pixmap.width() as usize * 4;
        let n = r.w as usize * 4;
        let x = r.x as usize * 4;
        let work = |data: &mut [u8], top: usize| {
            for (i, row) in data.chunks_exact_mut(stride).enumerate() {
                let at = (top + i) * stride + x;
                let now = row[x..x + n].chunks_exact_mut(4);
                for (px, was) in now.zip(kept[at..at + n].chunks_exact(4)) {
                    if px == was {
                        continue;
                    }
                    let shown = shown(how, bg, word(was), word(px));
                    px.copy_from_slice(&shown.to_le_bytes());
                }
            }
        };
        self.over_rows(r.y as usize..r.bottom() as usize, &work);
    }

    /// Costs a pass over the pixels of `rect` in `rows`. [`Canvas::show_kept`] of `kept` over
    /// `drawn`, a [`Canvas::snapshot`] of the frame as it was drawn, whatever the canvas holds
    /// now: each pixel of `rect` in `rows` (`(first, end)` runs, top to bottom) is written, as
    /// drawn where the two frames agree. The same bytes as [`Canvas::show_kept`] over that frame
    /// where `rows` hold every row of `rect` in which the two differ: a fade's step that draws
    /// nothing. Frames of another size leave the canvas as it is.
    pub fn show_kept_between(
        &mut self,
        (rect, rows): (Rect, &[(usize, usize)]),
        (kept, drawn): (&[u8], &[u8]),
        surface: Color,
        how: Kept,
    ) {
        self.sync();
        (self.counter)(Work::FullCanvas);
        let len = self.visible().len();
        let r = rect.intersect(&self.bounds());
        if r.is_empty() || kept.len() != len || drawn.len() != len {
            return;
        }
        let bg = premultiplied(surface);
        let stride = self.pixmap.width() as usize * 4;
        let n = r.w as usize * 4;
        let x = r.x as usize * 4;
        let work = |data: &mut [u8], top: usize| {
            for (i, row) in data.chunks_exact_mut(stride).enumerate() {
                let at = (top + i) * stride + x;
                let now = row[x..x + n].chunks_exact_mut(4);
                let from = kept[at..at + n].chunks_exact(4);
                for ((px, was), new) in now.zip(from).zip(drawn[at..at + n].chunks_exact(4)) {
                    if was == new {
                        px.copy_from_slice(new);
                    } else {
                        px.copy_from_slice(&shown(how, bg, word(was), word(new)).to_le_bytes());
                    }
                }
            }
        };
        let (top, bottom) = (r.y as usize, r.bottom() as usize);
        let runs: Vec<(usize, usize)> = rows
            .iter()
            .map(|&(first, end)| (first.max(top), end.min(bottom)))
            .filter(|(a, b)| a < b)
            .collect();
        if let (Some(&(a, _)), Some(&(_, b))) = (runs.first(), runs.last()) {
            self.damaged(Rect::new(r.x, a as i32, r.w, (b - a) as i32));
        }
        self.over_runs(&runs, &work);
    }

    /// Costs a copy of the pixels of `rect`. Puts the pixels of `rect` back as `frame`, a
    /// [`Canvas::snapshot`] of a frame of this size, has them. A `frame` of another size leaves
    /// the canvas as it is.
    pub fn put_back(&mut self, rect: Rect, frame: &[u8]) {
        self.sync();
        let r = rect.intersect(&self.bounds());
        if r.is_empty() || frame.len() != self.visible().len() {
            return;
        }
        self.damaged(r);
        let stride = self.pixmap.width() as usize * 4;
        let n = r.w as usize * 4;
        let x = r.x as usize * 4;
        let work = |data: &mut [u8], top: usize| {
            for (i, row) in data.chunks_exact_mut(stride).enumerate() {
                let at = (top + i) * stride + x;
                row[x..x + n].copy_from_slice(&frame[at..at + n]);
            }
        };
        self.over_rows(r.y as usize..r.bottom() as usize, &work);
    }
}

/// A pixel's four bytes as one word.
fn word(px: &[u8]) -> u32 {
    u32::from_le_bytes([px[0], px[1], px[2], px[3]])
}

/// The surface's colour, premultiplied, as one word.
fn premultiplied(surface: Color) -> u32 {
    let c = surface.to_skia().premultiply().to_color_u8();
    u32::from_le_bytes([c.red(), c.green(), c.blue(), c.alpha()])
}

/// What a pixel that differs between the kept frame (`was`) and the frame drawn shows, as `how`
/// says, `bg` being the surface a fade through goes through.
fn shown(how: Kept, bg: u32, was: u32, drawn: u32) -> u32 {
    let share = |t: f32| (t.clamp(0.0, 1.0) * 256.0) as u32;
    match how {
        Kept::Blend(t) => lerp(was, drawn, share(t)),
        Kept::Out(t) => lerp(bg, was, share(t)),
        Kept::In(t) => lerp(bg, drawn, share(t)),
    }
}

impl BlendBand<'_> {
    /// Costs a pass over the band's pixels to blend. Blends the band's
    /// rows.
    pub fn blend(&mut self) {
        let (stride, t, top) = (self.stride, self.t, self.top);
        let rows = self.now.len() / stride.max(1);
        match &mut self.what {
            What::Noting {
                ring,
                rows: h,
                spans,
            } => {
                let (ring, h) = (*ring, *h);
                let lines = self
                    .now
                    .chunks_mut(stride)
                    .zip(self.was.chunks(stride))
                    .zip(self.will.chunks(stride))
                    .zip(spans.iter_mut())
                    .enumerate();
                for (i, (((now, was), will), span)) in lines {
                    let y = top + i;
                    if y < ring || y >= h - ring {
                        blend_runs(now, was, will, t, true);
                        continue;
                    }
                    let (l, r) = (ring * 4, stride - ring * 4);
                    blend_runs(&mut now[..l], &was[..l], &will[..l], t, true);
                    blend_runs(&mut now[r..], &was[r..], &will[r..], t, true);
                    let s = blend_runs(&mut now[l..r], &was[l..r], &will[l..r], t, true);
                    *span = s.map(|(a, b)| (a + ring, b + ring));
                }
            }
            What::Within(rects, agreeing) => {
                let agreeing = *agreeing;
                let (y0, y1) = (top as i32, (top + rows) as i32);
                for b in rects.iter() {
                    let (from, to) = (b.y.max(y0).max(0), b.bottom().min(y1));
                    let (x0, x1) = (b.x.max(0) as usize, b.right().max(0) as usize);
                    let x1 = x1.min(stride / 4);
                    if from >= to || x0 >= x1 {
                        continue;
                    }
                    for y in from..to {
                        let at = (y as usize - top) * stride + x0 * 4;
                        let end = at + (x1 - x0) * 4;
                        blend_runs(
                            &mut self.now[at..end],
                            &self.was[at..end],
                            &self.will[at..end],
                            t,
                            agreeing,
                        );
                    }
                }
            }
        }
    }
}

/// Bytes a fade compares at a time, 16 pixels: where the two frames
/// agree over a run, the new one is copied, most of a change of screen
/// (the sidebar, the page's ground).
const RUN: usize = 4 * 16;

/// Costs a pass over the pixels. `now` set `t` (of 256) of the way from
/// `was` to `will`, three runs of the same pixels, [`RUN`] bytes at a
/// time; returns the first pixel and the end of the runs where `was` and
/// `will` differ, if any do. Where they agree `will` is copied only with
/// `agreeing`: a later step's canvas already shows it there.
fn blend_runs(
    now: &mut [u8],
    was: &[u8],
    will: &[u8],
    t: u16,
    agreeing: bool,
) -> Option<(usize, usize)> {
    let u = 256 - t;
    let mut span: Option<(usize, usize)> = None;
    let runs = now
        .chunks_mut(RUN)
        .zip(was.chunks(RUN))
        .zip(will.chunks(RUN))
        .enumerate();
    for (i, ((now, was), will)) in runs {
        if was == will {
            if agreeing {
                now.copy_from_slice(will);
            }
            continue;
        }
        let px = (i * RUN / 4, (i * RUN + will.len()) / 4);
        span = Some(span.map_or(px, |(a, _)| (a, px.1)));
        if t == 256 {
            now.copy_from_slice(will);
            continue;
        }
        for ((now, &w), &n) in now.iter_mut().zip(was).zip(will) {
            *now = ((u16::from(w) * u + u16::from(n) * t) >> 8) as u8;
        }
    }
    span
}

/// The bands [`Canvas::blend_noting`] gathers a row at a time, as columns
/// `[x0, x1)` and rows `[y0, y1)`.
#[derive(Default)]
struct Bands(Vec<(usize, usize, usize, usize)>);

impl Bands {
    /// At most this many bands: past it, bands next to each other are
    /// joined two by two.
    const MOST: usize = 256;
    /// A row joins the band above it when each edge of its columns is
    /// within this many pixels of the band's.
    const SLACK: usize = 64;

    /// Row `y` differs over the columns of `span`, or nowhere.
    fn row(&mut self, y: usize, span: Option<(usize, usize)>) {
        let Some((a, b)) = span else {
            return;
        };
        if let Some(last) = self.0.last_mut()
            && last.3 == y
            && a.abs_diff(last.0) <= Self::SLACK
            && b.abs_diff(last.1) <= Self::SLACK
        {
            *last = (last.0.min(a), last.1.max(b), last.2, y + 1);
            return;
        }
        self.0.push((a, b, y, y + 1));
    }

    /// The bands as rectangles into `out`.
    fn into_rects(mut self, out: &mut Vec<Rect>) {
        while self.0.len() > Self::MOST {
            self.0 = self
                .0
                .chunks(2)
                .map(|p| {
                    p.iter().skip(1).fold(p[0], |a, b| {
                        (a.0.min(b.0), a.1.max(b.1), a.2.min(b.2), a.3.max(b.3))
                    })
                })
                .collect();
        }
        out.extend(self.0.into_iter().map(|(x0, x1, y0, y1)| {
            Rect::new(x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32)
        }));
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use faraday_port::values::{Display, Orientation};

    use super::Kept;
    use crate::geom::Rect;
    use crate::{Canvas, Color};

    fn canvas() -> Canvas {
        Canvas::new(&Display {
            width: 64,
            height: 32,
            dpi: 160,
            orientation: Orientation::Portrait,
            rotation_offered: None,
            external: false,
            preview: None,
        })
    }

    fn pixel(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
        let i = (y * 64 + x) * 4;
        [frame[i], frame[i + 1], frame[i + 2], frame[i + 3]]
    }

    /// A kept frame with a red bar over columns 0 to 32 and the frame drawn since, with a green
    /// bar over columns 16 to 48: they agree over columns 48 to 64 alone.
    fn two_frames(c: &mut Canvas) -> (Vec<u8>, Vec<u8>) {
        c.clear(Color::rgb(10, 20, 30));
        c.fill_rect(Rect::new(0, 0, 32, 32), Color::rgb(200, 0, 0));
        let kept = c.snapshot();
        c.clear(Color::rgb(10, 20, 30));
        c.fill_rect(Rect::new(16, 0, 32, 32), Color::rgb(0, 200, 0));
        (kept, c.snapshot())
    }

    const SURFACE: Color = Color::rgb(100, 100, 100);

    /// Invariant: A kept frame shown over the frame drawn leaves untouched what the two share and what lies outside its rectangle, and at the ends of its share shows the kept frame, the surface or the frame drawn as its mode says.
    /// Regression: A pixel the two frames share is blended with the surface or the other frame, so a page's unchanged part flickers through a fade, or a mode runs from the wrong end.
    /// Owner: kit
    #[test]
    fn a_kept_frame_shown_leaves_what_the_frames_share_and_runs_between_its_ends() {
        let mut c = canvas();
        let (kept, drawn) = two_frames(&mut c);
        let red = [200, 0, 0, 255];
        let green = [0, 200, 0, 255];
        let surface = [100, 100, 100, 255];
        // Column 20 differs (red kept, green drawn); column 60 is shared; column 2 differs
        // and is outside the rectangle below.
        let ends = [
            (Kept::Blend(0.0), red),
            (Kept::Blend(1.0), green),
            (Kept::Out(1.0), red),
            (Kept::Out(0.0), surface),
            (Kept::In(0.0), surface),
            (Kept::In(1.0), green),
        ];
        for (how, want) in ends {
            c.restore(&drawn);
            c.show_kept(Rect::new(8, 0, 56, 32), &kept, SURFACE, how);
            let shown = c.snapshot();
            assert_eq!(pixel(&shown, 20, 5), want, "{how:?}");
            assert_eq!(
                pixel(&shown, 60, 5),
                pixel(&drawn, 60, 5),
                "shared, {how:?}"
            );
            assert_eq!(pixel(&shown, 2, 5), pixel(&drawn, 2, 5), "outside, {how:?}");
        }
    }

    /// Invariant: A step of a fade that is told which rows differ shows the same frame as the whole rectangle shown, and leaves the other rows as the canvas holds them.
    /// Regression: The rows run is cut at the wrong end or merged across a gap, so a row that differs is not faded or a row between two runs is overwritten.
    /// Owner: kit
    #[test]
    fn a_fade_step_over_the_rows_that_differ_shows_what_the_whole_rectangle_shows() {
        let mut c = canvas();
        let (kept, drawn) = two_frames(&mut c);
        let rect = Rect::new(4, 0, 58, 32);
        let how = Kept::Blend(0.5);
        c.restore(&drawn);
        c.show_kept(rect, &kept, SURFACE, how);
        let whole = c.snapshot();
        // Every row: the same frame.
        c.restore(&drawn);
        c.show_kept_between((rect, &[(0, 32)]), (&kept, &drawn), SURFACE, how);
        assert!(c.snapshot() == whole);
        // Two runs with a gap: the rows of the runs are faded, the rest stay as the canvas holds.
        // The canvas holds a third frame here, so a row the call writes is told from one it skips.
        c.clear(Color::rgb(77, 77, 77));
        let held = c.snapshot();
        c.show_kept_between((rect, &[(3, 6), (20, 22)]), (&kept, &drawn), SURFACE, how);
        let shown = c.snapshot();
        for y in 0..32usize {
            let run = (3..6).contains(&y) || (20..22).contains(&y);
            for x in 0..64usize {
                let want = if run && (4..62).contains(&x) {
                    pixel(&whole, x, y)
                } else {
                    pixel(&held, x, y)
                };
                assert_eq!(pixel(&shown, x, y), want, "at ({x}, {y})");
            }
        }
    }
}

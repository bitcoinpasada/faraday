//! The framebuffer: its geometry, and the conversion from the core's
//! premultiplied RGBA8888 frame to what the panel wants.
//!
//! Five formats are supported:
//!
//! - **RGB565**, 16 bits per pixel, little-endian, red in the top five
//!   bits. A framebuffer that is 16 bits (a DRM/KMS one that is not
//!   Faraday's Pi kernel) is written this way, as is the SeedSigner
//!   fork's `hardware/DPI28.py`.
//! - **BGR888** and **RGB888**, 24 bits per pixel, three bytes and no
//!   pad. A UEFI firmware that hands over a 24-bit mode is the reason
//!   these are here.
//! - **BGRA8888**, 32 bits per pixel, blue first, alpha forced opaque.
//!   This is what the legacy firmware framebuffer reports.
//! - **RGBA8888**, 32 bits per pixel, red first: the core's own bytes. The
//!   Pi's kernel is patched so that vc4's framebuffer is this
//!   (`faraday/image/boards/pi3/linux-patches/`, `docs/FRAMES.md` §5); it
//!   is taken for a 32-bit framebuffer whose sysfs `name` is `vc4drmfb`,
//!   and the presenter writes the frame to it with no conversion.
//!
//! Which one is in front of us is a runtime question, not a build-time
//! one, so it is read from sysfs at start-up along with the size and the
//! row stride. A padded stride is written row by row rather than skewing
//! the image, which the Python driver only warns about.
//!
//! **Which way round the three bytes of a 24-bit pixel go** is the one
//! thing a bit depth does not say. The kernel's `simplefb` format table
//! (`drivers/video/fbdev/simplefb.c`) has one 24-bit entry, `r8g8b8`,
//! with red at bit offset 16, green at 8 and blue at 0 — the same layout
//! as `x8r8g8b8` without the pad byte. Little-endian puts bit 0 in the
//! first byte, so blue is the byte at the lowest address and the memory
//! order is blue, green, red. That is the default here. A framebuffer
//! driver that publishes `red`, `green` and `blue` bitfields in sysfs is
//! believed instead of the default, so a machine whose firmware chose the
//! other order is drawn correctly rather than in false colour.
//!
//! The core's frame is premultiplied, so compositing it over a black
//! panel is the identity: the stored red, green and blue *are* the
//! colour. That is the same reasoning the desktop shell's blit uses.

use std::fs;
use std::path::Path;

/// The pixel format of a framebuffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// 16 bits: 5 red, 6 green, 5 blue, little-endian.
    Rgb565,
    /// 24 bits: blue, green, red, in that order in memory.
    Bgr888,
    /// 24 bits: red, green, blue, in that order in memory.
    Rgb888,
    /// 32 bits: blue, green, red, alpha.
    Bgra8888,
    /// 32 bits: red, green, blue, alpha (or a pad byte): the core's own
    /// frame, which needs no conversion.
    Rgba8888,
}

impl Depth {
    /// Bytes one pixel occupies.
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            Depth::Rgb565 => 2,
            Depth::Bgr888 | Depth::Rgb888 => 3,
            Depth::Bgra8888 | Depth::Rgba8888 => 4,
        }
    }

    /// Bits one pixel occupies, which is what sysfs and `--depth` name it
    /// by.
    pub fn bits(self) -> u32 {
        self.bytes_per_pixel() as u32 * 8
    }

    /// The depth a `bits_per_pixel` value names, or `None` for one this
    /// shell cannot write.
    ///
    /// 24 is the byte order a firmware hands over unless it says
    /// otherwise; [`Geometry::from_sysfs`] is where a framebuffer that
    /// says otherwise is read.
    pub fn from_bits(bits: u32) -> Option<Depth> {
        match bits {
            16 => Some(Depth::Rgb565),
            24 => Some(Depth::Bgr888),
            32 => Some(Depth::Bgra8888),
            _ => None,
        }
    }
}

/// Everything the shell needs to know about the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    /// Visible width in pixels.
    pub width: u16,
    /// Visible height in pixels.
    pub height: u16,
    /// Pixel format.
    pub depth: Depth,
    /// Bytes from the start of one row to the start of the next. Equal to
    /// `width * bytes_per_pixel` on every framebuffer seen so far, but the
    /// kernel is free to pad.
    pub stride: usize,
}

impl Geometry {
    /// Bytes in one converted row, without the padding.
    pub fn row_bytes(self) -> usize {
        usize::from(self.width) * self.depth.bytes_per_pixel()
    }

    /// A centred window of `width` by `height` inside this screen, and the
    /// screen pixel its top-left corner is at. `None` when it is empty or
    /// does not fit. The window keeps the screen's stride.
    pub fn window(self, (width, height): (u16, u16)) -> Option<(Geometry, (u16, u16))> {
        if width == 0 || height == 0 || width > self.width || height > self.height {
            return None;
        }
        let at = ((self.width - width) / 2, (self.height - height) / 2);
        let inside = Geometry {
            width,
            height,
            ..self
        };
        Some((inside, at))
    }

    /// Reads `modes`, `virtual_size`, `bits_per_pixel` and `stride` from a sysfs
    /// framebuffer directory (`/sys/class/graphics/fb0`).
    ///
    /// Every field must be there and make sense; a framebuffer we cannot
    /// describe is one we will not write to, and the error says which
    /// field it was so that a person reading a boot report can act on it.
    pub fn from_sysfs(dir: &Path) -> Result<Geometry, String> {
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            // not shown: the stick shell's console, log and timing report; no screen shows it
            .unwrap_or("the framebuffer")
            .to_string();
        // `virtual_size` is the memory's size, not the screen's: efifb sets
        // its height to the memory length over the line length, often twice
        // the visible height. The visible size is a mode of `modes`.
        let size = read_numbers(&dir.join("virtual_size"))
            // not shown: the stick shell's console, log and timing report; no screen shows it
            .ok_or_else(|| format!("{name} does not say how many pixels it has"))?;
        let (vw, vh) = match (size.first(), size.get(1)) {
            (Some(&w), Some(&h)) => (w, h),
            // not shown: the stick shell's console, log and timing report; no screen shows it
            _ => return Err(format!("{name} does not say how many pixels it has")),
        };
        let (w, h) = visible_mode(dir, vw, vh)
            // not shown: the stick shell's console, log and timing report; no screen shows it
            .ok_or_else(|| format!("{name} does not say how many pixels it shows"))?;
        let bits = read_numbers(&dir.join("bits_per_pixel"))
            .and_then(|v| v.first().copied())
            .and_then(|b| u32::try_from(b).ok())
            // not shown: the stick shell's console, log and timing report; no screen shows it
            .ok_or_else(|| format!("{name} does not say how deep its pixels are"))?;
        let depth = Depth::from_bits(bits).ok_or_else(|| {
            // not shown: the stick shell's console, log and timing report; no screen shows it
            format!("{name} is {bits} bits per pixel, which this shell cannot write")
        })?;
        let depth = match depth {
            Depth::Bgr888 => three_byte_order(dir),
            Depth::Bgra8888 if is_vc4_fbdev(dir) => Depth::Rgba8888,
            other => other,
        };
        let (width, height) = match (u16::try_from(w), u16::try_from(h)) {
            (Ok(width), Ok(height)) if width != 0 && height != 0 => (width, height),
            _ => {
                return Err(format!(
                    // not shown: the stick shell's console, log and timing report; no screen shows it
                    "{name} is {w} by {h} pixels, which is not a screen"
                ));
            }
        };
        let packed = usize::from(width) * depth.bytes_per_pixel();
        // A framebuffer with no `stride` file is assumed packed.
        let stride = read_numbers(&dir.join("stride"))
            .and_then(|v| v.first().copied())
            .and_then(|s| usize::try_from(s).ok())
            .filter(|s| *s >= packed)
            .unwrap_or(packed);
        Ok(Geometry {
            width,
            height,
            depth,
            stride,
        })
    }
}

/// The visible size: of the modes in `modes` (lines such as
/// `U:1920x1080p-0`) those no wider or taller than the virtual size and as
/// wide as it, the tallest. `None` when there is none.
fn visible_mode(dir: &Path, vw: i64, vh: i64) -> Option<(i64, i64)> {
    let text = fs::read_to_string(dir.join("modes")).ok()?;
    text.lines()
        .filter_map(|line| {
            let size = line.split_once(':')?.1;
            let size = size
                .split(|c: char| !c.is_ascii_digit() && c != 'x')
                .next()?;
            let (w, h) = size.split_once('x')?;
            Some((w.parse::<i64>().ok()?, h.parse::<i64>().ok()?))
        })
        .filter(|&(w, h)| w == vw && h > 0 && h <= vh)
        .max_by_key(|&(_, h)| h)
}

/// Whether the framebuffer is the Pi's vc4 fbdev emulation, which
/// Faraday's kernel patch makes 32 bits with red first in memory. Its
/// `name` file reads `vc4drmfb`; any other name, or none, is a
/// framebuffer whose 32 bits are blue first.
fn is_vc4_fbdev(dir: &Path) -> bool {
    fs::read_to_string(dir.join("name")).is_ok_and(|n| n.trim() == "vc4drmfb")
}

/// Which way round the three bytes of a 24-bit pixel go.
///
/// A framebuffer driver may publish the bitfield of each channel as
/// `red`, `green` and `blue`, whose first number is the bit offset. The
/// channel at offset 0 is the byte at the lowest address, because every
/// target this runs on is little-endian. With no such files the answer is
/// `simplefb`'s `r8g8b8`: blue at offset 0, so blue first in memory.
fn three_byte_order(dir: &Path) -> Depth {
    let offset = |file: &str| {
        read_numbers(&dir.join(file))
            .and_then(|v| v.first().copied())
            .filter(|o| *o >= 0)
    };
    match (offset("red"), offset("blue")) {
        (Some(red), Some(blue)) if red < blue => Depth::Rgb888,
        _ => Depth::Bgr888,
    }
}

/// The comma-separated numbers on the first line of a sysfs file.
fn read_numbers(path: &Path) -> Option<Vec<i64>> {
    let text = fs::read_to_string(path).ok()?;
    let line = text.lines().next()?;
    let mut out = Vec::new();
    for token in line.split(',') {
        let token = token.trim();
        if !token.is_empty() {
            out.push(token.parse::<i64>().ok()?);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// One opaque pixel as RGB565, little-endian: `rrrrrggg gggbbbbb` stored
/// low byte first.
pub fn rgb565(r: u8, g: u8, b: u8) -> [u8; 2] {
    let packed = ((u16::from(r) & 0xf8) << 8) | ((u16::from(g) & 0xfc) << 3) | (u16::from(b) >> 3);
    packed.to_le_bytes()
}

/// One opaque pixel as BGR888: three bytes, blue at the lowest address,
/// which is what a firmware framebuffer in `r8g8b8` holds.
pub fn bgr888(r: u8, g: u8, b: u8) -> [u8; 3] {
    [b, g, r]
}

/// One opaque pixel as RGB888: three bytes, red at the lowest address.
pub fn rgb888(r: u8, g: u8, b: u8) -> [u8; 3] {
    [r, g, b]
}

/// One opaque pixel as BGRA8888: the byte order the Raspberry Pi's legacy
/// framebuffer wants.
pub fn bgra8888(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 0xff]
}

/// One opaque pixel as RGBA8888: the core's own bytes, alpha opaque.
pub fn rgba8888(r: u8, g: u8, b: u8) -> [u8; 4] {
    [r, g, b, 0xff]
}

/// Costs a pass over every pixel: converts `rgba` (a whole number of
/// pixels) into `out`, which must be exactly `pixels × bytes_per_pixel`
/// long. Each depth is one loop over whole pixels with fixed-size
/// arrays, which the compiler turns into a byte shuffle over many pixels
/// at a time.
pub fn convert_into(rgba: &[u8], depth: Depth, out: &mut [u8]) {
    match depth {
        Depth::Rgb565 => {
            for (s, d) in rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(out.as_chunks_mut::<2>().0)
            {
                *d = rgb565(s[0], s[1], s[2]);
            }
        }
        Depth::Bgr888 => {
            for (s, d) in rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(out.as_chunks_mut::<3>().0)
            {
                *d = [s[2], s[1], s[0]];
            }
        }
        Depth::Rgb888 => {
            for (s, d) in rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(out.as_chunks_mut::<3>().0)
            {
                *d = [s[0], s[1], s[2]];
            }
        }
        Depth::Bgra8888 => {
            for (s, d) in rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(out.as_chunks_mut::<4>().0)
            {
                *d = [s[2], s[1], s[0], 0xff];
            }
        }
        Depth::Rgba8888 => {
            for (s, d) in rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(out.as_chunks_mut::<4>().0)
            {
                *d = [s[0], s[1], s[2], 0xff];
            }
        }
    }
}

/// The most threads a frame's rows are converted on.
const MOST_THREADS: usize = 8;

/// The fewest rows worth a thread of their own.
const ROWS_PER_THREAD: usize = 64;

/// Costs a pass over every pixel of rows `a..=b` of an unturned frame:
/// converts them into `out` (the whole panel's rows, `convert_turned`'s)
/// and copies them into `last`, the kept frame, in one pass per row. The
/// rows are independent, so they go in bands over threads, the first
/// band on the calling thread.
pub fn convert_keep(
    rgba: &[u8],
    (a, b): (usize, usize),
    depth: Depth,
    fw: usize,
    last: &mut [u8],
    out: &mut [u8],
) {
    let (src_row, out_row) = (fw * 4, fw * depth.bytes_per_pixel());
    let rows = b + 1 - a;
    let n = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(MOST_THREADS)
        .min(rows.div_ceil(ROWS_PER_THREAD))
        .max(1);
    let per = rows.div_ceil(n);
    let src = rgba[a * src_row..(b + 1) * src_row].chunks(per * src_row);
    let kept = last[a * src_row..(b + 1) * src_row].chunks_mut(per * src_row);
    let dst = out[a * out_row..(b + 1) * out_row].chunks_mut(per * out_row);
    let mut bands: Vec<_> = src.zip(kept).zip(dst).collect();
    let work = |((s, k), d): ((&[u8], &mut [u8]), &mut [u8])| {
        for ((s, k), d) in s
            .chunks_exact(src_row)
            .zip(k.chunks_exact_mut(src_row))
            .zip(d.chunks_exact_mut(out_row))
        {
            k.copy_from_slice(s);
            convert_into(s, depth, d);
        }
    };
    let Some(mine) = (!bands.is_empty()).then(|| bands.remove(0)) else {
        return;
    };
    if bands.is_empty() {
        work(mine);
        return;
    }
    std::thread::scope(|scope| {
        for band in bands {
            scope.spawn(move || work(band));
        }
        work(mine);
    });
}

/// The most threads an ordinary frame is compared and converted on, as
/// a fade's blend is (`faraday-core`'s `fade/bands.rs`).
const MOST_COMPARE_THREADS: usize = 4;

/// The fewest pixels of a band of the compare, convert and keep pass: a
/// pass over fewer is not worth a thread.
const COMPARE_PIXELS: usize = 256 * 1024;

/// Costs a pass over every pixel of an unturned frame, `fw` pixels
/// across: compares each row with `last`, the kept frame, and converts
/// and keeps only the rows that differ, into `out` (the whole panel's
/// rows) and `last`. The rows go in disjoint chunks over threads, the
/// first on the calling thread, as many as `threads` allows and the
/// pixels are worth. Returns the changed rows as bands, as
/// [`changed_rows`] does, and the panel's bytes are what
/// [`changed_rows`] then [`convert_keep`] leave.
pub fn compare_convert_keep(
    rgba: &[u8],
    depth: Depth,
    fw: usize,
    last: &mut [u8],
    out: &mut [u8],
    threads: usize,
) -> Vec<(usize, usize)> {
    let n = threads
        .min(MOST_COMPARE_THREADS)
        .min(rgba.len() / 4 / COMPARE_PIXELS)
        .max(1);
    compare_in_bands(rgba, depth, fw, last, out, n)
}

/// [`compare_convert_keep`] on `n` threads, or one a row where the rows are fewer.
fn compare_in_bands(
    rgba: &[u8],
    depth: Depth,
    fw: usize,
    last: &mut [u8],
    out: &mut [u8],
    n: usize,
) -> Vec<(usize, usize)> {
    let (src_row, out_row) = (fw * 4, fw * depth.bytes_per_pixel());
    if src_row == 0 || out_row == 0 || rgba.len() != last.len() {
        return Vec::new();
    }
    let rows = rgba.len() / src_row;
    let per = rows.div_ceil(n.clamp(1, rows.max(1)));
    let work = |first: usize, s: &[u8], k: &mut [u8], d: &mut [u8]| {
        let mut bands: Vec<(usize, usize)> = Vec::new();
        let rows = s
            .chunks_exact(src_row)
            .zip(k.chunks_exact_mut(src_row))
            .zip(d.chunks_exact_mut(out_row));
        for (y, ((s, k), d)) in rows.enumerate() {
            if *s == *k {
                continue;
            }
            k.copy_from_slice(s);
            convert_into(s, depth, d);
            let y = first + y;
            match bands.last_mut() {
                Some((_, end)) if *end + 1 == y => *end = y,
                _ => bands.push((y, y)),
            }
        }
        bands
    };
    let mut parts: Vec<_> = rgba
        .chunks(per * src_row)
        .zip(last.chunks_mut(per * src_row))
        .zip(out.chunks_mut(per * out_row))
        .enumerate()
        .map(|(i, ((s, k), d))| (i * per, s, k, d))
        .collect();
    if parts.is_empty() {
        return Vec::new();
    }
    let mine = parts.remove(0);
    let found: Vec<Vec<(usize, usize)>> = if parts.is_empty() {
        vec![work(mine.0, mine.1, mine.2, mine.3)]
    } else {
        std::thread::scope(|scope| {
            let handles: Vec<_> = parts
                .into_iter()
                .map(|(f, s, k, d)| scope.spawn(move || work(f, s, k, d)))
                .collect();
            let mut all = vec![work(mine.0, mine.1, mine.2, mine.3)];
            all.extend(handles.into_iter().map(|h| h.join().expect("a band")));
            all
        })
    };
    merge_bands(found.concat())
}

/// The side of the square tiles a turned frame is converted in: a
/// column's writes stay in cache across a tile.
const TILE: usize = 16;

/// Costs a pass over every pixel of rows `a..=b` of the core's frame:
/// converts them into `out`, the whole panel `panel` pixels across and
/// down in its own format, where `turn` puts them (`docs/ORIENTATION.md`
/// §3). `rgba` is the whole frame, `turn.frame_size(panel)` in size. At
/// 0 the rows are the panel's rows, at 180 its rows reversed, and at 90
/// and 270 a band of its columns, walked in tiles of [`TILE`] pixels.
pub fn convert_turned(
    rgba: &[u8],
    (a, b): (usize, usize),
    depth: Depth,
    turn: crate::orient::Turn,
    panel: (u16, u16),
    out: &mut [u8],
) {
    let (fw, _) = turn.frame_size(panel);
    let fw = usize::from(fw);
    if turn == crate::orient::Turn::R0 {
        let bytes = depth.bytes_per_pixel();
        let row = fw * bytes;
        convert_into(
            &rgba[a * fw * 4..(b + 1) * fw * 4],
            depth,
            &mut out[a * row..(b + 1) * row],
        );
        return;
    }
    let walk = Walk {
        rgba,
        fw,
        rows: (a, b),
        turn,
        panel: (usize::from(panel.0), usize::from(panel.1)),
    };
    match depth {
        Depth::Rgb565 => walk.put(out, rgb565),
        Depth::Bgr888 => walk.put(out, bgr888),
        Depth::Rgb888 => walk.put(out, rgb888),
        Depth::Bgra8888 => walk.put(out, bgra8888),
        Depth::Rgba8888 => walk.put(out, rgba8888),
    }
}

/// Rows of the core's frame on their way to a turned panel.
struct Walk<'a> {
    rgba: &'a [u8],
    /// The frame's width in pixels.
    fw: usize,
    /// The first and last row, inclusive.
    rows: (usize, usize),
    turn: crate::orient::Turn,
    /// The panel's width and height in pixels.
    panel: (usize, usize),
}

impl Walk<'_> {
    /// Costs a pass over every pixel of the rows: each converted by
    /// `pixel` and put where the turn puts it, tile by tile.
    fn put<const B: usize>(&self, out: &mut [u8], pixel: fn(u8, u8, u8) -> [u8; B]) {
        let (a, b) = self.rows;
        let pw = self.panel.0;
        for tv in (a..=b).step_by(TILE) {
            for tu in (0..self.fw).step_by(TILE) {
                for v in tv..(tv + TILE).min(b + 1) {
                    let src = &self.rgba[v * self.fw * 4..];
                    for u in tu..(tu + TILE).min(self.fw) {
                        let (x, y) = self.turn.to_panel(self.panel, (u, v));
                        let s = &src[u * 4..u * 4 + 3];
                        let d = (y * pw + x) * B;
                        out[d..d + B].copy_from_slice(&pixel(s[0], s[1], s[2]));
                    }
                }
            }
        }
    }
}

/// Costs a comparison of the two frames: the bands of rows of `next`
/// that differ from `prev`, both frames of `row` bytes a row, each band
/// a first and a last row (inclusive), sorted, with no unchanged row
/// inside one; empty when the two are the same. A `prev` of another size
/// (none yet) makes every row a changed one. Only these rows need
/// writing to the panel: fewer bytes cross to the framebuffer, and a
/// caret and the clock are two bands, not the rows between them.
pub fn changed_rows(prev: &[u8], next: &[u8], row: usize) -> Vec<(usize, usize)> {
    let rows = next.len() / row.max(1);
    if rows == 0 {
        return Vec::new();
    }
    if prev.len() != next.len() {
        return vec![(0, rows - 1)];
    }
    let mut bands: Vec<(usize, usize)> = Vec::new();
    for y in 0..rows {
        if prev[y * row..(y + 1) * row] == next[y * row..(y + 1) * row] {
            continue;
        }
        match bands.last_mut() {
            Some((_, end)) if *end + 1 == y => *end = y,
            _ => bands.push((y, y)),
        }
    }
    bands
}

/// Bands of rows, each a first and last row inclusive, sorted and with
/// the ones that touch or overlap joined, so each row is written once.
pub fn merge_bands(mut bands: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    bands.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(bands.len());
    for (first, last) in bands {
        match merged.last_mut() {
            Some((_, end)) if first <= *end + 1 => *end = (*end).max(last),
            _ => merged.push((first, last)),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A frame compared on several threads gives the rows that changed, in order and joined where they touch, and converts and keeps those rows and no other.
    /// Regression: A thread counts its rows from its own first one, or rows that touch across two threads' bands are told apart.
    /// Owner: adapter
    #[test]
    fn a_frame_compared_on_threads_converts_and_keeps_only_its_changed_rows() {
        let (w, h) = (8usize, 16usize);
        let before: Vec<u8> = (0..w * h * 4).map(|i| (i % 251) as u8).collect();
        let mut after = before.clone();
        // On four threads of four rows: 3 and 4 touch across two of them.
        let changed = [0usize, 3, 4, 9, 15];
        for y in changed {
            after[y * w * 4 + 8] ^= 0x55;
        }
        // What the panel held shows which rows were converted.
        let mut want = vec![7u8; w * h * 2];
        for y in changed {
            let (src, out) = (y * w * 4, y * w * 2);
            convert_into(
                &after[src..src + w * 4],
                Depth::Rgb565,
                &mut want[out..out + w * 2],
            );
        }
        for threads in [1, 4] {
            let (mut last, mut out) = (before.clone(), vec![7u8; w * h * 2]);
            let got = compare_in_bands(&after, Depth::Rgb565, w, &mut last, &mut out, threads);
            assert_eq!(got, [(0, 0), (3, 4), (9, 9), (15, 15)], "{threads} threads");
            assert_eq!(out, want, "{threads} threads");
            assert_eq!(last, after, "{threads} threads");
        }
    }

    /// Invariant: Every pixel of a turned frame lands where the turn puts it, on a panel of several tiles and a part of one.
    /// Regression: The walk in tiles skips the last, narrower tile, or takes the panel's width for the frame's.
    /// Owner: adapter
    #[test]
    fn a_turned_frame_lands_where_the_map_puts_each_pixel() {
        use crate::orient::Turn;
        // Two tiles and a part of one across, one and a part down, every pixel its own colour.
        let panel = (37u16, 19u16);
        for turn in [Turn::R0, Turn::R90, Turn::R180, Turn::R270] {
            let (fw, fh) = turn.frame_size(panel);
            let (fw, fh) = (usize::from(fw), usize::from(fh));
            let rgba: Vec<u8> = (0..fw * fh)
                .flat_map(|i| [i as u8, (i >> 8) as u8, 9, 255])
                .collect();
            let mut out = vec![0u8; 37 * 19 * 4];
            convert_turned(&rgba, (0, fh - 1), Depth::Bgra8888, turn, panel, &mut out);
            for v in 0..fh {
                for u in 0..fw {
                    let (x, y) = turn.to_panel((37, 19), (u, v));
                    let s = &rgba[(v * fw + u) * 4..];
                    let d = (y * 37 + x) * 4;
                    assert_eq!(
                        out[d..d + 4],
                        bgra8888(s[0], s[1], s[2]),
                        "{turn:?} {u},{v}"
                    );
                }
            }
        }
    }

    /// Invariant: Bands of rows that touch or overlap are written as one, whatever order they come in.
    /// Regression: A band inside a longer one ends it early, so the rows after it are not written.
    /// Owner: adapter
    #[test]
    fn bands_that_touch_are_written_as_one() {
        assert_eq!(
            merge_bands(vec![(40, 60), (10, 20), (21, 30), (50, 55)]),
            vec![(10, 30), (40, 60)]
        );
    }

    /// Invariant: The rows that differ between two frames are found, rows apart as bands apart, and every row where there is no frame before.
    /// Regression: The first and the last changed row are taken as one band, so a caret and a clock write the whole screen between them.
    /// Owner: adapter
    #[test]
    fn only_the_rows_that_changed_are_written() {
        // Four rows of two 16-bit pixels.
        let prev = [0u8; 16];
        let mut next = prev;
        assert_eq!(changed_rows(&prev, &next, 4), vec![]);
        next[5] = 1;
        next[13] = 1;
        assert_eq!(changed_rows(&prev, &next, 4), vec![(1, 1), (3, 3)]);
        next[9] = 1;
        assert_eq!(changed_rows(&prev, &next, 4), vec![(1, 3)]);
        assert_eq!(changed_rows(&[], &next, 4), vec![(0, 3)]);
        assert_eq!(changed_rows(&prev, &[], 4), vec![]);
    }

    /// What a framebuffer whose sysfs files are `files` is read as.
    fn read(tag: &str, files: &[(&str, &str)]) -> Result<Geometry, String> {
        let dir = std::env::temp_dir().join(format!("faraday-fb-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        for (name, text) in files {
            std::fs::write(dir.join(name), text).expect("write");
        }
        let got = Geometry::from_sysfs(&dir);
        std::fs::remove_dir_all(&dir).expect("clean up");
        got
    }

    /// Invariant: The picture is laid out for the mode the screen shows, not for the taller memory behind it, with the kernel's padded rows; a framebuffer that names no mode is not written to.
    /// Regression: The memory's size is taken for the screen's, so half the picture is below its foot; or the rows are taken as packed, so it is sheared (main 879c32838).
    /// Owner: adapter
    #[test]
    fn a_framebuffer_taller_in_memory_than_on_screen_is_laid_out_for_the_screen() {
        let files = [
            ("virtual_size", "1920,2160\n"),
            ("bits_per_pixel", "32\n"),
            ("stride", "8192\n"),
            (
                "modes",
                "U:1280x720p-0\nU:1920x1080p-0\nU:1920x800p-0\nU:1920x4320p-0\n",
            ),
        ];
        assert_eq!(
            read("tall", &files),
            Ok(Geometry {
                width: 1920,
                height: 1080,
                depth: Depth::Bgra8888,
                stride: 8192,
            })
        );
        assert!(read("no-mode", &files[..3]).is_err());
    }

    /// Invariant: A 32-bit framebuffer is red first on the Pi's own driver and blue first on any other; the Pi's at 16 bits is 16 bits.
    /// Regression: Every 32-bit framebuffer is taken for the Pi's, so a laptop shows red as blue.
    /// Owner: adapter
    #[test]
    fn the_pis_thirty_two_bit_framebuffer_is_red_first_and_any_other_is_blue_first() {
        let depth = |tag: &str, bits: &str, name: Option<&str>| {
            let mut files = vec![
                ("virtual_size", "1920,1080\n"),
                ("modes", "U:1920x1080p-0\n"),
                ("bits_per_pixel", bits),
            ];
            files.extend(name.map(|n| ("name", n)));
            read(tag, &files).map(|g| g.depth)
        };
        assert_eq!(depth("unnamed", "32\n", None), Ok(Depth::Bgra8888));
        assert_eq!(depth("efi", "32\n", Some("EFI VGA\n")), Ok(Depth::Bgra8888));
        assert_eq!(depth("pi", "32\n", Some("vc4drmfb\n")), Ok(Depth::Rgba8888));
        assert_eq!(
            depth("pi-16", "16\n", Some("vc4drmfb\n")),
            Ok(Depth::Rgb565)
        );
    }

    /// Invariant: A 24-bit framebuffer is blue first unless its driver says red is, and one with no stride file has packed rows.
    /// Regression: The driver's own bitfields are not read, so such a screen shows red as blue.
    /// Owner: adapter
    #[test]
    fn a_twenty_four_bit_framebuffer_is_blue_first_unless_it_says_otherwise() {
        let files = [
            ("virtual_size", "1366,768\n"),
            ("modes", "U:1366x768p-0\n"),
            ("bits_per_pixel", "24\n"),
            ("red", "0,8\n"),
            ("green", "8,8\n"),
            ("blue", "16,8\n"),
        ];
        assert_eq!(
            read("plain", &files[..3]),
            Ok(Geometry {
                width: 1366,
                height: 768,
                depth: Depth::Bgr888,
                stride: 1366 * 3,
            })
        );
        assert_eq!(read("says", &files).map(|g| g.depth), Ok(Depth::Rgb888));
    }

    /// Invariant: A colour is written in each framebuffer format's own bytes.
    /// Regression: Red and blue change places in one format, or a channel's bits land in its neighbour's.
    /// Owner: adapter
    #[test]
    fn a_colour_is_written_in_each_formats_own_bytes() {
        // 0x1234 as RGB565: red 00010, green 010001, blue 10100, the low byte first.
        let rgba = [0x10, 0x44, 0xa0, 0xff];
        for (depth, want) in [
            (Depth::Rgb565, &[0x34, 0x12][..]),
            (Depth::Bgr888, &[0xa0, 0x44, 0x10]),
            (Depth::Rgb888, &[0x10, 0x44, 0xa0]),
            (Depth::Bgra8888, &[0xa0, 0x44, 0x10, 0xff]),
            (Depth::Rgba8888, &[0x10, 0x44, 0xa0, 0xff]),
        ] {
            let mut out = vec![0u8; depth.bytes_per_pixel()];
            convert_into(&rgba, depth, &mut out);
            assert_eq!(out, want, "{depth:?}");
        }
    }
}

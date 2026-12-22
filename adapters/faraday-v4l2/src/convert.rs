//! Turning a captured buffer into the 8-bit luma the core decodes and
//! the NV12 chroma it draws the preview from, and shrinking both so a
//! large sensor mode does not cost a Pi 3B+ a second a frame.
//!
//! All four formats we accept put the luma first and one byte per pixel:
//! `GREY` is luma alone, `NV12` and `YU12` start with a luma plane, and
//! `YUYV` interleaves it every second byte. So one routine covers them
//! all, parameterised by the step between neighbouring luma bytes, and
//! all four honour a row stride wider than the row.
//!
//! The colour is laid out three different ways, so [`chroma`] has a
//! branch each: `YUYV` carries a U and a V for every pair of pixels of
//! every row, `NV12` an interleaved plane after the luma, `YU12` a U
//! plane then a V plane, and `GREY` no colour at all. All three become
//! the one NV12 order the core takes.

use crate::abi;
use faraday_camera::scale::chroma_size;

/// The longest side of a frame we hand the core. Above this a frame is shrunk by an
/// integer factor: a dense code needs the camera's own pixels, so the
/// 1920 × 1080 the shells ask for passes whole, and so does a 1296 × 972
/// sensor mode. A 2592-wide still mode is halved.
pub const MAX_WIDTH: usize = 1920;

/// Bytes between neighbouring luma samples for a format we accept, or
/// `None` for one we do not.
pub fn luma_step(format: u32) -> Option<usize> {
    match format {
        abi::PIX_FMT_GREY | abi::PIX_FMT_NV12 | abi::PIX_FMT_YU12 => Some(1),
        abi::PIX_FMT_YUYV => Some(2),
        _ => None,
    }
}

/// The packed row length for a format, used when the driver reports a
/// `bytesperline` of zero.
pub fn packed_stride(format: u32, width: usize) -> Option<usize> {
    luma_step(format).map(|step| width.saturating_mul(step))
}

/// Copies the luma plane out of `src` into a packed `width × height`
/// buffer.
///
/// `stride` is the driver's `bytesperline`, which may be wider than the
/// row; `step` is [`luma_step`]. Returns `None` when the buffer is
/// shorter than the rows it claims, which is a driver that wrote less
/// than it said and not something to guess at.
pub fn luma(
    src: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    step: usize,
) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || step == 0 {
        return None;
    }
    // A driver's sizes are its word: a product that does not fit in a
    // `usize` (a 32-bit build) is a buffer too short for it, not a wrap.
    let row_len = width.checked_mul(step)?;
    if stride < row_len {
        return None;
    }
    // The last row needs only its own pixels, not a whole stride.
    let needed = stride
        .checked_mul(height.checked_sub(1)?)?
        .checked_add(row_len)?;
    if src.len() < needed {
        return None;
    }
    let mut out = vec![0u8; width.checked_mul(height)?];
    #[allow(
        clippy::arithmetic_side_effects,
        reason = "every index is inside `needed` and `out`, which fit as checked above"
    )]
    for y in 0..height {
        let row = &src[y * stride..];
        let dst = &mut out[y * width..(y + 1) * width];
        if step == 1 {
            // GREY and the two planar formats: the row is already the
            // luma, so this is one memcpy a row rather than a loop over
            // three hundred thousand pixels.
            dst.copy_from_slice(&row[..width]);
        } else {
            for (x, d) in dst.iter_mut().enumerate() {
                *d = row[x * step];
            }
        }
    }
    Some(out)
}

/// Copies the colour out of `src` as one NV12 chroma plane:
/// `⌈width / 2⌉ × ⌈height / 2⌉` pairs of interleaved U and V, row-major.
///
/// `None` for `GREY`, which has no colour, and for a buffer shorter than
/// the planes the format claims — a driver that wrote less than it said
/// is not something to guess at, and the preview is grey instead.
///
/// `stride` is the driver's `bytesperline` for the luma. The two planar
/// formats lay their chroma out at half that stride, rounded up, which
/// is what every driver that pads does.
pub fn chroma(
    format: u32,
    src: &[u8],
    width: usize,
    height: usize,
    stride: usize,
) -> Option<Vec<u8>> {
    if width == 0 || height == 0 {
        return None;
    }
    let (cw, ch) = chroma_size(width, height);
    // The size of the pairs; a product that does not fit is a buffer too
    // short for it.
    let out_len = cw.checked_mul(ch)?.checked_mul(2)?;
    // Allocated once the buffer is known to hold the planes: a driver's
    // width and height are its word, and a buffer that is too short must
    // not cost the allocation they ask for.
    let mut out: Vec<u8>;
    match format {
        // Packed 4:2:2: Y U Y V, so every second row of pixel pairs
        // gives the pair a 4:2:0 block wants.
        abi::PIX_FMT_YUYV => {
            let row_len = width.checked_mul(2)?;
            let needed = stride
                .checked_mul(height.checked_sub(1)?)?
                .checked_add(row_len)?;
            if stride < row_len || src.len() < needed {
                return None;
            }
            out = vec![0u8; out_len];
            #[allow(
                clippy::arithmetic_side_effects,
                reason = "indexes are inside `needed` and `out_len`, which fit as checked above"
            )]
            for y in 0..ch {
                let row = &src[(y * 2) * stride..];
                for x in 0..cw {
                    let at = x * 4;
                    let to = (y * cw + x) * 2;
                    out[to] = row[at + 1];
                    out[to + 1] = row[(at + 3).min(width * 2 - 1)];
                }
            }
        }
        // Semi-planar 4:2:0: the plane after the luma is already the
        // order the core wants, less any row padding.
        abi::PIX_FMT_NV12 => {
            let c_stride = stride.max(width);
            let plane = src.get(c_stride.checked_mul(height)?..)?;
            let pair_row = cw.checked_mul(2)?;
            let needed = c_stride
                .checked_mul(ch.checked_sub(1)?)?
                .checked_add(pair_row)?;
            if c_stride < pair_row || plane.len() < needed {
                return None;
            }
            out = vec![0u8; out_len];
            #[allow(
                clippy::arithmetic_side_effects,
                reason = "indexes are inside `needed` and `out_len`, which fit as checked above"
            )]
            for y in 0..ch {
                let row = &plane[y * c_stride..];
                out[y * cw * 2..(y + 1) * cw * 2].copy_from_slice(&row[..cw * 2]);
            }
        }
        // Planar 4:2:0: a U plane then a V plane, each at half the
        // luma's stride, interleaved into NV12 order.
        abi::PIX_FMT_YU12 => {
            let y_stride = stride.max(width);
            let c_stride = y_stride.div_ceil(2).max(cw);
            let planes = src.get(y_stride.checked_mul(height)?..)?;
            let plane_len = c_stride.checked_mul(ch)?;
            if planes.len() < plane_len.checked_mul(2)? {
                return None;
            }
            out = vec![0u8; out_len];
            let (u, v) = planes.split_at(plane_len);
            #[allow(
                clippy::arithmetic_side_effects,
                reason = "indexes are inside the planes and `out_len`, which fit as checked above"
            )]
            for y in 0..ch {
                for x in 0..cw {
                    let from = y * c_stride + x;
                    let to = (y * cw + x) * 2;
                    out[to] = u[from];
                    out[to + 1] = v[from];
                }
            }
        }
        _ => return None,
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a frame size too large for the address space is taken as a short buffer, not computed.
    /// Regression: a driver's absurd size overflowed the byte count and the conversion read past the buffer.
    /// Owner: adapter
    #[test]
    fn a_frame_size_too_large_for_the_address_space_is_a_short_buffer() {
        let big = usize::MAX / 2 + 1;
        assert_eq!(luma(&[0; 16], big, 2, big, 2), None);
        assert_eq!(luma(&[0; 16], 4, big, 4, 1), None);
        assert_eq!(chroma(abi::PIX_FMT_YUYV, &[0; 16], big, 2, big), None);
        assert_eq!(chroma(abi::PIX_FMT_NV12, &[0; 16], 4, big, 4), None);
        assert_eq!(chroma(abi::PIX_FMT_YU12, &[0; 16], 4, big, 4), None);
    }

    /// Invariant: a row the driver pads is read without its padding, where the luma is a plane of its own and where it lies beside the colour.
    /// Regression: a padded row was read as wide as it is laid out and the code came out slanted, or the luma was taken from the odd bytes and was the colour.
    /// Owner: adapter
    #[test]
    fn a_padded_row_is_read_without_its_padding() {
        // GREY, and the first plane of NV12 and YU12: 4 pixels a row in 6
        // bytes.
        let src: Vec<u8> = (0..18).collect();
        assert_eq!(
            luma(&src, 4, 3, 6, 1).unwrap(),
            [0, 1, 2, 3, 6, 7, 8, 9, 12, 13, 14, 15]
        );
        // YUYV: 2 pixels a row, Y0 U0 Y1 V0, in 6 bytes.
        let src = [10, 200, 11, 201, 0, 0, 12, 202, 13, 203, 0, 0];
        assert_eq!(luma(&src, 2, 2, 6, 2).unwrap(), [10, 11, 12, 13]);
    }

    /// Invariant: a short buffer, a stride narrower than the row and an empty frame are refused, not indexed past the end.
    /// Regression: a frame the driver wrote short panicked the capture thread.
    /// Owner: adapter
    /// A short buffer, a stride narrower than the row and an empty frame
    /// are refused rather than indexed past the end.
    #[test]
    fn refuses_impossible_buffers() {
        assert!(luma(&[0; 4], 4, 2, 4, 1).is_none());
        assert!(luma(&[0; 16], 4, 2, 3, 1).is_none());
        assert!(luma(&[0; 16], 0, 2, 4, 1).is_none());
        assert!(luma(&[0; 16], 4, 0, 4, 1).is_none());
        assert!(luma(&[0; 16], 4, 2, 4, 0).is_none());
        // The last row needs its pixels only, not a whole stride.
        assert!(luma(&[0; 10], 4, 2, 6, 1).is_some());
    }

    /// Invariant: the colour of a frame comes out as one pair, U then V, for each block of four pixels, whichever way the format lays it out and however the driver pads it.
    /// Regression: YUYV's colour came from the wrong rows and smeared, YU12's was passed on as two planes and the preview was green, or the padding was read as colour.
    /// Owner: adapter
    #[test]
    fn each_formats_colour_comes_out_in_one_order() {
        // 4 x 4 pixels: two rows of two pairs.
        let want = [100, 200, 101, 201, 102, 202, 103, 203];
        // YUYV, 10 bytes a row: every second row's pairs are left out.
        let row = |u: u8| [0, u, 0, u + 100, 0, u + 1, 0, u + 101, 9, 9];
        let yuyv = [row(100), row(50), row(102), row(60)].concat();
        assert_eq!(chroma(abi::PIX_FMT_YUYV, &yuyv, 4, 4, 10).unwrap(), want);
        // NV12, 6 bytes a row: the pairs lie as they come out.
        let mut nv12 = vec![0; 24];
        nv12.extend([100, 200, 101, 201, 9, 9, 102, 202, 103, 203, 9, 9]);
        assert_eq!(chroma(abi::PIX_FMT_NV12, &nv12, 4, 4, 6).unwrap(), want);
        // YU12, 5 bytes a row, so 3 a row of each colour plane.
        let mut yu12 = vec![0; 20];
        yu12.extend([100, 101, 9, 102, 103, 9]);
        yu12.extend([200, 201, 9, 202, 203, 9]);
        assert_eq!(chroma(abi::PIX_FMT_YU12, &yu12, 4, 4, 5).unwrap(), want);
    }

    /// Invariant: a frame an odd number of pixels wide has colour for its last column, taken from inside its row.
    /// Regression: the last pair's V was read past the end of the row, and past the end of the buffer on the last one.
    /// Owner: adapter
    #[test]
    fn an_odd_width_reads_no_colour_past_its_row() {
        // One row of 3 pixels, Y U Y V Y U, with nothing after it.
        let src = [0, 100, 0, 200, 0, 101];
        let uv = chroma(abi::PIX_FMT_YUYV, &src, 3, 1, 6).unwrap();
        assert_eq!(uv[..3], [100, 200, 101]);
        assert_eq!(uv.len(), 4);
    }

    /// Invariant: a frame whose buffer is even a byte short of its last colour gives no colour, and one with all of it does, in each format.
    /// Regression: the size of one colour plane is checked and not the other's, or the driver's claim is believed, and the colour is read past the end of the buffer.
    /// Owner: adapter
    #[test]
    fn a_frame_larger_than_its_buffer_gives_no_colour() {
        // 4 x 4 pixels, no padding.
        for (format, whole) in [
            (abi::PIX_FMT_YUYV, 32),
            (abi::PIX_FMT_NV12, 24),
            (abi::PIX_FMT_YU12, 24),
        ] {
            let stride = packed_stride(format, 4).unwrap();
            let of = |len| chroma(format, &vec![0u8; len], 4, 4, stride);
            assert!(of(whole).is_some(), "{format:#x}");
            assert_eq!(of(whole - 1), None, "{format:#x}");
            // A size far past the buffer.
            assert_eq!(chroma(format, &[0; 64], 65535, 65535, 65535), None);
        }
    }
    /// Invariant: no size a driver claims for a frame, and no length of the buffer it fills, makes the conversion panic or hang.
    /// Regression: a size is checked for one plane and not the other, and the conversion reads past the end of the buffer.
    /// Owner: adapter
    #[test]
    fn hostile_v4l2_luma() {
        macro_rules! seed {
            ($name:literal) => {
                include_bytes!(concat!(
                    "../../../fuzz/faraday/corpus/v4l2_luma/",
                    $name,
                    ".bin"
                ))
            };
        }
        let seeds: [&[u8]; 4] = [
            seed!("yuyv-16x8"),
            seed!("nv12-padded"),
            seed!("yu12-padded"),
            seed!("huge-size-short-buffer"),
        ];
        faraday_test_support::sweep("v4l2_luma", &seeds, |data| {
            // As the target reads them.
            let Some((head, buffer)) = data.split_at_checked(7) else {
                return;
            };
            let two = |at: usize| usize::from(u16::from_le_bytes([head[at], head[at + 1]]));
            let format = abi::FORMATS[usize::from(head[0]) % abi::FORMATS.len()];
            let (width, height) = (two(1), two(3));
            let stride = match two(5) {
                0 => packed_stride(format, width).unwrap(),
                stride => stride,
            };
            let step = luma_step(format).unwrap();
            let _ = luma(buffer, width, height, stride, step);
            let _ = chroma(format, buffer, width, height, stride);
        });
    }
}

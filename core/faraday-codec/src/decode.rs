//! QR detection and decoding from a camera frame.
//!
//! Backed by `rqrr` (`docs/deps/rqrr.md`), which needs `std`; this module
//! is behind the crate's `decode` feature and is the only `std` code in
//! the core.

use alloc::vec::Vec;

use faraday_crypto::work::{Compute, Work};
use zeroize::Zeroizing;

use crate::classify::{PayloadKind, classify};

/// One QR code found in a frame.
pub struct Decoded {
    /// The payload bytes: digits for numeric mode, the text's bytes for
    /// alphanumeric, the raw bytes for byte mode. Wiped when dropped: a
    /// code read may be a SeedQR.
    pub bytes: Zeroizing<Vec<u8>>,
    /// What [`classify`] makes of the bytes.
    pub kind: PayloadKind,
}

// No `Clone` and no `PartialEq`: the bytes may be a SeedQR. The Debug prints
// the kind and no bytes.
impl core::fmt::Debug for Decoded {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Decoded")
            .field("bytes", &"<redacted>")
            .field("kind", &self.kind)
            .finish()
    }
}

/// Costs a thresholding and a search of the image, counted once its
/// size holds: finds and decodes every QR code in an 8-bit luma image of
/// `width × height` pixels (row-major, one byte per pixel). Codes whose
/// error correction fails are skipped. A frame with the wrong number of
/// bytes yields nothing.
pub fn decode_luma(c: &Compute, width: usize, height: usize, luma: &[u8]) -> Vec<Decoded> {
    if width
        .checked_mul(height)
        .is_none_or(|n| n == 0 || n != luma.len())
    {
        return Vec::new();
    }
    c.count(Work::QrDecode);
    let mut image =
        rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| luma[y * width + x]);
    read(image.detect_grids())
}

/// Costs one or two thresholdings and searches of the picture (below):
/// the codes in a still picture of `width × height` luma pixels, those
/// printed dark on light, or, when it holds none, those printed light on
/// dark (a screenshot of a phone in dark mode). The picture is read once;
/// a picture with no dark-on-light code is searched a second time,
/// inverted. A camera frame is [`decode_luma`]'s, its shell inverting
/// every other frame. Costs one or two thresholdings and searches of the
/// picture: a third of a second for a 12-megapixel photograph on a
/// desktop, seconds on a Pi.
pub fn decode_picture(c: &Compute, width: usize, height: usize, luma: &[u8]) -> Vec<Decoded> {
    if width
        .checked_mul(height)
        .is_none_or(|n| n == 0 || n != luma.len())
    {
        return Vec::new();
    }
    c.count(Work::QrDecode);
    let mut image =
        rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| luma[y * width + x]);
    let found = read(image.detect_grids());
    drop(image);
    if !found.is_empty() {
        return found;
    }
    let mut inverse = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
        255 - luma[y * width + x]
    });
    read(inverse.detect_grids())
}

/// What [`decode_every`] read of a picture.
pub struct Every {
    /// The codes read.
    pub codes: Vec<Decoded>,
    /// Whether every code of the picture is among them, as far as the search can tell: false for a
    /// code whose error correction fails, for a corner square that is in no code (a code cut off or
    /// covered) and for a search that gave up. A pattern like a corner square inside a code that
    /// was read is that code's own data and leaves it true; one anywhere else makes it false.
    pub whole: bool,
}

/// Costs two thresholdings and searches of the picture. The codes of a still picture of
/// `width × height` luma pixels, dark on light and light on dark, and whether one may be there
/// that was not read.
pub fn decode_every(c: &Compute, width: usize, height: usize, luma: &[u8]) -> Every {
    if width
        .checked_mul(height)
        .is_none_or(|n| n == 0 || n != luma.len())
    {
        return Every {
            codes: Vec::new(),
            whole: false,
        };
    }
    c.count(Work::QrDecode);
    let mut codes = Vec::new();
    let mut whole = true;
    // Where each code read is, and the points no code may lie at unless one read holds them.
    let mut read_at: Vec<[rqrr::Point; 4]> = Vec::new();
    let mut doubts: Vec<rqrr::Point> = Vec::new();
    for inverse in [false, true] {
        let mut image = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
            let l = luma[y * width + x];
            if inverse { 255 - l } else { l }
        });
        for grid in image.detect_grids() {
            let bounds = grid.bounds;
            let mut found = read(vec![grid]);
            if found.is_empty() {
                doubts.extend(bounds);
            } else {
                read_at.push(bounds);
                codes.append(&mut found);
            }
        }
        doubts.extend_from_slice(image.loose_corners());
        whole &= !image.gave_up();
    }
    whole &= doubts
        .iter()
        .all(|p| read_at.iter().any(|code| inside(code, *p)));
    Every { codes, whole }
}

/// Whether `p` is inside the code whose corners, in order round it, are `code`.
fn inside(code: &[rqrr::Point; 4], p: rqrr::Point) -> bool {
    let side = |a: rqrr::Point, b: rqrr::Point| {
        // A corner can lie anywhere in `i32` on a crafted picture, so a product can pass `i64`.
        let (ax, ay) = (i128::from(a.x), i128::from(a.y));
        (i128::from(b.x) - ax) * (i128::from(p.y) - ay)
            - (i128::from(b.y) - ay) * (i128::from(p.x) - ax)
    };
    let [a, b, c, d] = *code;
    let sides = [side(a, b), side(b, c), side(c, d), side(d, a)];
    sides.iter().all(|s| *s > 0) || sides.iter().all(|s| *s < 0)
}

/// Every grid the search found whose error correction holds, decoded.
fn read<G: rqrr::BitGrid>(grids: Vec<rqrr::Grid<G>>) -> Vec<Decoded> {
    let mut out = Vec::new();
    for grid in grids {
        // What a grid decodes to is wiped, whole or not.
        // Presized so it never grows, which would free shorter copies.
        let mut bytes = Zeroizing::new(Vec::with_capacity(rqrr::MAX_PAYLOAD_SIZE));
        if grid.decode_to(&mut *bytes).is_err() {
            continue;
        }
        let kind = classify(&bytes);
        out.push(Decoded { bytes, kind });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qr::{self, Ecc, Payload, QUIET_ZONE};

    fn round_trip(payload: Payload<'_>, expect: &[u8]) -> PayloadKind {
        let c = Compute::unchecked();
        let m = qr::encode(&c, payload, Ecc::Low).unwrap();
        let (w, h, px) = m.to_luma(4, QUIET_ZONE);
        let found = decode_luma(&c, w, h, &px);
        assert_eq!(found.len(), 1, "one code in the frame");
        assert_eq!(found[0].bytes.as_slice(), expect);
        found[0].kind.clone()
    }

    /// Invariant: A picture's codes count as every code only when each corner square belongs to a code that was read.
    /// Regression: A code whose error correction failed, or one cut off at the picture's edge, was passed over in silence.
    /// Owner: domain
    #[test]
    fn a_code_that_does_not_read_is_told() {
        let c = Compute::unchecked();
        let m = qr::encode(&c, Payload::Bytes(b"a public code"), Ecc::Low).unwrap();
        let (w, h, px) = m.to_luma(4, QUIET_ZONE);
        let every = decode_every(&c, w, h, &px);
        assert!(every.whole && every.codes.len() == 1);
        let inverse: Vec<u8> = px.iter().map(|p| 255 - p).collect();
        let every = decode_every(&c, w, h, &inverse);
        assert!(
            every.whole && every.codes.len() == 1,
            "light on dark is read too"
        );
        // The left half alone: two corner squares of three.
        let mut cut = px.clone();
        for y in 0..h {
            cut[y * w + w / 2..(y + 1) * w].fill(255);
        }
        assert!(!decode_every(&c, w, h, &cut).whole);
        // The data blanked, the corner squares and the timing lines left.
        let mut blank = px;
        let edge = (QUIET_ZONE + 9) * 4;
        for y in edge..h {
            blank[y * w + edge..(y + 1) * w].fill(255);
        }
        let every = decode_every(&c, w, h, &blank);
        assert!(!every.whole && every.codes.is_empty());
    }

    /// Invariant: Whether a point is inside a code is told for corners anywhere a crafted picture can put them.
    /// Regression: The products were worked out in 64 bits, so corners near the ends of `i32` overflowed and stopped the device.
    /// Owner: domain
    #[test]
    fn corners_at_the_ends_of_i32_are_told() {
        let at = |x, y| rqrr::Point { x, y };
        let far = 2_000_000_000;
        let code = [at(-far, -far), at(far, -far), at(far, far), at(-far, far)];
        assert!(inside(&code, at(0, 0)));
        assert!(!inside(&code, at(0, i32::MIN)));
        assert!(!inside(&code, at(i32::MAX, i32::MAX)));
    }

    /// Invariant: A dense code that was read is every code of its picture, whatever its data looks like.
    /// Regression: A pattern in a wallet code's data that looks like a corner square was taken for a code that was not read.
    /// Owner: domain
    #[test]
    fn a_dense_code_leaves_no_doubt() {
        let c = Compute::unchecked();
        for n in 0u32..24 {
            let text: String = (0u32..60)
                .map(|i| format!("{:08x}", (i + 60 * n + 1).wrapping_mul(0x9e37_79b1)))
                .collect();
            let m = qr::encode(&c, Payload::Bytes(text.as_bytes()), Ecc::Low).unwrap();
            let (w, h, px) = m.to_luma(4, QUIET_ZONE);
            let every = decode_every(&c, w, h, &px);
            assert!(every.whole && every.codes.len() == 1, "code {n}");
        }
    }

    #[test]
    fn encoder_and_decoder_agree() {
        let digits = [b'0'; 48];
        assert_eq!(
            round_trip(Payload::Numeric(&digits), &digits),
            PayloadKind::SeedQr { words: 12 }
        );
        let entropy = [
            0x5bu8, 0xbd, 0x9d, 0x71, 0xa8, 0xec, 0x79, 0x90, 0x83, 0x1a, 0xff, 0x35, 0x9d, 0x42,
            0x65, 0x45,
        ];
        assert_eq!(
            round_trip(Payload::Bytes(&entropy), &entropy),
            PayloadKind::CompactSeedQr { words: 12 }
        );
        // Bytes that include NUL, CR and LF survive byte mode.
        let tricky = b"\x00\r\n\xf5\\\xf5\x87\xf2T=\x01\t\r\n\xe7\x10";
        assert_eq!(
            round_trip(Payload::Bytes(tricky), tricky),
            PayloadKind::CompactSeedQr { words: 12 }
        );
        let psbt =
            b"cHNidP8BAHECAAAAAYVck7r58DUBsfm8sd4nwgC/MxICFftj1+0KIsRhSFiaAAAAAAD9////AmDqAAAA";
        assert_eq!(round_trip(Payload::Bytes(psbt), psbt), PayloadKind::Psbt);
        let xpub = b"xpub6CUGRUonZSQ4TWtTMmzXdrXDtypWKiKrhko4egpiMZbpiaQL2jkwSB1icqYh2cfDfVxdx4df189oLKnC5fSwqPfgyP3hooxujYzAu3fDVmz";
        assert_eq!(round_trip(Payload::Bytes(xpub), xpub), PayloadKind::Xpub);
        let addr = b"BC1QCR8TE4KR609GCAWUTMRZA0J4XV80JY8Z306FYU";
        assert_eq!(
            round_trip(Payload::Alphanumeric(addr), addr),
            PayloadKind::Address
        );
    }

    #[test]
    fn large_codes_decode_too() {
        let c = Compute::unchecked();
        let big: Vec<u8> = (0..2000u32).map(|i| b'a' + (i % 26) as u8).collect();
        let m = qr::encode(&c, Payload::Bytes(&big), Ecc::Low).unwrap();
        assert!(m.version() >= 30);
        let (w, h, px) = m.to_luma(3, QUIET_ZONE);
        let found = decode_luma(&c, w, h, &px);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].bytes.as_slice(), big);
    }

    #[test]
    fn empty_or_wrong_sized_frames_yield_nothing() {
        let c = Compute::unchecked();
        assert!(decode_luma(&c, 0, 0, &[]).is_empty());
        assert!(decode_luma(&c, 10, 10, &[0; 50]).is_empty());
        assert!(decode_luma(&c, 64, 64, &[128; 64 * 64]).is_empty());
    }

    /// A picture whose stated size overflows is refused, not wrapped
    /// round to the length of the bytes it came with.
    #[test]
    fn a_frame_whose_size_overflows_yields_nothing() {
        let c = Compute::unchecked();
        let wide = usize::MAX / 2 + 1;
        assert!(decode_luma(&c, wide, 2, &[]).is_empty());
        assert!(decode_picture(&c, 2, wide, &[]).is_empty());
    }
}

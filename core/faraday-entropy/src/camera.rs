//! Camera noise: the digests of a run of camera frames.

use crate::{Error, RawEntropy, Strength, Warnings};
use faraday_crypto::{Zeroize, ZeroizeOnDrop, sha256};

/// Most frames an accumulator holds.
pub const MAX_FRAMES: usize = 8;

/// Frames asked for at 128 bits.
///
/// A camera sensor's read noise is worth a fraction of a bit per pixel
/// and a frame carries hundreds of thousands of pixels, so one frame
/// already holds far more than 256 bits — if the sensor is what it
/// claims to be. The count is not an entropy calculation, then, but a
/// guard against a single frame that happens to be still: three
/// pictures of a moving scene differ in the sensor's noise and in what
/// the person pointed the camera at.
pub const CAMERA_FRAMES_128: usize = 3;

/// Frames asked for at 256 bits, for the same reason twice over. Every
/// length in between takes [`CAMERA_FRAMES_128`] frames per 128 bits,
/// rounded up, which is what [`CameraNoise::needed`] asks for.
pub const CAMERA_FRAMES_256: usize = 6;

/// Distinct luma values a frame must have to be taken. A covered lens
/// or a saturated one gives a frame of a handful of values, and such a
/// frame carries no noise worth hashing.
pub const CAMERA_MIN_DISTINCT: u32 = 32;

/// What one camera frame looked like, stated on the result rather than
/// judged (except [`FrameStats::distinct`], which is the one refusal).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameStats {
    /// Pixels in the frame.
    pub pixels: u32,
    /// How many of the 256 luma values appear at all.
    pub distinct: u32,
    /// Mean luma.
    pub mean: f32,
    /// Variance of the luma.
    pub variance: f32,
}

impl FrameStats {
    /// Reads a frame's luma bytes.
    pub fn of(luma: &[u8]) -> Self {
        let mut counts = [0u32; 256];
        for &b in luma {
            counts[usize::from(b)] += 1;
        }
        let n = luma.len() as u32;
        let distinct = counts.iter().filter(|&&c| c > 0).count() as u32;
        let (mut sum, mut sum_sq) = (0f64, 0f64);
        for (v, &c) in counts.iter().enumerate() {
            let (v, c) = (v as f64, f64::from(c));
            sum += v * c;
            sum_sq += v * v * c;
        }
        let (mean, variance) = if n == 0 {
            (0.0, 0.0)
        } else {
            let m = sum / f64::from(n);
            (m, sum_sq / f64::from(n) - m * m)
        };
        FrameStats {
            pixels: n,
            distinct,
            mean: mean as f32,
            variance: variance as f32,
        }
    }

    /// Whether the frame carries enough variation to be taken.
    pub fn usable(self) -> bool {
        self.distinct >= CAMERA_MIN_DISTINCT
    }
}

/// Accumulates camera frames.
///
/// Each frame's luma bytes are hashed as they arrive — a frame is
/// hundreds of kilobytes and nothing here allocates — and the entropy
/// is SHA-256 over those per-frame digests in order, truncated to the
/// strength. The digests are what a person would have to keep to
/// reproduce the result, and they are what the mix commits to.
///
/// This source trusts the camera and the shell that delivers its
/// frames, which dice do not.
pub struct CameraNoise {
    digests: [[u8; 32]; MAX_FRAMES],
    len: u8,
    last: Option<FrameStats>,
}

impl Default for CameraNoise {
    fn default() -> Self {
        Self::new()
    }
}

impl Zeroize for CameraNoise {
    fn zeroize(&mut self) {
        for d in &mut self.digests {
            d.zeroize();
        }
        self.len.zeroize();
        self.last = None;
    }
}

impl Drop for CameraNoise {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl ZeroizeOnDrop for CameraNoise {}

impl CameraNoise {
    /// No frames yet.
    pub fn new() -> Self {
        CameraNoise {
            digests: [[0u8; 32]; MAX_FRAMES],
            len: 0,
            last: None,
        }
    }

    /// Costs a SHA-256 of the frame. Takes one frame's luma bytes.
    /// Returns the frame's statistics, and whether it was taken: a frame
    /// with fewer than [`CAMERA_MIN_DISTINCT`] luma values is refused, so
    /// is one past [`MAX_FRAMES`], and so is one whose digest was already
    /// taken ([`CameraNoise::repeats`]): a stalled driver or a still
    /// virtual camera hands over the same buffer again, which adds
    /// nothing.
    pub fn push(&mut self, luma: &[u8]) -> (FrameStats, bool) {
        let stats = FrameStats::of(luma);
        self.last = Some(stats);
        if !stats.usable() || self.len() >= MAX_FRAMES {
            return (stats, false);
        }
        let mut digest = sha256(luma);
        let taken = !self.digests[..self.len()].contains(&digest);
        if taken {
            self.digests[self.len()] = digest;
            self.len += 1;
        }
        digest.zeroize();
        (stats, taken)
    }

    /// Costs a SHA-256 of the frame. Whether `luma` is a frame already
    /// taken, byte for byte.
    pub fn repeats(&self, luma: &[u8]) -> bool {
        let mut digest = sha256(luma);
        let seen = self.digests[..self.len()].contains(&digest);
        digest.zeroize();
        seen
    }

    /// Frames taken.
    pub fn len(&self) -> usize {
        usize::from(self.len)
    }

    /// Whether no frame has been taken.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The last frame's statistics, taken or refused.
    pub fn last(&self) -> Option<FrameStats> {
        self.last
    }

    /// Forgets every frame.
    pub fn clear(&mut self) {
        self.zeroize();
    }

    /// Frames needed for `strength`: [`CAMERA_FRAMES_128`] per 128
    /// bits, rounded up, which is 3 at 128 bits and
    /// [`CAMERA_FRAMES_256`] at 256 — 4, 5 and 6 in between.
    pub fn needed(strength: Strength) -> usize {
        (CAMERA_FRAMES_128 * strength.bits()).div_ceil(128)
    }

    /// Whether enough frames are in for `strength`.
    pub fn is_enough(&self, strength: Strength) -> bool {
        self.len() >= Self::needed(strength)
    }

    /// SHA-256 over the frames' digests, in order.
    pub fn commitment(&self) -> [u8; 32] {
        let mut buf = [0u8; MAX_FRAMES * 32];
        for (i, d) in self.digests[..self.len()].iter().enumerate() {
            buf[i * 32..(i + 1) * 32].copy_from_slice(d);
        }
        let h = sha256(&buf[..self.len() * 32]);
        buf.zeroize();
        h
    }

    /// The commitment truncated to the strength.
    pub fn entropy(&self, strength: Strength) -> Result<RawEntropy, Error> {
        if !self.is_enough(strength) {
            return Err(Error::TooFew {
                have: self.len(),
                need: Self::needed(strength),
            });
        }
        let mut hash = self.commitment();
        let e = RawEntropy::new(&hash[..strength.bytes()]);
        hash.zeroize();
        Ok(e)
    }

    /// The sanity flags for `strength`: a frame is a picture, and the
    /// only thing to say about a run of them is whether there are
    /// enough.
    pub fn warnings(&self, strength: Strength) -> Warnings {
        Warnings {
            too_few: !self.is_enough(strength),
            ..Warnings::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;
    use crate::known::{self, bytes, count, strength};

    /// Invariant: A covered lens is refused, and frames taken hash in order to the camera vectors' commitment and entropy.
    /// Regression: The digests are hashed in another order, or a frame of too few values is counted.
    /// Owner: domain
    ///
    /// The known answers are `tools/vectors/camera/`, whose README writes
    /// out the procedure and a few lines of Python that reproduce them.
    #[test]
    fn a_covered_lens_is_refused_and_frames_hash_in_order() {
        let v = known::json(known::CAMERA);
        // A covered lens, one value, is refused; a gradient of 32 values,
        // the least a frame may carry, is taken.
        let mut c = CameraNoise::new();
        for one in v["frames"].as_array().expect("single frames") {
            let frame = bytes(&one["frame"]);
            let (stats, taken) = c.push(&frame);
            assert_eq!(Some(taken), one["taken"].as_bool());
            assert_eq!(Some(u64::from(stats.distinct)), one["distinct"].as_u64());
            if !taken {
                assert!(c.is_empty());
            }
        }

        // Three frames of 512 bytes, frame f's byte i (7i + 3f) mod 256.
        let case = &v["vectors"][0];
        let mut c = CameraNoise::new();
        for f in case["frames"].as_array().expect("frames") {
            assert!(c.push(&bytes(f)).1);
        }
        assert_eq!(c.len(), 3);
        let at = strength(&case["strength"]);
        // SHA-256 over the frames' SHA-256 digests, in order.
        assert_eq!(c.commitment()[..], bytes(&case["commitment"])[..]);
        assert_eq!(
            c.entropy(at).unwrap().as_bytes(),
            &bytes(&case["entropy"])[..]
        );
        let few = &case["too_few"];
        assert_eq!(
            c.entropy(strength(&few["strength"])).err(),
            Some(Error::TooFew {
                have: count(&few["have"]),
                need: count(&few["need"]),
            })
        );
    }

    /// Invariant: The same frame handed over twice is counted once.
    /// Regression: A frame's digest is not compared with those taken, so a stalled camera fills the count with one picture.
    /// Owner: domain
    ///
    /// As a stalled driver or a still virtual camera does.
    #[test]
    fn a_frame_already_taken_is_refused() {
        let mut c = CameraNoise::new();
        let frame: [u8; 512] = core::array::from_fn(|i| (i * 7) as u8);
        assert!(c.push(&frame).1);
        assert!(c.repeats(&frame));
        let (stats, taken) = c.push(&frame);
        assert!(!taken && stats.usable());
        assert_eq!(c.len(), 1);
        let other: [u8; 512] = core::array::from_fn(|i| (i * 7 + 1) as u8);
        assert!(!c.repeats(&other));
        assert!(c.push(&other).1);
        assert_eq!(c.len(), 2);
    }
}

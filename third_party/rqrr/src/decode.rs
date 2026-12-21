use std::io::Write;
use std::mem;

use zeroize::Zeroize;

use crate::galois::GF256;
use crate::version_db::{RSParameters, VERSION_DATA_BASE};
use crate::{BitGrid, DeQRError, DeQRResult};

pub const MAX_PAYLOAD_SIZE: usize = 8896;

/// Version of a QR Code which determines its size
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Version(pub usize);

impl Version {
    /// Given the grid size, determine the likely grid size
    pub fn from_size(b: usize) -> DeQRResult<Self> {
        let computed_version = b.saturating_sub(17) / 4;

        if computed_version > 0 && computed_version <= 40 {
            Ok(Version(computed_version))
        } else {
            Err(DeQRError::InvalidVersion)
        }
    }

    /// Return the size of a grid of the given version
    pub fn to_size(&self) -> usize {
        self.0 * 4 + 17
    }
}

/// MetaData for a QR grid
///
/// Stores information about the size/version of given grid. Also contains
/// information about the error correction level and bit mask used.
#[derive(Debug, Clone, Copy)]
pub struct MetaData {
    /// The version/size of the grid
    pub version: Version,
    /// the error correction leven, between 0 and 3
    pub ecc_level: u16,
    /// The mask that was used, value between 0 and 7
    pub mask: u16,
}

/// The bit stream contained in the QR Code
#[derive(Clone)]
pub struct RawData {
    /// The bits of the QR Code
    pub data: [u8; MAX_PAYLOAD_SIZE],
    /// Length of the bit stream in bits.
    pub len: usize,
}

/// The bits read off the grid are wiped when the buffer is dropped.
impl Drop for RawData {
    fn drop(&mut self) {
        self.data.zeroize();
    }
}

impl RawData {
    /// Push a new bit into the bit stream
    /// A bit past the buffer is dropped. The largest symbol, version 40,
    /// holds 31,329 cells against this buffer's 71,168 bits, so only a
    /// caller that ignores the version tables can reach the limit, and a
    /// truncated stream fails error correction rather than the process.
    pub fn push(&mut self, bit: bool) {
        if (self.len / 8) >= MAX_PAYLOAD_SIZE {
            return;
        }
        let bitpos = (self.len & 7) as u8;
        let bytepos = self.len >> 3;

        if bit {
            self.data[bytepos] |= 0x80_u8 >> bitpos;
        }
        self.len += 1;
    }
}

#[derive(Clone)]
pub struct CorrectedDataStream {
    data: [u8; MAX_PAYLOAD_SIZE],
    ptr: usize,
    bit_len: usize,
}

/// What a code's data codewords were is wiped when the stream is dropped.
impl Drop for CorrectedDataStream {
    fn drop(&mut self) {
        self.data.zeroize();
    }
}

impl CorrectedDataStream {
    pub fn bits_remaining(&self) -> usize {
        self.bit_len.saturating_sub(self.ptr)
    }

    pub fn take_bits(&mut self, nbits: usize) -> usize {
        let mut ret = 0;
        // A read wider than the accumulator would shift bits out of it.
        // Every caller asks for at most sixteen; a wider ask is clamped
        // rather than fatal.
        let max_len = ::std::cmp::min(
            ::std::cmp::min(self.bits_remaining(), nbits),
            mem::size_of::<usize>() * 8,
        );
        for _ in 0..max_len {
            let b = self.data[self.ptr >> 3];
            let bitpos = self.ptr & 7;
            ret <<= 1;
            if 0 != (b << bitpos) & 0x80 {
                ret |= 1
            }
            self.ptr += 1;
        }

        ret
    }

    /// Read `nbits` bits, or fail if the stream cannot supply them all.
    fn take_bits_checked(&mut self, nbits: usize) -> DeQRResult<usize> {
        if self.bits_remaining() < nbits {
            Err(DeQRError::DataUnderflow)?
        }
        Ok(self.take_bits(nbits))
    }
}

/// Given a grid try to decode and write it to the output writer
///
/// This tries to read the bit patterns from a [Grid](trait.Grid.html), correct
/// errors and/or missing bits and write the result to the output. If successful
/// also returns [MetaData](struct.MetaData.html) of the read grid.
pub fn decode<W>(code: &dyn BitGrid, writer: W) -> DeQRResult<MetaData>
where
    W: Write,
{
    fn _decode(c: &dyn BitGrid) -> DeQRResult<(MetaData, CorrectedDataStream)> {
        let (meta, raw) = get_raw(c, true)?;
        let stream = codestream_ecc(&meta, raw)?;
        Ok((meta, stream))
    }
    let (meta, stream) = match _decode(code) {
        Ok((meta, stream)) => (meta, stream),
        Err(original) => match _decode(&crate::MirroredGrid(code)) {
            Ok((meta, stream)) => (meta, stream),
            Err(_) => return Err(original),
        },
    };

    decode_payload(&meta, stream, writer)?;
    Ok(meta)
}

/// Return extracted metadata and the raw, uncorrected bit stream.
///
/// Optionally, you can keep the stream masked, so the data appears as it was in the image.
pub fn get_raw(code: &dyn BitGrid, remove_masked: bool) -> DeQRResult<(MetaData, RawData)> {
    let meta = read_format(code)?;
    let raw = read_data(code, &meta, remove_masked);
    Ok((meta, raw))
}

fn decode_payload<W>(meta: &MetaData, mut ds: CorrectedDataStream, mut writer: W) -> DeQRResult<()>
where
    W: Write,
{
    while ds.bits_remaining() >= 4 {
        let ty = ds.take_bits(4);
        match ty {
            0 => break,
            1 => decode_numeric(meta, &mut ds, &mut writer),
            2 => decode_alpha(meta, &mut ds, &mut writer),
            4 => decode_byte(meta, &mut ds, &mut writer),
            8 => decode_kanji(meta, &mut ds, &mut writer),
            7 => decode_eci(meta, &mut ds, &mut writer),
            _ => Err(DeQRError::UnknownDataType)?,
        }?;
    }
    Ok(())
}

fn decode_eci<W>(_meta: &MetaData, ds: &mut CorrectedDataStream, mut _writer: W) -> DeQRResult<()>
where
    W: Write,
{
    let mut _eci = ds.take_bits_checked(8)? as u32;
    if _eci & 0xc0 == 0x80 {
        _eci = (_eci << 8) | (ds.take_bits_checked(8)? as u32)
    } else if _eci & 0xe0 == 0xc0 {
        _eci = (_eci << 16) | (ds.take_bits_checked(16)? as u32)
    }
    Ok(())
}

fn decode_kanji<W>(meta: &MetaData, ds: &mut CorrectedDataStream, mut writer: W) -> DeQRResult<()>
where
    W: Write,
{
    let nbits = match meta.version {
        Version(0..=9) => 8,
        Version(10..=26) => 10,
        _ => 12,
    };

    let count = ds.take_bits_checked(nbits)?;
    if ds.bits_remaining() < count * 13 {
        Err(DeQRError::DataUnderflow)?
    }

    for _ in 0..count {
        let d = ds.take_bits(13);
        let ms_b = d / 0xc0;
        let ls_b = d % 0xc0;
        let intermediate = (ms_b << 8) | ls_b;
        let sjw = if intermediate + 0x8140 <= 0x9ffc {
            /* bytes are in the range 0x8140 to 0x9FFC */
            (intermediate + 0x8140) as u16
        } else {
            (intermediate + 0xc140) as u16
        };
        writer
            .write_all(&[(sjw >> 8) as u8, (sjw & 0xff) as u8])
            .map_err(|_| DeQRError::IoError)?;
    }
    Ok(())
}

fn decode_byte<W>(meta: &MetaData, ds: &mut CorrectedDataStream, mut writer: W) -> DeQRResult<()>
where
    W: Write,
{
    let nbits = match meta.version {
        Version(0..=9) => 8,
        _ => 16,
    };

    let count = ds.take_bits_checked(nbits)?;
    if ds.bits_remaining() < count * 8 {
        Err(DeQRError::DataUnderflow)?;
    }

    for _ in 0..count {
        let buf = &[ds.take_bits(8) as u8];
        writer.write_all(buf).map_err(|_| DeQRError::IoError)?;
    }
    Ok(())
}

fn decode_alpha<W>(meta: &MetaData, ds: &mut CorrectedDataStream, mut writer: W) -> DeQRResult<()>
where
    W: Write,
{
    let nbits = match meta.version {
        Version(0..=9) => 9,
        Version(10..=26) => 11,
        _ => 13,
    };
    let mut count = ds.take_bits_checked(nbits)?;
    let mut buf = [0; 2];

    while count >= 2 {
        alpha_tuple(&mut buf, ds, 11, 2)?;
        writer.write_all(&buf[..]).map_err(|_| DeQRError::IoError)?;
        count -= 2;
    }

    if count == 1 {
        alpha_tuple(&mut buf, ds, 6, 1)?;
        writer
            .write_all(&buf[..1])
            .map_err(|_| DeQRError::IoError)?;
    }

    Ok(())
}

fn alpha_tuple(
    buf: &mut [u8; 2],
    ds: &mut CorrectedDataStream,
    nbits: usize,
    digits: usize,
) -> DeQRResult<()> {
    let mut tuple = ds.take_bits_checked(nbits)?;
    // 45 to the power of `digits` and above is no pair or character of
    // the alphabet: refuse it rather than wrap it onto other characters.
    if tuple >= 45usize.pow(digits as u32) {
        return Err(DeQRError::DataOverflow);
    }
    for i in (0..digits).rev() {
        const ALPHA_MAP: &[u8; 46] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:\x00";
        buf[i] = ALPHA_MAP[tuple % 45];
        tuple /= 45;
    }
    Ok(())
}

fn decode_numeric<W>(meta: &MetaData, ds: &mut CorrectedDataStream, mut writer: W) -> DeQRResult<()>
where
    W: Write,
{
    let nbits = match meta.version {
        Version(0..=9) => 10,
        Version(10..=26) => 12,
        _ => 14,
    };

    let mut count = ds.take_bits_checked(nbits)?;
    let mut buf = [0; 3];
    while count >= 3 {
        numeric_tuple(&mut buf, ds, 10, 3)?;
        writer.write_all(&buf[..]).map_err(|_| DeQRError::IoError)?;
        count -= 3;
    }

    if count == 2 {
        numeric_tuple(&mut buf, ds, 7, 2)?;
        writer
            .write_all(&buf[..2])
            .map_err(|_| DeQRError::IoError)?;
        count -= 2;
    }
    if count == 1 {
        numeric_tuple(&mut buf, ds, 4, 1)?;
        writer
            .write_all(&buf[..1])
            .map_err(|_| DeQRError::IoError)?;
    }

    Ok(())
}

fn numeric_tuple(
    buf: &mut [u8; 3],
    ds: &mut CorrectedDataStream,
    nbits: usize,
    digits: usize,
) -> DeQRResult<()> {
    let mut tuple = ds.take_bits_checked(nbits)?;
    // A group of `digits` digits is below 10 to that power; a larger value
    // is no digits at all: refuse it rather than wrap it onto other digits.
    if tuple >= 10usize.pow(digits as u32) {
        return Err(DeQRError::DataOverflow);
    }
    for i in (0..digits).rev() {
        buf[i] = (tuple % 10) as u8 + b'0';
        tuple /= 10;
    }
    Ok(())
}

fn codestream_ecc(meta: &MetaData, ds: RawData) -> DeQRResult<CorrectedDataStream> {
    let mut out = CorrectedDataStream {
        data: [0; MAX_PAYLOAD_SIZE],
        ptr: 0,
        bit_len: 0,
    };

    let ver = &VERSION_DATA_BASE[meta.version.0];
    let sb_ecc = &ver.ecc[meta.ecc_level as usize];
    let lb_ecc = RSParameters {
        bs: sb_ecc.bs + 1,
        dw: sb_ecc.dw + 1,
        ns: sb_ecc.ns,
    };

    let lb_count = (ver.data_bytes - sb_ecc.bs * sb_ecc.ns) / (sb_ecc.bs + 1);
    let bc = lb_count + sb_ecc.ns;
    let ecc_offset = sb_ecc.dw * bc + lb_count;

    let mut dst_offset = 0;
    for i in 0..bc {
        let ecc = if i < sb_ecc.ns { sb_ecc } else { &lb_ecc };
        let dst = &mut out.data[dst_offset..(dst_offset + ecc.bs)];
        let num_ec = ecc.bs - ecc.dw;
        #[allow(clippy::needless_range_loop)]
        for j in 0..sb_ecc.dw {
            dst[j] = ds.data[j * bc + i];
        }
        // A long block carries exactly one more data codeword than a short
        // one. Once the short blocks have run out, interleaving skips them, so
        // those final codewords sit in a compact run right after the common
        // columns rather than in a column of their own.
        if ecc.dw > sb_ecc.dw {
            dst[sb_ecc.dw] = ds.data[sb_ecc.dw * bc + (i - sb_ecc.ns)];
        }
        for j in 0..num_ec {
            dst[ecc.dw + j] = ds.data[ecc_offset + j * bc + i];
        }
        correct_block(dst, ecc)?;

        dst_offset += ecc.dw;
    }

    out.bit_len = dst_offset * 8;
    Ok(out)
}

fn correct_block(block: &mut [u8], ecc: &RSParameters) -> DeQRResult<()> {
    // A block with no error correction codewords cannot be corrected.
    // Every entry in the version tables has some; a caller's own
    // parameters might not.
    if ecc.bs <= ecc.dw {
        return Err(DeQRError::DataEcc);
    }

    let npar = ecc.bs - ecc.dw;
    let mut sigma_deriv = [GF256::ZERO; 64];

    // Calculate syndromes. If all 0 there is nothing to do.
    let s = match block_syndromes(&block[..ecc.bs], npar) {
        Ok(_) => return Ok(()),
        Err(s) => s,
    };

    let sigma = berlekamp_massey(&s, npar);
    /* Compute derivative of sigma */
    for i in (1..64).step_by(2) {
        sigma_deriv[i - 1] = sigma[i];
    }

    /* Compute error evaluator polynomial */
    let omega = eloc_poly(&s, &sigma, npar - 1);

    /* Find error locations and magnitudes */
    for i in 0..ecc.bs {
        let xinv = GF256::GENERATOR.pow(255 - i);
        if poly_eval(&sigma, xinv) == GF256::ZERO {
            let sd_x = poly_eval(&sigma_deriv, xinv);
            let omega_x = poly_eval(&omega, xinv);
            if sd_x == GF256::ZERO {
                return Err(DeQRError::DataEcc);
            }
            let error = omega_x / sd_x;
            block[ecc.bs - i - 1] = (GF256(block[ecc.bs - i - 1]) + error).0;
        }
    }

    match block_syndromes(&block[..ecc.bs], npar) {
        Ok(_) => Ok(()),
        Err(_) => Err(DeQRError::DataEcc),
    }
}
/* ***********************************************************************
 * Code stream error correction
 *
 * Generator polynomial for GF(2^8) is x^8 + x^4 + x^3 + x^2 + 1
 */
fn block_syndromes(block: &[u8], npar: usize) -> Result<[GF256; 64], [GF256; 64]> {
    let mut nonzero: bool = false;
    let mut s = [GF256::ZERO; 64];

    #[allow(clippy::needless_range_loop)]
    for i in 0..npar {
        for j in 0..block.len() {
            let c = GF256(block[block.len() - 1 - j]);
            s[i] += c * GF256::GENERATOR.pow(i * j);
        }
        if s[i] != GF256::ZERO {
            nonzero = true;
        }
    }
    if nonzero {
        Err(s)
    } else {
        Ok(s)
    }
}

fn poly_eval(s: &[GF256; 64], x: GF256) -> GF256 {
    let mut sum = GF256::ZERO;
    let mut x_pow = GF256::ONE;

    #[allow(clippy::needless_range_loop)]
    for i in 0..64 {
        sum += s[i] * x_pow;
        x_pow *= x;
    }
    sum
}

fn eloc_poly(s: &[GF256; 64], sigma: &[GF256; 64], npar: usize) -> [GF256; 64] {
    let mut omega = [GF256::ZERO; 64];
    for i in 0..npar {
        let a = sigma[i];
        for j in 0..(npar - i) {
            let b = s[j + 1];
            omega[i + j] += a * b;
        }
    }
    omega
}
/* ***********************************************************************
 * Berlekamp-Massey algorithm for finding error locator polynomials.
 */
fn berlekamp_massey(s: &[GF256; 64], n: usize) -> [GF256; 64] {
    let mut ts: [GF256; 64] = [GF256::ZERO; 64];
    let mut cs: [GF256; 64] = [GF256::ZERO; 64];
    let mut bs: [GF256; 64] = [GF256::ZERO; 64];
    let mut l: usize = 0;
    let mut m: usize = 1;
    let mut b = GF256::ONE;
    bs[0] = GF256::ONE;
    cs[0] = GF256::ONE;

    for n in 0..n {
        let mut d = s[n];

        // Calculate in GF(p):
        // d = s[n] + \Sum_{i=1}^{l} c[i] * s[n - i]
        for i in 1..=l {
            d += cs[i] * s[n - i];
        }
        // Pre-calculate d * b^-1 in GF(p)
        let mult = d / b;

        if d == GF256::ZERO {
            m += 1
        } else if l * 2 <= n {
            ts.copy_from_slice(&cs);
            poly_add(&mut cs, &bs, mult, m);
            bs.copy_from_slice(&ts);
            l = n + 1 - l;
            b = d;
            m = 1
        } else {
            poly_add(&mut cs, &bs, mult, m);
            m += 1
        }
    }
    cs
}
/* ***********************************************************************
 * Polynomial operations
 */
fn poly_add(dst: &mut [GF256; 64], src: &[GF256; 64], c: GF256, shift: usize) {
    if c == GF256::ZERO {
        return;
    }

    #[allow(clippy::needless_range_loop)]
    for i in 0..64 {
        let p = i + shift;
        if p >= 64 {
            break;
        }
        let v = src[i];
        dst[p] += v * c;
    }
}

/// Reads the code in the "zigzag" pattern, optionally removing the mask
fn read_data(code: &dyn BitGrid, meta: &MetaData, remove_mask: bool) -> RawData {
    let mut ds = RawData {
        data: [0; MAX_PAYLOAD_SIZE],
        len: 0,
    };

    let mut y = code.size() - 1;
    let mut x = code.size() - 1;
    let mut neg_dir = true;

    while x > 0 {
        if x == 6 {
            x -= 1;
        }
        if !reserved_cell(meta.version, y, x) {
            ds.push(read_bit(code, meta, y, x, remove_mask));
        }
        if !reserved_cell(meta.version, y, x - 1) {
            ds.push(read_bit(code, meta, y, x - 1, remove_mask));
        }

        let (new_y, new_neg_dir) = match (y, neg_dir) {
            (0, true) => {
                x = x.saturating_sub(2);
                (0, false)
            }
            (y, false) if y == code.size() - 1 => {
                x = x.saturating_sub(2);
                (code.size() - 1, true)
            }
            (y, true) => (y - 1, true),
            (y, false) => (y + 1, false),
        };

        y = new_y;
        neg_dir = new_neg_dir;
    }

    ds
}

// The read_bit() function can optionally consider the mask.
// This allows bits to be read as they appear "physically" in the QR code or with the mask removed, reflecting the actual code.
fn read_bit(code: &dyn BitGrid, meta: &MetaData, y: usize, x: usize, remove_mask: bool) -> bool {
    let mut v = code.bit(y, x) as u8;
    if remove_mask && mask_bit(meta.mask, y, x) {
        v ^= 1
    }

    v != 0
}

fn mask_bit(mask: u16, y: usize, x: usize) -> bool {
    match mask & 7 {
        0 => 0 == (y + x) % 2,
        1 => 0 == y % 2,
        2 => 0 == x % 3,
        3 => 0 == (y + x) % 3,
        4 => 0 == ((y / 2) + (x / 3)) % 2,
        5 => 0 == ((y * x) % 2 + (y * x) % 3),
        6 => 0 == ((y * x) % 2 + (y * x) % 3) % 2,
        // The mask is three bits of the format information, so this is
        // mask 7 and nothing else. Upstream panicked here instead.
        _ => 0 == ((y * x) % 3 + (y + x) % 2) % 2,
    }
}

fn reserved_cell(version: Version, i: usize, j: usize) -> bool {
    let ver = &VERSION_DATA_BASE[version.0];
    let size = version.0 * 4 + 17;

    /* Finder + format: top left */
    if i < 9 && j < 9 {
        return true;
    }

    /* Finder + format: bottom left */
    if i + 8 >= size && j < 9 {
        return true;
    }

    /* Finder + format: top right */
    if i < 9 && j + 8 >= size {
        return true;
    }

    /* Exclude timing patterns */
    if i == 6 || j == 6 {
        return true;
    }

    /* Exclude version info, if it exists. Version info sits adjacent to
     * the top-right and bottom-left finders in three rows, bounded by
     * the timing pattern.
     */
    if version.0 >= 7 {
        #[allow(clippy::if_same_then_else)]
        if i < 6 && j + 11 >= size {
            return true;
        } else if i + 11 >= size && j < 6 {
            return true;
        }
    }

    /* Exclude alignment patterns */
    let mut ai = None;
    let mut aj = None;

    let mut len = 0;
    for (a, &pattern) in ver.apat.iter().take_while(|&&x| x != 0).enumerate() {
        len = a;
        if pattern.abs_diff(i) < 3 {
            ai = Some(a)
        }
        if pattern.abs_diff(j) < 3 {
            aj = Some(a)
        }
    }

    match (ai, aj) {
        (Some(x), Some(y)) if x == len && y == len => true,
        (Some(x), Some(_)) if 0 < x && x < len => true,
        (Some(_), Some(x)) if 0 < x && x < len => true,
        _ => false,
    }
}

/// The 32 valid 15-bit format codewords, unmasked.
///
/// Five bits of format data followed by the remainder of that data,
/// shifted up ten places, modulo the BCH generator x^10 + x^8 + x^5 +
/// x^4 + x^2 + x + 1.
const FORMAT_GENERATOR: u16 = 0b101_0011_0111;

const FORMAT_CODEWORDS: [u16; 32] = {
    let mut words = [0u16; 32];
    let mut data = 0usize;
    while data < 32 {
        let shifted = (data as u16) << 10;
        let mut rem = shifted;
        let mut bit = 14;
        loop {
            if rem & (1 << bit) != 0 {
                rem ^= FORMAT_GENERATOR << (bit - 10);
            }
            if bit == 10 {
                break;
            }
            bit -= 1;
        }
        words[data] = shifted | (rem & 0x3ff);
        data += 1;
    }
    words
};

/// Correct the 15-bit format information, or fail.
///
/// The code is BCH(15, 5) with a minimum distance of 7, so a word within
/// three bits of a valid codeword is within three bits of exactly one of
/// them, and the nearest codeword is the answer. Upstream ran
/// Berlekamp-Massey over a second Galois field, GF(2^4), to reach the
/// same result.
fn correct_format(word: u16) -> DeQRResult<u16> {
    let mut best = 0;
    let mut best_distance = u32::MAX;
    for codeword in FORMAT_CODEWORDS {
        let distance = ((word ^ codeword) & 0x7fff).count_ones();
        if distance < best_distance {
            best_distance = distance;
            best = codeword;
        }
    }

    if best_distance <= 3 {
        Ok(best)
    } else {
        Err(DeQRError::FormatEcc)
    }
}

fn read_format(code: &dyn BitGrid) -> DeQRResult<MetaData> {
    let mut format = 0;

    // Try first location
    const XS: [usize; 15] = [8, 8, 8, 8, 8, 8, 8, 8, 7, 5, 4, 3, 2, 1, 0];
    const YS: [usize; 15] = [0, 1, 2, 3, 4, 5, 7, 8, 8, 8, 8, 8, 8, 8, 8];
    for i in (0..15).rev() {
        format = (format << 1) | code.bit(YS[i], XS[i]) as u16;
    }
    format ^= 0x5412;

    // Check format, try other location if needed
    let verified_format = correct_format(format).or_else(|_| {
        let mut format = 0;
        for i in 0..7 {
            format = (format << 1) | code.bit(code.size() - 1 - i, 8) as u16;
        }
        for i in 0..8 {
            format = (format << 1) | code.bit(8, code.size() - 8 + i) as u16;
        }
        format ^= 0x5412;
        correct_format(format)
    })?;

    let fdata = verified_format >> 10;
    let ecc_level = fdata >> 3;
    let mask = fdata & 7;
    let version = Version::from_size(code.size())?;

    Ok(MetaData {
        version,
        ecc_level,
        mask,
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: Each of the eight masks turns over the modules the standard says.
    /// Regression: The formula of a mask few codes use is changed, so those codes no longer read.
    /// Owner: domain
    #[test]
    fn each_mask_pattern_is_the_standards() {
        // The top left 7 by 7 modules, row by row, of masks 0 to 7.
        #[rustfmt::skip]
        let patterns = [
            ["1010101", "0101010", "1010101", "0101010", "1010101", "0101010", "1010101"],
            ["1111111", "0000000", "1111111", "0000000", "1111111", "0000000", "1111111"],
            ["1001001", "1001001", "1001001", "1001001", "1001001", "1001001", "1001001"],
            ["1001001", "0010010", "0100100", "1001001", "0010010", "0100100", "1001001"],
            ["1110001", "1110001", "0001110", "0001110", "1110001", "1110001", "0001110"],
            ["1111111", "1000001", "1001001", "1010101", "1001001", "1000001", "1111111"],
            ["1111111", "1110001", "1101101", "1010101", "1011011", "1000111", "1111111"],
            ["1010101", "0001110", "1000111", "0101010", "1110001", "0111000", "1010101"],
        ];
        for (mask, rows) in (0..).zip(patterns) {
            for (y, row) in rows.iter().enumerate() {
                for (x, module) in row.bytes().enumerate() {
                    assert_eq!(mask_bit(mask, y, x), module == b'1', "mask {mask} at {y}, {x}");
                }
            }
        }
    }

    /// Systematic Reed-Solomon encode, producing the `npar` error correction
    /// codewords that follow `data` in a block. Uses the same generator roots
    /// (alpha^0 .. alpha^(npar - 1)) that `block_syndromes` evaluates at.
    fn rs_encode(data: &[u8], npar: usize) -> Vec<u8> {
        let mut gen = vec![GF256::ONE];
        for i in 0..npar {
            let root = GF256::GENERATOR.pow(i);
            gen.push(GF256::ZERO);
            for j in (1..gen.len()).rev() {
                let carry = gen[j - 1] * root;
                gen[j] += carry;
            }
        }

        let mut rem: Vec<GF256> = data.iter().map(|&b| GF256(b)).collect();
        rem.resize(data.len() + npar, GF256::ZERO);
        for i in 0..data.len() {
            let coeff = rem[i];
            if coeff == GF256::ZERO {
                continue;
            }
            for (j, &g) in gen.iter().enumerate() {
                rem[i + j] += g * coeff;
            }
        }
        rem[data.len()..].iter().map(|g| g.0).collect()
    }

    /// Build the symbol at this version and error correction level, damage
    /// one long block by exactly as many codewords as its error correction can
    /// repair, and check that every data codeword comes back in order.
    fn check_damaged_long_block(version: usize, ecc_level: u16) {
        let meta = MetaData {
            version: Version(version),
            ecc_level,
            mask: 0,
        };
        let ver = &VERSION_DATA_BASE[version];
        let sb_ecc = &ver.ecc[ecc_level as usize];
        let lb_count = (ver.data_bytes - sb_ecc.bs * sb_ecc.ns) / (sb_ecc.bs + 1);
        let bc = sb_ecc.ns + lb_count;
        let npar = sb_ecc.bs - sb_ecc.dw;

        // Build every block, each data codeword distinguishable from its
        // neighbours, and give each block its real error correction codewords.
        let mut data = Vec::new();
        let mut ecc = Vec::new();
        for i in 0..bc {
            let dw = if i < sb_ecc.ns {
                sb_ecc.dw
            } else {
                sb_ecc.dw + 1
            };
            let block: Vec<u8> = (0..dw).map(|j| (i * 251 + j * 97 + 1) as u8).collect();
            ecc.push(rs_encode(&block, npar));
            data.push(block);
        }

        // Interleave per ISO/IEC 18004 section 8.6: one data codeword from
        // every block in turn, skipping blocks that have run out - so the long
        // blocks' final data codewords form a compact run at the end of the
        // data codewords - then the same over the error correction codewords.
        // Note where the first long block's codewords land as we go.
        let mut raw = RawData {
            data: [0; MAX_PAYLOAD_SIZE],
            len: 0,
        };
        let mut target = Vec::new();
        let mut pos = 0;
        for j in 0..=sb_ecc.dw {
            for (i, block) in data.iter().enumerate() {
                if j < block.len() {
                    if i == sb_ecc.ns {
                        target.push(pos);
                    }
                    raw.data[pos] = block[j];
                    pos += 1;
                }
            }
        }
        for j in 0..npar {
            for (i, block) in ecc.iter().enumerate() {
                if i == sb_ecc.ns {
                    target.push(pos);
                }
                raw.data[pos] = block[j];
                pos += 1;
            }
        }
        assert_eq!(pos, ver.data_bytes);
        raw.len = pos * 8;

        // Damage that block up to - but not past - what it can repair.
        for &p in &target[..npar / 2] {
            raw.data[p] ^= 0xff;
        }

        let out = codestream_ecc(&meta, raw).unwrap_or_else(|e| {
            panic!("version {version} level {ecc_level} damaged to its limit: {e:?}")
        });
        let expected: Vec<u8> = data.concat();
        assert_eq!(out.bit_len, expected.len() * 8);
        assert_eq!(
            &out.data[..expected.len()],
            &expected[..],
            "version {version} level {ecc_level}"
        );
    }

    /// Invariant: A code whose blocks come in two sizes is put together in order and repaired up to its limit, at every version and level that has them.
    /// Regression: The long blocks' extra codeword is looked for in the wrong place, so a damaged code reads wrong or not at all.
    /// Owner: domain
    #[test]
    fn test_deinterleave_mixed_block_sizes() {
        // Every version and error correction level whose blocks come in two
        // sizes, so that the long blocks each carry one extra data codeword.
        // Version 7-Q, for example, has 2 blocks of (32, 14) and 4 of (33, 15).
        let mut checked = 0;
        for version in 1..VERSION_DATA_BASE.len() {
            for ecc_level in 0..4 {
                let ver = &VERSION_DATA_BASE[version];
                let sb_ecc = &ver.ecc[ecc_level as usize];
                if (ver.data_bytes - sb_ecc.bs * sb_ecc.ns) / (sb_ecc.bs + 1) > 0 {
                    check_damaged_long_block(version, ecc_level);
                    checked += 1;
                }
            }
        }
        // 128 of the 160 version/level combinations have two block sizes.
        assert_eq!(checked, 128);
    }
    /// The `nbits` wide big endian representation of `value`, one entry per bit.
    fn bits_of(value: usize, nbits: usize) -> Vec<u8> {
        (0..nbits)
            .map(|i| ((value >> (nbits - 1 - i)) & 1) as u8)
            .collect()
    }

    /// A corrected stream holding exactly `bits` and nothing more.
    fn stream_of(bits: &[u8]) -> CorrectedDataStream {
        let mut ds = CorrectedDataStream {
            data: [0; MAX_PAYLOAD_SIZE],
            ptr: 0,
            bit_len: bits.len(),
        };
        for (i, &bit) in bits.iter().enumerate() {
            if bit != 0 {
                ds.data[i >> 3] |= 0x80 >> (i & 7);
            }
        }
        ds
    }

    /// Invariant: A code that ends inside a segment's character count is refused, in each of the four modes.
    /// Regression: The missing bits are read as zeros, so a code cut short reads as a whole one with less in it.
    /// Owner: domain
    #[test]
    fn test_truncated_count_indicator() {
        let meta = MetaData {
            version: Version(1),
            ecc_level: 0,
            mask: 0,
        };

        // A mode indicator followed by a character count indicator one bit
        // short of complete, for each of the four data modes. At version 1 the
        // counts are 10, 9, 8 and 8 bits wide respectively.
        for (mode, nbits) in [(1, 10), (2, 9), (4, 8), (8, 8)] {
            let mut bits = bits_of(mode, 4);
            bits.extend(bits_of(0, nbits - 1));

            let mut out = Vec::new();
            assert_eq!(
                decode_payload(&meta, stream_of(&bits), &mut out),
                Err(DeQRError::DataUnderflow),
                "mode {mode} accepted a truncated character count indicator"
            );
        }
    }

    /// Invariant: A segment of no characters that ends the code is read.
    /// Regression: The check for a count cut short refuses one that ends on the code's last bit.
    /// Owner: domain
    #[test]
    fn test_count_indicator_ends_stream() {
        let meta = MetaData {
            version: Version(1),
            ecc_level: 0,
            mask: 0,
        };

        // The stream ends on the last bit of the count indicator. That is a
        // complete - if empty - segment and must still decode.
        let mut bits = bits_of(4, 4);
        bits.extend(bits_of(0, 8));

        let mut out = Vec::new();
        decode_payload(&meta, stream_of(&bits), &mut out).expect("a complete count indicator");
        assert!(out.is_empty());
    }

    /// Decode one numeric or alphanumeric segment at version 1 whose data is
    /// `groups`, each a value and its width in bits.
    fn decode_groups(mode: usize, count: usize, groups: &[(usize, usize)]) -> (DeQRResult<()>, Vec<u8>) {
        let meta = MetaData {
            version: Version(1),
            ecc_level: 0,
            mask: 0,
        };
        let mut bits = bits_of(mode, 4);
        bits.extend(bits_of(count, if mode == 1 { 10 } else { 9 }));
        for &(value, width) in groups {
            bits.extend(bits_of(value, width));
        }
        let mut out = Vec::new();
        let r = decode_payload(&meta, stream_of(&bits), &mut out);
        (r, out)
    }

    /// Invariant: A group of digits over the largest it can hold is refused, and the largest reads.
    /// Regression: A numeric group above its range decodes as other digits (main 5e5913398).
    /// Owner: domain
    #[test]
    fn numeric_groups_above_their_range_are_refused() {
        // 3 digits in 10 bits, 2 in 7, 1 in 4: the largest valid value of
        // each decodes, the next value up is refused.
        for (count, width, max, text) in [(3, 10, 999, "999"), (2, 7, 99, "99"), (1, 4, 9, "9")] {
            let (r, out) = decode_groups(1, count, &[(max, width)]);
            assert_eq!(r, Ok(()));
            assert_eq!(out, text.as_bytes());
            for value in max + 1..1 << width {
                let (r, _) = decode_groups(1, count, &[(value, width)]);
                assert_eq!(r, Err(DeQRError::DataOverflow), "{width}-bit numeric group {value}");
            }
        }
    }

    /// Invariant: An alphanumeric pair or single over the largest it can hold is refused, and the largest reads.
    /// Regression: An alphanumeric pair above its range decodes as other characters (main 5e5913398).
    /// Owner: domain
    #[test]
    fn alphanumeric_groups_above_their_range_are_refused() {
        // A pair in 11 bits (largest 44 * 45 + 44 = 2024, the
        // alphabet's last character twice), a single in 6 bits (largest 44).
        for (count, width, max, text) in [(2, 11, 2024, "::"), (1, 6, 44, ":")] {
            let (r, out) = decode_groups(2, count, &[(max, width)]);
            assert_eq!(r, Ok(()));
            assert_eq!(out, text.as_bytes());
            for value in max + 1..1 << width {
                let (r, _) = decode_groups(2, count, &[(value, width)]);
                assert_eq!(r, Err(DeQRError::DataOverflow), "{width}-bit alphanumeric group {value}");
            }
        }
    }

    /// Invariant: The level and mask of a code read right with up to three of their bits flipped, for all 32 of the standard's table.
    /// Regression: A step of the correction is changed, so a smudge at a corner square makes a code read under another mask.
    /// Owner: domain
    #[test]
    fn format_information_is_corrected_up_to_three_flipped_bits() {
        // ISO/IEC 18004 Table C.1: the 32 format sequences as they are
        // placed in the symbol, masked with 101010000010010.
        const TABLE_C1: [u16; 32] = [
            0b111011111000100, 0b111001011110011, 0b111110110101010, 0b111100010011101,
            0b110011000101111, 0b110001100011000, 0b110110001000001, 0b110100101110110,
            0b101010000010010, 0b101000100100101, 0b101111001111100, 0b101101101001011,
            0b100010111111001, 0b100000011001110, 0b100111110010111, 0b100101010100000,
            0b011010101011111, 0b011000001101000, 0b011111100110001, 0b011101000000110,
            0b010010010110100, 0b010000110000011, 0b010111011011010, 0b010101111101101,
            0b001011010001001, 0b001001110111110, 0b001110011100111, 0b001100111010000,
            0b000011101100010, 0b000001001010101, 0b000110100001100, 0b000100000111011,
        ];
        for (data, &placed) in TABLE_C1.iter().enumerate() {
            let word = placed ^ 0x5412;
            // The table lists levels L, M, Q, H, whose bits are 01, 00, 11, 10.
            let level_bits = [1u16, 0, 3, 2][data / 8];
            assert_eq!(word >> 10, level_bits << 3 | (data % 8) as u16, "table row {data}");
            for a in 0..15 {
                assert_eq!(correct_format(word ^ (1 << a)), Ok(word));
                for b in a + 1..15 {
                    assert_eq!(correct_format(word ^ (1 << a) ^ (1 << b)), Ok(word));
                    for c in b + 1..15 {
                        assert_eq!(correct_format(word ^ (1 << a) ^ (1 << b) ^ (1 << c)), Ok(word));
                    }
                }
            }
        }
    }

    /// Invariant: Kanji characters read as the Shift JIS bytes the standard's two examples give.
    /// Regression: The second range of characters is put back with the first one's offset.
    /// Owner: domain
    #[test]
    fn kanji_reads_as_the_standards_examples() {
        let meta = MetaData {
            version: Version(1),
            ecc_level: 0,
            mask: 0,
        };
        // ISO/IEC 18004, "Kanji mode": 935F is packed as 0D9F, E4AA as 1AAA.
        let mut bits = bits_of(8, 4);
        bits.extend(bits_of(2, 8));
        bits.extend(bits_of(0x0d9f, 13));
        bits.extend(bits_of(0x1aaa, 13));
        let mut out = Vec::new();
        assert_eq!(decode_payload(&meta, stream_of(&bits), &mut out), Ok(()));
        assert_eq!(out, [0x93, 0x5f, 0xe4, 0xaa]);
    }

    /// Invariant: The text after a mark of its character set is read whole, whether the mark is one, two or three bytes long.
    /// Regression: A longer mark is taken for a short one, so the rest of it is read as the text's mode and length.
    /// Owner: domain
    #[test]
    fn text_after_a_character_set_mark_is_read() {
        let meta = MetaData {
            version: Version(1),
            ecc_level: 0,
            mask: 0,
        };
        // UTF-8 is set 26, written in each of the three lengths.
        for mark in [&[26][..], &[0x80, 26], &[0xc0, 0, 26]] {
            let mut bits = bits_of(7, 4);
            for &byte in mark {
                bits.extend(bits_of(byte, 8));
            }
            bits.extend(bits_of(4, 4));
            bits.extend(bits_of(1, 8));
            bits.extend(bits_of(usize::from(b'A'), 8));
            let mut out = Vec::new();
            assert_eq!(decode_payload(&meta, stream_of(&bits), &mut out), Ok(()));
            assert_eq!(out, b"A");
        }
    }
}

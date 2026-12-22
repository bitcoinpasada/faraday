//! The V4L2 camera's frame converters over what a driver hands back: a
//! pixel format, a width, a height and a stride, all the driver's word,
//! then a buffer of any length. `luma`, `chroma` and the two downscales
//! (faraday-camera's, shared with the Windows camera) turn it into the
//! frame the scanner decodes; the decoder under them is `decode_luma` in
//! the root `fuzz/`. The Windows camera has converters of the same shape
//! that this does not cover. The converters are private to
//! `adapters/faraday-v4l2`, so their files are included by path.

#![no_main]

#[path = "../../../adapters/faraday-v4l2/src/abi.rs"]
#[allow(dead_code, missing_docs, unsafe_code)]
mod abi;
#[path = "../../../adapters/faraday-v4l2/src/convert.rs"]
#[allow(dead_code, missing_docs)]
mod convert;

use faraday_camera::scale;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((head, buffer)) = data.split_at_checked(7) else {
        return;
    };
    let format = abi::FORMATS[usize::from(head[0]) % abi::FORMATS.len()];
    let width = usize::from(u16::from_le_bytes([head[1], head[2]]));
    let height = usize::from(u16::from_le_bytes([head[3], head[4]]));
    let stride = usize::from(u16::from_le_bytes([head[5], head[6]]));
    let stride = if stride == 0 {
        convert::packed_stride(format, width).unwrap_or(0)
    } else {
        stride
    };
    let Some(step) = convert::luma_step(format) else {
        return;
    };
    let luma = convert::luma(buffer, width, height, stride, step);
    let chroma = convert::chroma(format, buffer, width, height, stride);
    let factor = scale::scale_factor(width, height, convert::MAX_WIDTH);
    if let Some(luma) = luma {
        let _ = scale::downscale(luma, width, height, factor);
    }
    if let Some(chroma) = chroma {
        let _ = scale::downscale_chroma(chroma, width, height, factor);
    }
});

//! The Camera row of what the Starter reads about this computer (`docs/STARTER.md` §7.1): whether
//! a camera attached now would serve the stick (`docs/HARDWARE.md` §4: a USB video class camera
//! that offers uncompressed frames). Read from descriptors and driver names only: nothing opens a
//! camera. No system call here.

use faraday_port::system::Camera;

/// `INTERFACE`, a USB interface descriptor's type.
const INTERFACE: u8 = 0x04;
/// `CS_INTERFACE`, a class-specific interface descriptor's type.
const CS_INTERFACE: u8 = 0x24;
/// The video class (`CC_VIDEO`).
const VIDEO: u8 = 0x0E;
/// The video streaming subclass (`SC_VIDEOSTREAMING`).
const STREAMING: u8 = 0x02;
/// `VS_FORMAT_UNCOMPRESSED`, a video streaming format of uncompressed frames (YUY2, NV12).
const FORMAT_UNCOMPRESSED: u8 = 0x04;

/// Whether a USB device's descriptors, as sysfs gives them (the device descriptor, then each
/// configuration's), list an uncompressed format in a video streaming interface. A camera that
/// lists only Motion JPEG or frame-based formats (H.264) does not. A descriptor that runs past
/// the end stops the read.
#[cfg_attr(windows, allow(dead_code, reason = "read on Linux, tested everywhere"))]
pub(crate) fn offers_uncompressed(descriptors: &[u8]) -> bool {
    let mut at = 0;
    let mut streaming = false;
    while let Some(&[length, kind, ..]) = descriptors.get(at..at + 2) {
        let length = usize::from(length);
        let Some(one) = descriptors.get(at..at + length).filter(|_| length >= 2) else {
            return false;
        };
        match kind {
            INTERFACE => {
                streaming = one.get(5) == Some(&VIDEO) && one.get(6) == Some(&STREAMING);
            }
            CS_INTERFACE if streaming && one.get(2) == Some(&FORMAT_UNCOMPRESSED) => return true,
            _ => {}
        }
        at += length;
    }
    false
}

/// The row from each video device found, `true` for one that serves the stick: none found, one
/// that serves, or only ones that do not.
#[cfg_attr(windows, allow(dead_code, reason = "Windows has its own rule"))]
pub(crate) fn verdict(devices: &[bool]) -> Camera {
    if devices.is_empty() {
        Camera::None
    } else if devices.contains(&true) {
        Camera::Usable
    } else {
        Camera::NotUsable
    }
}

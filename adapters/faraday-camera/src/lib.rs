//! An adapter: frames, NV12, scaling, the list (09 §6).

pub mod nv12;
pub mod scale;

use zeroize::{Zeroize, ZeroizeOnDrop};

/// One captured frame: luma, and the NV12 chroma plane when the device gives one.
/// Wipes on drop and is not `Clone`: a frame can show a SeedQR or written words.
#[derive(Debug, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct Frame {
    /// The frame's width in pixels.
    pub width: u16,
    /// The frame's height in pixels.
    pub height: u16,
    /// The luma plane.
    pub luma: Vec<u8>,
    /// The chroma plane, if the camera gives one.
    pub chroma: Option<Vec<u8>>,
}

impl Frame {
    /// Makes a frame from plain vectors, which it takes over and wipes when it is dropped.
    #[must_use]
    pub fn new(width: u16, height: u16, luma: Vec<u8>, chroma: Option<Vec<u8>>) -> Frame {
        Frame {
            width,
            height,
            luma,
            chroma,
        }
    }

    /// Copies an NV12 buffer's two planes into a frame: the `stride` the device lays each one's
    /// rows out at is honoured, and a frame wider than `max_width` pixels is shrunk by an integer
    /// factor.
    ///
    /// `chroma` is plane 1 and its own bytes per row. `None`, or a plane shorter than the rows it
    /// claims, leaves the preview grey.
    ///
    /// `None` when the luma plane is shorter than the rows it claims, or when the result would not
    /// fit a `u16`.
    #[must_use]
    pub fn from_nv12(
        plane: &[u8],
        width: usize,
        height: usize,
        stride: usize,
        chroma: Option<(&[u8], usize)>,
        max_width: usize,
    ) -> Option<Frame> {
        let luma = nv12::luma(plane, width, height, stride)?;
        let factor = scale::scale_factor(width, height, max_width);
        let uv = chroma
            .and_then(|(plane, stride)| nv12::chroma(plane, width, height, stride))
            .map(|uv| scale::downscale_chroma(uv, width, height, factor));
        let (width, height, luma) = scale::downscale(luma, width, height, factor);
        Some(Frame::new(
            u16::try_from(width).ok()?,
            u16::try_from(height).ok()?,
            luma,
            uv,
        ))
    }
}

/// Why a camera gave no frames, when it is clearly one of three things.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Camera access is denied or restricted, or the person said no.
    Refused,
    /// Another app holds the camera.
    InUse,
    /// There is no camera, or the one asked for is gone.
    NotFound,
}

/// The cameras this machine has, as `(path, name)`: every
/// `/dev/videoN` whose sysfs node is its device's first (`index` 0), which
/// is how a UVC camera's metadata node and a Pi's ISP nodes are told from
/// the capture node without opening any of them. The name is the one the
/// device gives.
#[must_use]
pub fn list() -> Vec<(String, String)> {
    list_in(std::path::Path::new("/sys/class/video4linux"))
}

/// [`list`] over the sysfs class directory `class`.
fn list_in(class: &std::path::Path) -> Vec<(String, String)> {
    let mut out: Vec<(u32, String, String)> = Vec::new();
    let Ok(dir) = std::fs::read_dir(class) else {
        return Vec::new();
    };
    for e in dir.flatten() {
        let node = e.file_name().to_string_lossy().into_owned();
        let Some(n) = node
            .strip_prefix("video")
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let read = |f: &str| {
            std::fs::read_to_string(e.path().join(f))
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        if read("index").parse::<u32>().unwrap_or(0) != 0 {
            continue;
        }
        let name = match read("name") {
            n if n.is_empty() => node.clone(),
            n => n,
        };
        out.push((n, format!("/dev/{node}"), name));
    }
    out.sort();
    out.into_iter().map(|(_, p, n)| (p, n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: an NV12 buffer becomes a frame of the width it claims, shrunk by a whole factor when it is wider than the most asked for, with its chroma.
    /// Regression: a frame wider than the shell's most reached the scanner whole, or its chroma plane was not shrunk with its luma.
    /// Owner: adapter
    #[test]
    fn an_nv12_frame_is_copied_and_shrunk_to_the_most_asked_for() {
        let luma = vec![8u8; 8 * 4];
        let uv = vec![5u8; 4 * 2 * 2];
        let whole = Frame::from_nv12(&luma, 8, 4, 8, Some((&uv, 8)), 8).expect("a frame");
        assert_eq!((whole.width, whole.height), (8, 4));
        assert_eq!(whole.luma.len(), 32);
        assert_eq!(whole.chroma.as_ref().map(Vec::len), Some(16));
        let half = Frame::from_nv12(&luma, 8, 4, 8, Some((&uv, 8)), 4).expect("a frame");
        assert_eq!((half.width, half.height), (4, 2));
        assert_eq!(half.luma.len(), 8);
        assert_eq!(half.chroma.as_ref().map(Vec::len), Some(4));
        assert!(Frame::from_nv12(&luma[..10], 8, 4, 8, None, 8).is_none());
    }

    /// Invariant: a laptop webcam's capture node is listed by its name and its metadata node (the same device's second node, which has no picture format) is not, nor does it empty the list.
    /// Regression: Faraday Demo's Scan stayed dimmed beside a webcam that shows as /dev/video0 and /dev/video1; the lister was suspected of dropping the camera for its metadata node.
    /// Owner: adapter
    #[test]
    fn a_webcam_with_a_metadata_node_is_listed_once() {
        let class =
            std::env::temp_dir().join(format!("faraday-video4linux-{}", std::process::id()));
        for (node, index) in [("video0", "0"), ("video1", "1")] {
            let dir = class.join(node);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("name"), "Integrated_Webcam_HD: Integrate\n").unwrap();
            std::fs::write(dir.join("index"), format!("{index}\n")).unwrap();
        }
        let listed = list_in(&class);
        std::fs::remove_dir_all(&class).unwrap();
        assert_eq!(
            listed,
            vec![(
                String::from("/dev/video0"),
                String::from("Integrated_Webcam_HD: Integrate")
            )]
        );
    }
}

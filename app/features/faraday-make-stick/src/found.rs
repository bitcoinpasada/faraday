//! The images Make a stick can write, from what the finder found and the image the person gave
//! (STARTER §3.2 Image, IMAGES §5). Pure: the finding is the operating-system adapter's ask, and
//! its file is checked against the release's image list there, before a byte is written.

use faraday_port::Text;
use faraday_port::system::{DevImage, FoundImage, ImageFinding, Source};

use crate::pick::Making;

/// The file name a Pi card's image starts with; every other image is a stick's.
const PI_PREFIX: &str = "faraday-pi-";

/// Whether an image file of this name is for what is being made.
pub fn for_making(name: &str, making: Making) -> bool {
    name.starts_with(PI_PREFIX) == (making == Making::PiCard)
}

/// The last part of a path: the file's name.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The folder a file is in: the path without its last part.
pub fn folder(path: &str) -> &str {
    path.rfind(['/', '\\']).map_or("", |i| &path[..i])
}

/// An image that can be written.
pub enum Image<'a> {
    /// An image the finder found and checked against its line in the release's list.
    Found(&'a FoundImage),
    /// The image file the person gave (`--image`): not the release's.
    Given(&'a DevImage),
}

impl Image<'_> {
    /// What tells the image apart in the list: the SHA-256 of its `.img`.
    pub fn key(&self) -> &str {
        match self {
            Image::Found(f) => f.img_sha256.as_str(),
            Image::Given(d) => d.sha256.as_str(),
        }
    }

    /// The image's file name.
    pub fn name(&self) -> &str {
        match self {
            Image::Found(f) => f.name.as_str(),
            Image::Given(d) => file_name(d.path.as_str()),
        }
    }

    /// The build ID it carries, where it is known.
    pub fn build(&self) -> Option<&str> {
        match self {
            Image::Found(f) => Some(f.build_id.as_str()),
            Image::Given(d) => d.build_id.as_ref().map(Text::as_str),
        }
    }

    /// Whether the image is a boot partition alone, which only Keep data can write.
    pub fn boot_only(&self) -> bool {
        match self {
            Image::Found(_) => false,
            Image::Given(d) => d.boot_only,
        }
    }

    /// The SHA-256 of the boot partition it writes, where the release's list names it.
    pub fn boot_sha256(&self) -> Option<&str> {
        match self {
            Image::Found(f) => f.boot_sha256.as_ref().map(Text::as_str),
            Image::Given(_) => None,
        }
    }

    /// Where the write order reads it from, with the sums the adapter checks it against.
    pub fn source(&self) -> Source {
        match self {
            Image::Found(f) => Source::Found {
                path: f.path.duplicate(),
                xz_sha256: f.xz_sha256.duplicate(),
                img_sha256: f.img_sha256.duplicate(),
            },
            Image::Given(d) => Source::Image {
                path: d.path.duplicate(),
                sha256: d.sha256.duplicate(),
            },
        }
    }
}

/// The images listed, in order: the one the person gave first, then those found for what is
/// being made; an image found twice (the same `.img` in two places) is listed once.
pub fn offered<'a>(
    findings: &'a [ImageFinding],
    given: Option<&'a DevImage>,
    making: Making,
) -> Vec<Image<'a>> {
    let mut list: Vec<Image<'a>> = given.map(Image::Given).into_iter().collect();
    for f in findings {
        if let ImageFinding::Found(found) = f
            && for_making(found.name.as_str(), making)
            && !list.iter().any(|i| i.key() == found.img_sha256.as_str())
        {
            list.push(Image::Found(found));
        }
    }
    list
}

/// The image to write: the one chosen while it is still listed, else the first.
pub fn chosen<'a>(list: &'a [Image<'a>], key: Option<&str>) -> Option<&'a Image<'a>> {
    key.and_then(|k| list.iter().find(|i| i.key() == k))
        .or_else(|| list.first())
}

/// A row of Not found: a file of the release that is neither found nor given, or one found that
/// is not the release's.
pub enum Missing<'a> {
    /// A file of the release's image list not found: download it.
    Wanted(&'a str),
    /// A file named for the release whose contents do not match its line.
    Mismatch(&'a str),
    /// A file of another release: the version it needs.
    Other(&'a str, &'a str),
}

/// The rows of Not found for what is being made, in the finder's order.
pub fn missing<'a>(
    wanted: &'a [Text],
    findings: &'a [ImageFinding],
    making: Making,
) -> Vec<Missing<'a>> {
    let found = |name: &str| {
        findings
            .iter()
            .any(|f| matches!(f, ImageFinding::Found(i) if i.name.as_str() == name))
    };
    let mut rows: Vec<Missing<'a>> = wanted
        .iter()
        .map(Text::as_str)
        .filter(|n| for_making(n, making) && !found(n))
        .map(Missing::Wanted)
        .collect();
    for f in findings {
        match f {
            ImageFinding::Mismatch { name, .. } if for_making(name.as_str(), making) => {
                rows.push(Missing::Mismatch(name.as_str()));
            }
            ImageFinding::OtherRelease { name, needs, .. } if for_making(name.as_str(), making) => {
                rows.push(Missing::Other(name.as_str(), needs.as_str()));
            }
            ImageFinding::Found(_)
            | ImageFinding::Mismatch { .. }
            | ImageFinding::OtherRelease { .. } => {}
        }
    }
    rows
}

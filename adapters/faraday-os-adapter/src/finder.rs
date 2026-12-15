//! Finding the release's images (`docs/IMAGES.md` §5): the Downloads
//! folder Transfer uses, and the files dropped on the window, looked at
//! for names on the release's image list ([`faraday_payload::ImageList`]).
//!
//! A file is opened and hashed only when its name is on the list; every
//! other file in the folder is left as it is. A file is hashed once for
//! its path, size and modification time ([`Memo`]); one that is replaced
//! is hashed again.
//!
//! What this finds is an offer. The sum it carries is the list's, and the
//! writer checks the file against it again as it writes, so a file
//! changed after it was found is refused there.

use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use faraday_payload::{ImageList, NameClass, Sha256Sum, sha256_of};
use faraday_port::Text;
use faraday_port::system::{FoundImage, ImageFinding};

use crate::version;
use crate::writer::Job;

mod built {
    include!(concat!(env!("OUT_DIR"), "/images.rs"));
}

/// Parses the release's image list: the one built into this
/// Starter, or `None` for a Starter built without one (or, which the
/// build prevents, with a list that does not parse). The list is not
/// read from Downloads or from beside a file: it is what decides which
/// image may be written to a stick.
pub fn built_in_list() -> Option<ImageList> {
    ImageList::parse(built::IMAGES?).ok()
}

/// The file names of the release's images, for the hardware whose image
/// was not found: `list`'s own, else the names a release of this
/// Starter's version publishes (`faraday/builds.toml`'s `release` entries
/// of the images).
pub fn image_names(list: Option<&ImageList>) -> Vec<Text> {
    if let Some(list) = list {
        return list.images().iter().map(|i| Text::of(&i.file)).collect();
    }
    let built = version::this_build();
    let v = built.split('+').next().unwrap_or(built);
    vec![
        Text::formatted(format_args!("faraday-stick-{v}-x86_64-uefi.img.xz")),
        Text::formatted(format_args!("faraday-pi-{v}.img.xz")),
    ]
}

/// What the writer takes for the release image at `path`, when the list
/// built in has a line with that file name and these two sums: the size,
/// build and boot partition's sum are the line's, never the order's. A
/// lookup.
pub fn found_job(path: &str, xz_sha256: &str, img_sha256: &str) -> Option<Job> {
    found_job_in(built_in_list().as_ref()?, path, xz_sha256, img_sha256)
}

/// [`found_job`] against `list`.
pub fn found_job_in(
    list: &ImageList,
    path: &str,
    xz_sha256: &str,
    img_sha256: &str,
) -> Option<Job> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let image = list.images().iter().find(|i| {
        i.file == name
            && i.xz_sha256.to_string() == xz_sha256
            && i.img_sha256.to_string() == img_sha256
    })?;
    Some(Job::Found {
        file: image.payload_file(),
        path: PathBuf::from(path),
    })
}

/// What a file was hashed as: its size and modification time, and the
/// sum.
type Stamp = (u64, SystemTime, Sha256Sum);

/// The sums worked out so far, by path.
#[derive(Default)]
pub struct Memo(HashMap<PathBuf, Stamp>);

impl Memo {
    /// How many files' sums are held.
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests"))]
    pub fn remembered(&self) -> usize {
        self.0.len()
    }
}

/// The image list this Starter was built with, and the sums it has
/// worked out.
pub struct Finder {
    list: Option<ImageList>,
    memo: Mutex<Memo>,
}

impl Finder {
    /// A finder for `list`; with none, nothing is found.
    pub fn new(list: Option<ImageList>) -> Self {
        Self {
            list,
            memo: Mutex::new(Memo::default()),
        }
    }

    /// What is found in `folder` and among the `dropped` files, for the
    /// adapter's thread of its own.
    pub fn answer(&self, folder: &Path, dropped: &[PathBuf]) -> Vec<ImageFinding> {
        let Some(list) = &self.list else {
            return Vec::new();
        };
        let mut memo = self
            .memo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        find(list, folder, dropped, &mut memo)
    }
}

/// Reads every file in `folder` and among `dropped` whose name
/// is on `list`, and its SHA-256, unless `memo` holds it for the file's
/// size and modification time: the images found, those whose sum is not
/// the list's, and those of another release. Other files are not opened.
/// Folders in `folder` are not entered.
pub fn find(
    list: &ImageList,
    folder: &Path,
    dropped: &[PathBuf],
    memo: &mut Memo,
) -> Vec<ImageFinding> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|entries| entries.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    paths.sort();
    for d in dropped {
        if !paths.contains(d) {
            paths.push(d.clone());
        }
    }
    paths
        .iter()
        .filter_map(|path| one(list, path, memo))
        .collect()
}

/// Reads the file at `path` when its name is on `list`: its
/// finding, or `None` when the name is not the list's or it is not a plain
/// file.
fn one(list: &ImageList, path: &Path, memo: &mut Memo) -> Option<ImageFinding> {
    let name = path.file_name()?.to_str()?;
    let class = list.classify(name);
    if class == NameClass::Unrelated {
        return None;
    }
    let meta = std::fs::metadata(path)
        .ok()
        .filter(std::fs::Metadata::is_file)?;
    let shown = Text::of(&path.display().to_string());
    let name = Text::of(name);
    match class {
        NameClass::Unrelated => None,
        NameClass::OtherRelease { .. } => Some(ImageFinding::OtherRelease {
            path: shown,
            name,
            needs: Text::of(list.version()),
        }),
        NameClass::Listed(image) => {
            let sum = hashed(path, &meta, memo)?;
            Some(if sum == image.xz_sha256 {
                ImageFinding::Found(FoundImage {
                    path: shown,
                    name,
                    xz_sha256: Text::of(&image.xz_sha256.to_string()),
                    img_sha256: Text::of(&image.img_sha256.to_string()),
                    inner_size: image.inner_size,
                    build_id: Text::of(&image.build_id),
                    board: Text::of(&image.board),
                    panel: Text::of(&image.panel),
                    starts: image.starts.iter().map(|s| Text::of(s)).collect(),
                    boot_sha256: image.boot_sha256.map(|s| Text::of(&s.to_string())),
                })
            } else {
                ImageFinding::Mismatch { path: shown, name }
            })
        }
    }
}

/// Reads the file at `path` and its SHA-256, unless `memo` has
/// it for this size and modification time.
fn hashed(path: &Path, meta: &std::fs::Metadata, memo: &mut Memo) -> Option<Sha256Sum> {
    let (size, when) = (meta.len(), meta.modified().ok()?);
    if let Some((s, w, sum)) = memo.0.get(path)
        && (*s, *w) == (size, when)
    {
        return Some(*sum);
    }
    let file = File::open(path).ok()?;
    let sum = sha256_of(BufReader::new(file)).ok()?;
    memo.0.insert(path.to_path_buf(), (size, when, sum));
    Some(sum)
}

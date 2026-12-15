//! Finding the release's images in the Downloads folder and among dropped
//! files (`docs/IMAGES.md` §5): the right file found with its hardware, a
//! file with the right name and the wrong contents named and not offered,
//! last release's file named with the version this Starter needs, a file
//! the list does not name left unread, and a file replaced after it was
//! found hashed again.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::finder::{Memo, find, found_job_in};
use faraday_payload::{ImageList, sha256_of};
use faraday_port::Text;
use faraday_port::system::ImageFinding;

use super::writer::tmp;

const PI: &str = "faraday-pi-0.3.0.img.xz";
const STICK: &str = "faraday-stick-0.3.0-x86_64-uefi.img.xz";
const COMMIT: &str = "89abcdef0123456789abcdef0123456789abcdef";

fn sum(bytes: &[u8]) -> String {
    sha256_of(bytes).expect("a slice reads").to_string()
}

/// The text of the release's image list for a fake Pi image and a fake
/// stick image.
fn list_text(pi: &[u8], stick: &[u8]) -> String {
    format!(
        "# Faraday 0.3.0 images, commit {COMMIT}\n\
         {STICK}\t{}\t{}\tx86_64-uefi\tefi-framebuffer\tPC\t11\t0.3.0\t{}\n\
         {PI}\t{}\t{}\tpi3\tany\tPi 3B, Pi 3B+, Pi Zero 2 W\t8\t0.3.0\t{}\n",
        sum(stick),
        sum(b"inner stick"),
        sum(b"boot"),
        sum(pi),
        sum(b"inner pi"),
        sum(b"pi boot"),
    )
}

/// The release's image list for a fake Pi image and a fake stick image.
fn list(pi: &[u8], stick: &[u8]) -> ImageList {
    ImageList::parse(list_text(pi, stick).as_bytes()).expect("a good list")
}

/// A new, empty Downloads folder.
fn downloads(name: &str) -> PathBuf {
    let dir = tmp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a folder");
    dir
}

fn findings(
    list: &ImageList,
    dir: &Path,
    dropped: &[PathBuf],
    memo: &mut Memo,
) -> Vec<ImageFinding> {
    find(list, dir, dropped, memo)
}

/// Invariant: A file in the downloads folder whose name and sum the list gives is found with its board, panel and the computers it starts.
/// Regression: A found file was offered without the hardware it starts, so a card could be written for the wrong Pi.
/// Owner: adapter
#[test]
fn the_right_file_is_found_with_its_hardware() {
    let (pi, stick) = (b"a pi image".as_slice(), b"a stick image".as_slice());
    let list = list(pi, stick);
    let dir = downloads("finder-found");
    fs::write(dir.join(PI), pi).expect("write");
    let found = findings(&list, &dir, &[], &mut Memo::default());
    let [ImageFinding::Found(image)] = &found[..] else {
        panic!("{found:?}");
    };
    assert_eq!(image.name, PI);
    assert_eq!(image.path.as_str(), dir.join(PI).display().to_string());
    assert_eq!((image.board.as_str(), image.panel.as_str()), ("pi3", "any"));
    assert_eq!(image.starts, ["Pi 3B", "Pi 3B+", "Pi Zero 2 W"]);
    // The sums it carries are the list's, for the writer to check again.
    assert_eq!(image.xz_sha256.as_str(), sum(pi));
    assert_eq!(image.img_sha256.as_str(), sum(b"inner pi"));
}

/// Invariant: A file dropped on the window is looked at as the downloads folder's are.
/// Regression: Only the downloads folder was searched, and a dropped file was ignored.
/// Owner: adapter
#[test]
fn a_file_dropped_on_the_window_is_found_too() {
    let (pi, stick) = (b"a pi image".as_slice(), b"a stick image".as_slice());
    let list = list(pi, stick);
    let dir = downloads("finder-dropped-in");
    let elsewhere = downloads("finder-dropped-from");
    fs::write(elsewhere.join(STICK), stick).expect("write");
    let found = findings(&list, &dir, &[elsewhere.join(STICK)], &mut Memo::default());
    assert!(matches!(&found[..], [ImageFinding::Found(i)] if i.name == STICK));
}

/// Invariant: A file with a list's name and other contents is named as not matching and not offered.
/// Regression: A file with the right name and wrong bytes was offered and written.
/// Owner: adapter
#[test]
fn a_file_with_the_wrong_contents_is_named_and_not_offered() {
    let (pi, stick) = (b"a pi image".as_slice(), b"a stick image".as_slice());
    let list = list(pi, stick);
    let dir = downloads("finder-wrong");
    fs::write(dir.join(PI), b"a pi imagf").expect("write");
    let found = findings(&list, &dir, &[], &mut Memo::default());
    assert_eq!(
        found,
        [ImageFinding::Mismatch {
            path: Text::of(&dir.join(PI).display().to_string()),
            name: Text::of(PI)
        }]
    );
}

/// Invariant: A file of last release is named with the version this Starter needs and is not read.
/// Regression: A person who downloaded the old release was shown no image and no reason.
/// Owner: adapter
#[test]
fn last_releases_file_is_named_with_the_version_needed() {
    let (pi, stick) = (b"a pi image".as_slice(), b"a stick image".as_slice());
    let list = list(pi, stick);
    let dir = downloads("finder-other");
    let old = "faraday-pi-0.2.1.img.xz";
    fs::write(dir.join(old), b"last release").expect("write");
    let mut memo = Memo::default();
    let found = findings(&list, &dir, &[], &mut memo);
    assert_eq!(
        found,
        [ImageFinding::OtherRelease {
            path: Text::of(&dir.join(old).display().to_string()),
            name: Text::of(old),
            needs: Text::of("0.3.0")
        }]
    );
    assert_eq!(memo.remembered(), 0, "another release's file is not read");
}

/// Invariant: A file the list does not name is never read, however large.
/// Regression: Every large file in the downloads folder was hashed on each look and the window stalled.
/// Owner: adapter
#[test]
fn a_large_file_the_list_does_not_name_is_not_hashed() {
    let (pi, stick) = (b"a pi image".as_slice(), b"a stick image".as_slice());
    let list = list(pi, stick);
    let dir = downloads("finder-unrelated");
    fs::write(dir.join("holiday-video.mp4"), vec![7u8; 8 << 20]).expect("write");
    fs::write(dir.join("faraday-pi-0.3.0.img"), pi).expect("write");
    fs::create_dir(dir.join(PI)).expect("a folder named like an image");
    let mut memo = Memo::default();
    let found = findings(&list, &dir, &[], &mut memo);
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(
        memo.remembered(),
        0,
        "no file the list does not name is read"
    );
}

/// Invariant: A file is hashed once, and again when it is replaced.
/// Regression: A file replaced by another of the same size was offered on its old sum.
/// Owner: adapter
#[test]
fn a_file_is_hashed_once_and_again_when_it_is_replaced() {
    let (pi, stick) = (b"a pi image".as_slice(), b"a stick image".as_slice());
    let list = list(pi, stick);
    let dir = downloads("finder-replaced");
    let path = dir.join(PI);
    fs::write(&path, pi).expect("write");
    let mut memo = Memo::default();
    assert!(matches!(
        &findings(&list, &dir, &[], &mut memo)[..],
        [ImageFinding::Found(_)]
    ));
    // The same size and time with other bytes: a look that read the file again would not find
    // it, one that remembers it does.
    let stamp = fs::metadata(&path)
        .expect("there")
        .modified()
        .expect("mtime");
    fs::write(&path, b"a pi imagf").expect("write");
    fs::File::options()
        .write(true)
        .open(&path)
        .expect("open")
        .set_modified(stamp)
        .expect("mtime");
    assert!(
        matches!(
            &findings(&list, &dir, &[], &mut memo)[..],
            [ImageFinding::Found(_)]
        ),
        "the second look reads nothing"
    );
    assert_eq!(memo.remembered(), 1);

    // The same size, written later.
    let later = SystemTime::now() + Duration::from_secs(60);
    fs::File::options()
        .write(true)
        .open(&path)
        .expect("open")
        .set_modified(later)
        .expect("mtime");
    let found = findings(&list, &dir, &[], &mut memo);
    assert!(
        matches!(&found[..], [ImageFinding::Mismatch { .. }]),
        "{found:?}"
    );
}

/// Invariant: An image and an image list planted in the downloads folder are not offered or written; only the list built into the Starter counts.
/// Regression: A list found beside the image was believed, so a planted image was written.
/// Owner: adapter
#[test]
fn an_image_and_a_list_planted_in_downloads_are_not_offered_or_written() {
    let (pi, stick) = (b"a pi image".as_slice(), b"a stick image".as_slice());
    let built_in = list(pi, stick);
    let planted_image = b"an image someone put in Downloads".as_slice();
    let dir = downloads("finder-planted");
    fs::write(dir.join(STICK), planted_image).expect("write");
    fs::write(dir.join("IMAGES"), list_text(pi, planted_image)).expect("write");
    let found = findings(&built_in, &dir, &[], &mut Memo::default());
    assert!(
        !found.iter().any(|f| matches!(f, ImageFinding::Found(_))),
        "{found:?}"
    );
    let path = dir.join(STICK).display().to_string();
    let inner = sum(b"inner stick");
    assert!(found_job_in(&built_in, &path, &sum(planted_image), &inner).is_none());
    // The list's own image, by its own name and both sums, is taken.
    assert!(found_job_in(&built_in, &path, &sum(stick), &inner).is_some());
    // Not under another line's name, nor with another line's sums.
    let as_pi = dir.join(PI).display().to_string();
    assert!(found_job_in(&built_in, &as_pi, &sum(stick), &inner).is_none());
    assert!(found_job_in(&built_in, &path, &sum(stick), &sum(b"inner pi")).is_none());
}

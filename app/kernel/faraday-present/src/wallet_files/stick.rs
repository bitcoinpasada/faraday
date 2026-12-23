//! The public files a backup's plan keeps on a stick at a place (`docs/BACKUP-FLOW.md` §17.12;
//! `main`'s `wallet_stick_files_make` and `stick_file_names_now`): the description or a share of it,
//! as text or as a picture, and the watch-only software's own file. Each is made whole or not at
//! all, so that a plan is locked only with every file it names.

use faraday_crypto::work::Compute;
use faraday_plan::{What, form};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

use super::checklist::for_software;
use super::files::{FilesMade, Inputs, file_stem, made};
use super::kind::PublicFile;
use super::pictures::{Codes, Picture, pngs};
use super::sheets::Built;

/// A file made for a stick at a place, as Lock and write hands it to the wallet's backup flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickFile {
    /// What of the plan it is, or is a part of.
    pub what: What,
    /// Its name.
    pub name: Text,
    /// Its SHA-256, by which it is known past the lock; none for a secret, of which no hash is kept.
    pub sha: Option<[u8; 32]>,
}

/// The files one thing of the plan is made as.
#[derive(Default)]
pub struct OnStick {
    /// Its text files, by name.
    pub texts: Vec<(Text, Bytes)>,
    /// Its picture, by name: several are the parts of one text and go out together.
    pub pictures: Vec<(Text, Bytes)>,
}

/// Costs what `made` costs of the files `what` is, and for a picture its codes and PNGs. The files
/// `what` is kept as on a stick, for the wallet of `inp` and the `software` the plan names; none where
/// it is no public file or any part of it does not come to be.
#[must_use]
pub fn on_stick(c: &Compute, inp: &Inputs, what: What, software: &[bool; 5]) -> Option<OnStick> {
    let built = Built::of(inp);
    let files = |what| made(c, inp, &built, what);
    match what {
        // A wallet whose address waits for its key's backup has no picture: the text takes its place.
        What::WalletFile(f) if f == form::TEXT || inp.held() => {
            texts(files(PublicFile::Descriptor), |_| true)
        }
        What::WalletFile(_) => {
            let one = files(PublicFile::DescriptorQr).pictures;
            pictures(c, one.first()?)
        }
        What::ShareFile(j, f) => {
            let head = format!(
                "{}-share-{}-of-{}",
                file_stem(inp.name()),
                j + 1,
                inp.quorum().1
            );
            let shares = files(PublicFile::SplitShares);
            if f == form::TEXT {
                let name = format!("{head}.txt");
                return texts(shares, |n| n == name);
            }
            let of_share =
                |p: &&Picture| matches!(&p.codes, Codes::Text { stem, .. } if *stem == head);
            pictures(c, shares.pictures.iter().find(of_share)?)
        }
        What::SoftwareFile => {
            let mut all = OnStick::default();
            for kind in for_software(inp.policy(), software) {
                all.texts.extend(texts(files(kind), |_| true)?.texts);
            }
            (!all.texts.is_empty()).then_some(all)
        }
        _ => None,
    }
}

/// The files of `made` whose names `take`; none where there is none.
fn texts(made: FilesMade, take: impl Fn(&str) -> bool) -> Option<OnStick> {
    let files = made.files.into_iter().filter(|(n, _)| take(n));
    let texts: Vec<_> = files.map(|(n, b)| (Text::of(&n), Bytes::new(b))).collect();
    (!texts.is_empty()).then(|| OnStick {
        texts,
        pictures: Vec::new(),
    })
}

/// The files of picture `p`; none where its text makes no code.
fn pictures(c: &Compute, p: &Picture) -> Option<OnStick> {
    let pictures = pngs(c, p);
    (!pictures.is_empty()).then(|| OnStick {
        texts: Vec::new(),
        pictures,
    })
}

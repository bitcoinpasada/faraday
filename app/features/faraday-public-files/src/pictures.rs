//! The labelled pictures among a wallet's public files (`main`'s `public_files::pictures`): the
//! descriptor's code, each split share's code and Specter DIY's `addwallet` command, each with the
//! lines under it. This crate names them and says what each code holds; the caller draws and
//! writes the code (the drawing is not this crate's), so no code is made here and nothing costs.

use faraday_bip::keys::Fingerprint;
use faraday_codec::qr::{Ecc, byte_capacity};
use faraday_strings::{EN, fill};

use crate::backing::Backing;
use crate::files::{Inputs, file_stem};
use crate::kind::PublicFile;

/// What the codes of a picture hold, and the names of their files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Codes {
    /// `text` as pictures keep it: one code while it fits, else BBQr parts, one code each. The
    /// file is `{stem}.png` for one code, else `{stem}{joiner}{j}-of-{k}.png` for each part.
    Text {
        /// The file name's stem.
        stem: String,
        /// What joins the stem to the part number in a file name.
        joiner: &'static str,
        /// The text the codes hold.
        text: String,
    },
    /// Numbered parts already split (Specter DIY's), one code and one file name each; the count
    /// of names and of codes agree because they are one list.
    Parts(Vec<(String, String)>),
    /// One code of `text`, the file named `name`.
    Whole {
        /// The picture's file name.
        name: String,
        /// The text the code holds.
        text: String,
    },
}

impl Codes {
    /// The file names of the pictures these codes make, as `main`'s `picture_names`: `{stem}.png`
    /// for text that fits one static code (version 25, medium), else `{stem}{joiner}{j}-of-{k}.png`
    /// for each of the `k` BBQr parts, and none when the text cannot be sent as parts. Costs the
    /// splitting of the text into parts when it needs more than one code.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        match self {
            Self::Text { stem, joiner, text } => {
                if fits_one_code(text) {
                    return vec![format!("{stem}.png")];
                }
                let Some(parts) = faraday_qr::bbqr::encode('U', text.as_bytes(), PARTS_AT) else {
                    return Vec::new();
                };
                let k = parts.len();
                if k == 1 {
                    return vec![format!("{stem}.png")];
                }
                (1..=k)
                    .map(|j| format!("{stem}{joiner}{j}-of-{k}.png"))
                    .collect()
            }
            Self::Parts(parts) => parts.iter().map(|(name, _)| name.clone()).collect(),
            Self::Whole { name, .. } => vec![name.clone()],
        }
    }
}

/// The part size of BBQr pictures (`main`'s `QR_PARTS[1]`).
const PARTS_AT: usize = faraday_qr::send::PARTS[1];

/// Whether `text` is one static code: version 25 at medium error correction, the bound a
/// descriptor on screen has.
#[must_use]
pub fn fits_one_code(text: &str) -> bool {
    text.len() <= byte_capacity(25, Ecc::Medium)
}

/// One picture to write: what its codes hold and the title and lines under them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// The first line under the code, set large: the wallet's name.
    pub title: String,
    /// The lines under the title, one statement each; the caller puts the numbered part line
    /// ([`part_line`]) first where there is more than one code.
    pub lines: Vec<String>,
    /// What the picture's codes hold and how their files are named.
    pub codes: Codes,
}

/// The line that numbers part `j` (from 1) of `k` codes.
#[must_use]
pub fn part_line(j: usize, k: usize) -> String {
    fill(EN.public_pictures_part, &[&j.to_string(), &k.to_string()])
}

/// A fingerprint as eight hex digits, the kit's spelling.
fn fp_string(f: Fingerprint) -> String {
    faraday_organisms::fp_text(f.0).as_str().to_string()
}

/// "Key a" or "Keys a · b" for the fingerprints `fps`.
fn keys_line(fps: &[String]) -> String {
    let word = if fps.len() == 1 {
        EN.public_pictures_key
    } else {
        EN.public_pictures_keys
    };
    format!("{word} {}", fps.join(" · "))
}

/// The file names of the pictures of Specter DIY's `addwallet` command `text` for the wallet whose
/// file stem is `stem`, with what each code holds, as Specter's numbered parts carry it
/// ([`faraday_qr::send::PARTS`] at the middle size): `{stem}-specter-diy.png` and the text itself
/// for one code, else `{stem}-specter-diy-part-{j}-of-{k}.png` and each numbered part. Costs the
/// splitting of `text` into parts; no code is drawn.
pub(crate) fn specter_diy_parts(stem: &str, text: &str) -> Vec<(String, String)> {
    let part = faraday_qr::send::PARTS[1];
    if text.chars().count() <= part {
        return vec![(format!("{stem}-specter-diy.png"), text.to_string())];
    }
    let parts = faraday_qr::specter::encode(text, part);
    let k = parts.len();
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            (
                format!("{stem}-specter-diy-part-{}-of-{k}.png", i + 1),
                String::from(&**p),
            )
        })
        .collect()
}

/// The pictures that have a file name: one whose text cannot be sent as parts is none, as `main`'s
/// `labelled_parts` zips the codes with no names.
fn keep_named(pictures: Vec<Picture>) -> Vec<Picture> {
    pictures
        .into_iter()
        .filter(|p| !p.codes.names().is_empty())
        .collect()
}

/// The labelled pictures among a wallet's public files `what`: for 8, the descriptor's code, in
/// parts past one code; for 4, each split share's code, one beside each share's sheet and text;
/// for 14, Specter DIY's `addwallet` in its numbered parts. None for any other file, for a wallet
/// with no public files (`blank`) and, for 8, for a silent payments wallet whose key waits for its
/// backup (`held`: its address has no code).
#[must_use]
pub(crate) fn pictures(inp: &Inputs, backing: &dyn Backing, what: PublicFile) -> Vec<Picture> {
    if inp.blank() {
        return Vec::new();
    }
    let w = inp.policy();
    let stem = file_stem(inp.name());
    let net = inp.network();
    let shape = if net.is_mainnet() {
        inp.shape().to_string()
    } else {
        format!("{} · {}", inp.shape(), net.name())
    };
    let keys = w.keys();
    let fps = |pick: &dyn Fn(usize) -> bool| -> Vec<String> {
        keys.iter()
            .enumerate()
            .filter(|(i, _)| pick(*i))
            .filter_map(|(_, k)| k.fingerprint().map(fp_string))
            .collect()
    };
    match what {
        PublicFile::DescriptorQr if inp.held() => Vec::new(),
        PublicFile::DescriptorQr => {
            let text = String::from(&*w.to_descriptor_checksummed());
            let all = fps(&|_| true);
            let mut lines = vec![shape];
            if !all.is_empty() {
                lines.push(keys_line(&all));
            }
            if let Some((_, sum)) = text.rsplit_once('#') {
                lines.push(fill(EN.public_pictures_descriptor, &[sum]));
            }
            lines.push(EN.public_pictures_public_watch.to_string());
            keep_named(vec![Picture {
                title: inp.name().to_string(),
                lines,
                codes: Codes::Text {
                    stem: format!("{stem}-descriptor"),
                    joiner: "-",
                    text,
                },
            }])
        }
        PublicFile::SplitShares => {
            let (m, n) = inp.quorum();
            let omit = inp.omit().unwrap_or(m.saturating_sub(1));
            let plan = backing.split_plan(n, m, omit);
            let mut out = Vec::new();
            for (i, row) in plan.iter().enumerate() {
                let Some(text) = backing.split_share(row) else {
                    continue;
                };
                let mut lines = vec![
                    fill(
                        EN.public_pictures_share,
                        &[
                            &(i + 1).to_string(),
                            &plan.len().to_string(),
                            &m.to_string(),
                        ],
                    ),
                    shape.clone(),
                ];
                let held = fps(&|k| row.contains(&k));
                if !held.is_empty() {
                    lines.push(fill(EN.public_pictures_holds, &[&held.join(" · ")]));
                }
                let off = fps(&|k| !row.contains(&k));
                if !off.is_empty() {
                    lines.push(fill(EN.public_pictures_leaves, &[&off.join(" · ")]));
                }
                lines.push(EN.public_pictures_not_wallet.to_string());
                lines.push(EN.public_pictures_public.to_string());
                out.push(Picture {
                    title: inp.name().to_string(),
                    lines,
                    codes: Codes::Text {
                        stem: format!("{stem}-share-{}-of-{n}", i + 1),
                        joiner: "-part-",
                        text,
                    },
                });
            }
            keep_named(out)
        }
        // Specter DIY's `addwallet` command, in Specter's numbered parts, which Specter DIY
        // scans, past one code.
        PublicFile::SpecterDiyQr => {
            let Some(text) = faraday_intake::specter_diy::command(inp.name(), w) else {
                return Vec::new();
            };
            let all = fps(&|_| true);
            let mut lines = vec![shape];
            if !all.is_empty() {
                lines.push(keys_line(&all));
            }
            lines.push(EN.public_files_specter_diy_reads.to_string());
            lines.push(EN.public_pictures_public_watch.to_string());
            vec![Picture {
                title: inp.name().to_string(),
                lines,
                codes: Codes::Parts(specter_diy_parts(&stem, &text)),
            }]
        }
        PublicFile::Descriptor
        | PublicFile::MultisigConfig
        | PublicFile::BackupSheet
        | PublicFile::WalletJson
        | PublicFile::Bsms
        | PublicFile::CoreImport
        | PublicFile::CoreBefore29
        | PublicFile::Electrum
        | PublicFile::Caravan
        | PublicFile::SpecterDiy
        | PublicFile::Wasabi
        | PublicFile::SpDescriptor => Vec::new(),
    }
}

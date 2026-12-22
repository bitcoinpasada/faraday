//! What several Inbox files give only together (`main`'s `found_in`): a words file with the
//! passphrase file kept beside it, and the SLIP-39 shares and codex32 strings of one split seed.
//! Worked out from the files' bytes whenever the list of files changes, which is the one time
//! the bytes are read for it; what is kept is public (a fingerprint, the handles of the files it
//! came from, a line to say what is missing), never a byte or a word of a file.

use faraday_bip::keys::Fingerprint;
use faraday_crypto::work::Compute;
use faraday_kernel::FileId;
use faraday_kernel::session::{FileKind, FileView};
use faraday_keys::identity::fp_text;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;

use crate::found::stem;

/// The most words and passphrase file pairs worked out in one pass (`main`'s `PAIRS_TRIED`): each
/// is a key stretched, and the Inbox says how many were left.
pub(crate) const PAIRS_TRIED: usize = 64;

/// A seed that came from more than one file.
pub(crate) struct TogetherSeed {
    pub(crate) fingerprint: Fingerprint,
    pub(crate) label: Text,
    /// The ways to it, each the files that make it by themselves.
    pub(crate) sets: Vec<Vec<FileId>>,
    /// The copies and the spare shares of those sets.
    pub(crate) beside: Vec<FileId>,
}

/// What the files give together.
#[derive(Default)]
pub(crate) struct Together {
    pub(crate) seeds: Vec<TogetherSeed>,
    /// The words files that a passphrase file completes: their own seed (no passphrase) is not
    /// listed.
    pub(crate) paired: Vec<FileId>,
    /// Split seeds and pairs not worked out: one line each.
    pub(crate) waiting: Vec<Text>,
}

impl Together {
    /// One more way to the seed `fp`, `set`, with the files `beside` it.
    pub(crate) fn add(
        &mut self,
        fp: Fingerprint,
        label: Text,
        set: Vec<FileId>,
        beside: Vec<FileId>,
    ) {
        match self.seeds.iter_mut().find(|s| s.fingerprint == fp) {
            Some(s) => {
                s.sets.push(set);
                s.beside.extend(beside);
            }
            None => self.seeds.push(TogetherSeed {
                fingerprint: fp,
                label,
                sets: vec![set],
                beside,
            }),
        }
    }
}

/// The fingerprint a passphrase file's name carries: `passphrase-` and eight hex digits, `.txt`.
fn named_fingerprint(name: &str) -> Option<Text> {
    let fp = name.strip_prefix("passphrase-")?.strip_suffix(".txt")?;
    (fp.len() == 8 && fp.bytes().all(|b| b.is_ascii_hexdigit())).then(|| Text::ascii_lowercase(fp))
}

/// The passphrase a file holds: its text without the one line end the editor adds.
fn passphrase_of(bytes: &[u8]) -> Text {
    let text = Text::from_utf8_lossy(bytes);
    let line = text
        .strip_suffix('\n')
        .map(|t| t.strip_suffix('\r').unwrap_or(t))
        .unwrap_or(&text);
    Text::of(line)
}

/// Costs a PBKDF2 for each words and passphrase pair (at most [`PAIRS_TRIED`]) and for each split
/// seed that adds up. `files` are the Inbox's, each with its bytes.
pub(crate) fn read(c: &Compute, files: &[(&FileView, &Bytes)]) -> Together {
    let mut out = Together::default();
    let passphrases: Vec<(&FileView, &Bytes, Text)> = files
        .iter()
        .filter_map(|(v, b)| Some((*v, *b, named_fingerprint(v.name.as_str())?)))
        .collect();
    let (mut tried, mut untried) = (0usize, 0usize);
    for (view, bytes) in files.iter().filter(|(v, _)| v.kind == FileKind::Words) {
        let Ok(text) = core::str::from_utf8(bytes.expose()) else {
            continue;
        };
        let words = faraday_intake::file_words(text);
        for (pview, pbytes, named) in &passphrases {
            if tried == PAIRS_TRIED {
                untried += 1;
                continue;
            }
            tried += 1;
            let pass = passphrase_of(pbytes.expose());
            let Ok(fp) = faraday_keys::identity::fingerprint_of_words(c, &words, pass.as_str())
            else {
                continue;
            };
            if fp_text(fp).eq_ignore_ascii_case(named) {
                let set = vec![view.id, pview.id];
                out.add(fp, stem(view.name.as_str()), set, Vec::new());
                if !out.paired.contains(&view.id) {
                    out.paired.push(view.id);
                }
            }
        }
    }
    if untried > 0 {
        out.waiting.push(Text::fill(
            EN.inbox_pairs_untried,
            &[&*Text::num(untried as u64), &*Text::num(PAIRS_TRIED as u64)],
        ));
    }
    crate::shares::split_seeds(c, files, &mut out);
    out
}

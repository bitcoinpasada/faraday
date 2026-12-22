//! What several Inbox files give only together (`main`'s `found_in`): a words file with the
//! passphrase file kept beside it, and the SLIP-39 shares and codex32 strings of one split seed.
//! Worked out from the files' bytes whenever the list of files changes, which is the one time
//! the bytes are read for it; what is kept is public (a fingerprint, the handles of the files it
//! came from, a line to say what is missing), never a byte or a word of a file.

use faraday_bip::codex32::Codex32;
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::slip39;
use faraday_crypto::work::Compute;
use faraday_kernel::FileId;
use faraday_kernel::session::{FileKind, FileView};
use faraday_keys::identity::{Material, fingerprint, fp_text};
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
    pub(crate) files: Vec<FileId>,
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
    let mut add = |out: &mut Together, fp: Fingerprint, label: Text, files: Vec<FileId>| match out
        .seeds
        .iter_mut()
        .find(|s| s.fingerprint == fp)
    {
        Some(s) => {
            for f in files {
                if !s.files.contains(&f) {
                    s.files.push(f);
                }
            }
        }
        None => out.seeds.push(TogetherSeed {
            fingerprint: fp,
            label,
            files,
        }),
    };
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
                add(
                    &mut out,
                    fp,
                    stem(view.name.as_str()),
                    vec![view.id, pview.id],
                );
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
    split_seeds(c, files, &mut out, &mut add);
    out
}

/// One split seed's parts, by the identifier they share.
struct Slip {
    id: u16,
    files: Vec<FileId>,
    shares: Vec<slip39::Share>,
    need: usize,
}

struct Codex {
    id: [u8; 4],
    files: Vec<FileId>,
    parts: Vec<Codex32>,
    need: usize,
    secret: bool,
}

/// Whether two files hold the same share: its letters, whatever their case and spacing.
fn same_share(a: &str, b: &str) -> bool {
    fn letters(t: &str) -> impl Iterator<Item = char> + '_ {
        t.chars()
            .filter(|ch| !ch.is_whitespace())
            .map(|ch| ch.to_ascii_lowercase())
    }
    letters(a).eq(letters(b))
}

/// SLIP-39 shares by their identifier and codex32 strings by theirs: a seed where there are
/// enough, else a line saying how many of how many. A copy of a share already read counts for
/// nothing: a set with one share twice is refused where it is put together.
fn split_seeds(
    c: &Compute,
    files: &[(&FileView, &Bytes)],
    out: &mut Together,
    add: &mut impl FnMut(&mut Together, Fingerprint, Text, Vec<FileId>),
) {
    let mut slip: Vec<Slip> = Vec::new();
    let mut codex: Vec<Codex> = Vec::new();
    let mut read: Vec<&str> = Vec::new();
    for (view, bytes) in files.iter().filter(|(v, _)| v.kind == FileKind::SeedPart) {
        let Ok(text) = core::str::from_utf8(bytes.expose()) else {
            continue;
        };
        if read.iter().any(|r| same_share(r, text)) {
            continue;
        }
        read.push(text);
        match faraday_intake::part_of(text) {
            Some(faraday_intake::Part::Slip39(s)) => {
                match slip.iter_mut().find(|g| g.id == s.identifier()) {
                    Some(g) => {
                        g.files.push(view.id);
                        g.shares.push(s);
                    }
                    None => slip.push(Slip {
                        id: s.identifier(),
                        files: vec![view.id],
                        need: usize::from(s.member_threshold()),
                        shares: vec![s],
                    }),
                }
            }
            Some(faraday_intake::Part::Codex32(p)) => {
                match codex.iter_mut().find(|g| g.id == p.identifier()) {
                    Some(g) => {
                        g.files.push(view.id);
                        g.secret |= p.is_secret();
                        g.parts.push(p);
                    }
                    None => codex.push(Codex {
                        id: p.identifier(),
                        files: vec![view.id],
                        need: usize::from(p.threshold()),
                        secret: p.is_secret(),
                        parts: vec![p],
                    }),
                }
            }
            None => {}
        }
    }
    let counted = |n: usize| Text::num(n as u64);
    for g in slip {
        let made = (g.files.len() >= g.need)
            .then(|| fingerprint(c, Material::Slip39(&g.shares), "", Network::Mainnet))
            .flatten();
        match made {
            Some(fp) => add(out, fp, Text::of(EN.inbox_slip_39_seed), g.files),
            None => out.waiting.push(Text::fill(
                EN.inbox_slip_39_shares,
                &[&*counted(g.files.len()), &*counted(g.need)],
            )),
        }
    }
    for g in codex {
        let made = (g.secret || g.files.len() >= g.need)
            .then(|| faraday_keys::codex32_seed(&g.parts).ok())
            .flatten()
            .and_then(|seed| faraday_keys::identity::fingerprint_of_seed(c, &seed));
        match made {
            Some(fp) => add(out, fp, Text::of(EN.inbox_codex32_seed), g.files),
            None => out.waiting.push(Text::fill(
                EN.inbox_codex32_shares_inline,
                &[&*counted(g.files.len()), &*counted(g.need)],
            )),
        }
    }
}

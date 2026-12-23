//! What a vault holds, read by the test itself from the records: the secrets as text, to be compared
//! with what the person typed. Nothing here asks the vault owner, Back up or the plan's crate.

#![expect(
    clippy::disallowed_methods,
    reason = "the test reads a vault's secrets by itself, not through the crate it tests"
)]

use faraday_vault::records::{BACKUP_PENDING, field, kind, words_of};
use faraday_vault::{Record, kdbx};

/// The passphrase of every vault in the model.
pub const PASS: &str = "test vault";

/// One record a backup may write, as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    /// A key: its words (Electrum's too), else its payload; and its passphrase or extension.
    Key {
        words: Option<String>,
        payload: Vec<u8>,
        pass: Option<String>,
    },
    /// A passphrase alone.
    Pass(String),
    /// A codex32 string.
    String(String),
    /// A wallet's description.
    Wallet(String),
    /// A share of a wallet's description.
    Share(String),
    /// A backup plan's answers.
    Plan(String),
}

/// The records of a vault that a backup may write.
pub fn kept<'a>(records: impl Iterator<Item = &'a Record>) -> Vec<Kept> {
    records.filter_map(one).collect()
}

fn one(r: &Record) -> Option<Kept> {
    let of = |n: u8| r.text(n).map(|t| t.to_string());
    Some(match r.kind {
        kind::KEY => {
            let words = words_of(r).map(|m| {
                let word = |&i: &u16| m.language().word(i);
                m.indices().iter().map(word).collect::<Vec<_>>().join(" ")
            });
            Kept::Key {
                words: words.or_else(|| of(field::KEY_ELECTRUM)),
                payload: r.field(field::KEY).unwrap_or_default().to_vec(),
                pass: of(field::KEY_PASSPHRASE).or_else(|| of(field::KEY_EXTENSION)),
            }
        }
        kind::PASSPHRASE => Kept::Pass(of(field::PASSPHRASE)?),
        kind::CODEX32_SHARE => Kept::String(of(field::CODEX32_STRING)?.to_lowercase()),
        kind::WALLET => Kept::Wallet(of(field::WALLET)?),
        kind::WALLET_SHARE => Kept::Share(of(field::SHARE)?),
        kind::PLAN => Kept::Plan(of(field::PLAN_ANSWERS)?),
        _ => return None,
    })
}

/// Each key record of words in vault file `bytes`: the words, and whether it says the key's backup is
/// pending. None for a file that is no vault under [`PASS`].
pub fn marks(bytes: &[u8]) -> Vec<(String, bool)> {
    let c = faraday_app_test::test_compute();
    let Ok(opened) = faraday_vault::file::open(c, bytes, PASS) else {
        return Vec::new();
    };
    let read = opened.read();
    let records = read.items.iter().filter_map(|i| match &i.body {
        kdbx::items::Body::Record(r) if r.kind == kind::KEY && words_of(r).is_some() => Some(r),
        _ => None,
    });
    records
        .filter_map(|r| match one(r)? {
            Kept::Key {
                words: Some(words), ..
            } => {
                let flags = r.field(field::KEY_FLAGS).and_then(|f| f.first());
                Some((words, flags.is_some_and(|f| f & BACKUP_PENDING != 0)))
            }
            _ => None,
        })
        .collect()
}

/// What vault file `file` holds, and the vault's identifier; `None` for a file that is no vault
/// under [`PASS`].
pub fn file(bytes: &[u8]) -> Option<([u8; 32], Vec<Kept>)> {
    let opened = faraday_vault::file::open(faraday_app_test::test_compute(), bytes, PASS).ok()?;
    let read = opened.read();
    let items = read.items.iter().filter_map(|i| match &i.body {
        kdbx::items::Body::Record(r) => Some(r),
        _ => None,
    });
    let records = items.chain(read.custom.iter().map(|c| &c.record));
    Some((opened.vault_id(), kept(records)))
}

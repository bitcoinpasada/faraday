use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::{AtLock, Edits, FileId, Flow, Public, WalletId};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

use crate::Step;
use crate::check::RecordCheck;
use crate::payment::Verdict;

/// What the page's work was done for: the cache's key. A change of any of it works the page out
/// again.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) struct ShownOf {
    pub(crate) key: Option<Fingerprint>,
    pub(crate) label: u32,
    pub(crate) wallet: Option<WalletId>,
    /// Every change to what the session holds: keys, wallets, holds.
    pub(crate) edits: Edits,
    pub(crate) network: Network,
}

/// What the page shows of its key: public values only. The receiver that made them is never kept,
/// since it holds the scan private key.
#[derive(Public)]
pub(crate) struct Shown {
    /// How the wallet's record stands; none on a key's page.
    pub(crate) check: Option<RecordCheck>,
    /// The address at the label shown; none where the key waits for its backup, where the record
    /// differs and where no loaded key gives it.
    pub(crate) address: Option<Text>,
    /// A loaded key gives the record's points (or, on a key's page, the key is loaded): labels,
    /// the scan key and the record file are possible.
    pub(crate) keyed: bool,
    /// The key waits for its backup.
    pub(crate) held: bool,
}

/// The transaction files being read for a check: the one chosen and every other the Inbox holds
/// that might be a previous transaction of it. A transaction is public; the buffers are wiping
/// ones all the same, emptied at a lock.
#[derive(AtLock)]
pub(crate) struct Gather {
    /// The file chosen.
    #[lock(public)]
    pub(crate) chosen: FileId,
    /// Its name.
    #[lock(public)]
    pub(crate) name: Text,
    /// Files whose bytes are still to come.
    #[lock(public)]
    pub(crate) waiting: u32,
    /// The files read so far, and, in the same order, their bytes.
    #[lock(public)]
    pub(crate) ids: Vec<FileId>,
    #[lock(typed)]
    pub(crate) bytes: Vec<Bytes>,
}

/// The flow's own state: public values only (a fingerprint, label counts, an address). A lock
/// resets all of it; no secret is kept.
#[derive(AtLock)]
pub struct Silent {
    #[lock(public)]
    pub(crate) at: Step,
    /// The key, by its fingerprint.
    #[lock(public)]
    pub(crate) key: Option<Fingerprint>,
    /// The label shown: 0 for none, else 1 to `MAX_LABELS`.
    #[lock(public)]
    pub(crate) label: u32,
    /// Labels handed out so far in this flow.
    #[lock(public)]
    pub(crate) labels: u32,
    /// The session wallet this is the page of, once there is one.
    #[lock(public)]
    pub(crate) wallet: Option<WalletId>,
    /// The page's work, kept by what it was derived from; worked out in `update` only.
    #[lock(public)]
    pub(crate) shown: Option<(ShownOf, Shown)>,
    /// The session's answer to the wallet added is awaited.
    #[lock(public)]
    pub(crate) adding: bool,
    /// The files being read for a check of a payment.
    #[lock(typed)]
    pub(crate) gather: Option<Gather>,
    /// What the last check of a payment came to: public values.
    #[lock(public)]
    pub(crate) answered: Option<Verdict>,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Silent>;

impl Silent {
    pub(crate) fn new() -> Silent {
        Silent {
            at: Step::Key,
            key: None,
            label: 0,
            labels: 0,
            wallet: None,
            shown: None,
            adding: false,
            gather: None,
            answered: None,
        }
    }

    pub(crate) fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref().map(|(_, s)| s)
    }
}

pub(crate) fn fp_text(fp: Fingerprint) -> Text {
    let mut out = Text::new();
    for byte in fp.0 {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// The title of the scan key's note, "Silent payments scan key \u{b7} <fingerprint>": the note's
/// first line, content of a record as a file's name is, so formed in `update`, which names no
/// strings. It is worded only here: the toast that tells the key is in the vault carries this
/// text as it was written (`Toast::InVault`), so the note and the toast cannot drift.
pub(crate) fn scan_key_title(fp: Fingerprint) -> Text {
    Text::fill("Silent payments scan key \u{b7} {}", &[&fp_text(fp)])
}

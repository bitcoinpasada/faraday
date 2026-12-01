use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::{AtLock, Edits, Flow, Public, WalletId};
use faraday_port::Text;

use crate::Step;
use crate::check::RecordCheck;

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

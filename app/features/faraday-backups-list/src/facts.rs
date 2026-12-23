//! What the rules read besides the records: the Outbox, the last visit's receipt, the ages of
//! dates, the open vaults and what is remembered of locked ones. Public facts only; the composite
//! gathers them from the session, the vault area and the wallets area's ages (`main`'s `Faraday`
//! fields the list read).

use faraday_kernel::FileId;
use faraday_kernel::vaults::KnownKey;
use faraday_port::values::Medium;
use faraday_text::Text;

/// A file waiting in the Outbox: its name and whether it holds a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// The file's name.
    pub name: Text,
    /// Whether it holds a secret.
    pub secret: bool,
}

/// What the last stick visit wrote: the stick's label, the time, and each file it wrote with
/// whether it was read back (`verified`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    /// The stick's label.
    pub label: Text,
    /// The time of the visit, where the clock was set.
    pub time: Option<u64>,
    /// Each file written and whether it was read back.
    pub files: Vec<(Text, bool)>,
}

/// How a place's dates read: `faraday_plan::age::NodeAge`, worked out by the plan's own ages (a
/// date after today counts as due there, an older copy at a place is a warning).
pub use faraday_plan::age::NodeAge as Age;

/// The ages for `today` (empty: the clock is not checked) and a wallet's check interval: each
/// thing's last date at a place, into how they read. The composite hands this to [`Facts::age`].
/// An interval not known (`None`) fails toward the warning: with the clock checked, every copy
/// reads due, never fine.
pub fn ages(
    today: Text,
    iv: Option<faraday_plan::age::Interval>,
) -> impl Fn(&[Option<Text>]) -> Option<Age> {
    move |dates| {
        let dates: Vec<Option<String>> = dates
            .iter()
            .map(|d| d.as_ref().map(|d| d.as_str().to_string()))
            .collect();
        let known = iv.unwrap_or_else(|| faraday_plan::age::Interval::of(Some(1)));
        Age::of(&dates, false, today.as_str(), known).map(|mut a| {
            a.due |= iv.is_none() && a.clock;
            a
        })
    }
}

/// An open vault, as the list reads it: the seeds it keeps and the wallets its records describe.
/// The default is one not read, which says nothing of what it holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenVault {
    /// Its records were read: a wallet not among `wallets` is not in it.
    pub read: bool,
    /// The seeds the vault keeps; `None` while they are not worked out.
    pub seeds: Option<Vec<KnownKey>>,
    /// (descriptor checksum, wallet id in hex).
    pub wallets: Vec<(Text, Text)>,
    /// The file it was opened from, by its place among the vault files; `None` where Files no
    /// longer has it. Another copy of the vault is not it.
    pub source: Option<usize>,
}

/// Where a vault file stands against what was written to a stick: the kernel's one rule
/// (`faraday_kernel::vaults::currency`), which Home's job of a vault changed since it was
/// written reads too.
use faraday_kernel::vaults::Currency;

/// A vault file seen this power-on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultFile {
    /// The file's name.
    pub name: Text,
    /// The open vault it is a copy of, by index: the file that vault was opened from is its
    /// [`OpenVault::source`].
    pub open: Option<usize>,
    /// The SHA-256 of the file, where it was read.
    pub sha: Option<[u8; 32]>,
    /// What it holds is remembered: of this very file, not of another copy of its vault.
    pub summarised: bool,
    /// Where the file stands against what was written to a stick; `None` where it is not known.
    pub currency: Option<Currency>,
}

/// What is remembered of a locked vault when it was open (`main`'s `VaultSummary`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    /// The vault's name.
    pub name: Text,
    /// The seeds it holds; `None` where they were not worked out.
    pub seeds: Option<Vec<KnownKey>>,
    /// Each wallet's name and shape.
    pub wallets: Vec<(Text, Text)>,
    /// The descriptor checksum of each wallet.
    pub sums: Vec<Text>,
    /// The id of each wallet, in hex.
    pub wallet_ids: Vec<Text>,
    /// The hash of the one file that holds what is said here; `None` where it is not known.
    pub contents_file: Option<[u8; 32]>,
    /// The ids of the wallets whose plan it keeps.
    pub plan_ids: Vec<Text>,
    /// A file of Files that is a copy of it, which Unlock opens: the one of `contents_file`
    /// where it is there.
    pub file: Option<FileId>,
}

impl Summary {
    /// Whether the vault holds the wallet with this id.
    pub fn holds_wallet_id(&self, id: &str) -> bool {
        !id.is_empty() && self.wallet_ids.iter().any(|w| w == id)
    }

    /// Whether the vault keeps the plan of the wallet with this id.
    pub fn plans_wallet_id(&self, id: &str) -> bool {
        self.plan_ids.iter().any(|w| w == id)
    }
}

/// The vaults, open and locked.
#[derive(Default)]
pub struct Vaults {
    /// The vaults that are open.
    pub open: Vec<OpenVault>,
    /// The vault files seen.
    pub files: Vec<VaultFile>,
    /// What is remembered of the locked vaults.
    pub summaries: Vec<Summary>,
}

/// Everything the lines read besides the records.
pub struct Facts<'a> {
    /// The medium the device runs from.
    pub medium: Medium,
    /// The time zone offset, in minutes.
    pub tz_min: i16,
    /// The files waiting in the Outbox.
    pub outbox: &'a [Waiting],
    /// What the last stick visit wrote.
    pub receipt: Option<&'a Receipt>,
    /// Each thing's date at a place (`None`: never checked) into how they read.
    pub age: &'a dyn Fn(&[Option<Text>]) -> Option<Age>,
    /// The vaults, open and locked.
    pub vaults: &'a Vaults,
    /// The master id of each seed the session holds, by fingerprint.
    pub keys: &'a [([u8; 4], [u8; 32])],
}

impl Facts<'_> {
    /// Seed `fp`'s master id: the session key's, else the one record `r` kept. `None` where two
    /// keys of the session have that fingerprint: which of them the plan means is not known.
    pub(crate) fn seed_id(
        &self,
        r: Option<&crate::record::Record>,
        fp: [u8; 4],
    ) -> Option<[u8; 32]> {
        let mut ids = self
            .keys
            .iter()
            .filter(|(f, _)| *f == fp)
            .map(|(_, id)| *id);
        match ids.next() {
            Some(id) => ids.all(|other| other == id).then_some(id),
            None => r?.id_of(fp),
        }
    }

    /// Whether an open or known vault holds the wallet with id `id` (hex).
    pub fn wallet_in_a_vault(&self, id: &str) -> bool {
        let open = |o: &OpenVault| o.wallets.iter().any(|(_, w)| w == id);
        self.vaults.summaries.iter().any(|s| s.holds_wallet_id(id))
            || (!id.is_empty() && self.vaults.open.iter().any(open))
    }
}

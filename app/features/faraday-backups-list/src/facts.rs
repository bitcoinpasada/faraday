//! What the rules read besides the records: the Outbox, the last visit's receipt, the ages of
//! dates, the open vaults and what is remembered of locked ones. Public facts only; the composite
//! gathers them from the session, the vault area and the wallets area's ages (`main`'s `Faraday`
//! fields the list read).

use faraday_port::values::Medium;
use faraday_text::Text;

/// A file waiting in the Outbox: its name and whether it holds a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    pub name: Text,
    pub secret: bool,
}

/// What the last stick visit wrote: the stick's label, the time, and each file it wrote with
/// whether it was read back (`verified`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub label: Text,
    pub time: Option<u64>,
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

/// An open vault, as the list reads it: the seeds it keeps (by fingerprint, each told by all 32
/// bytes of its master id) and the wallets its records describe.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenVault {
    pub keys: Vec<[u8; 4]>,
    /// (descriptor checksum, wallet id in hex).
    pub wallets: Vec<(Text, Text)>,
}

/// Where a vault file stands against what was written to a stick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Currency {
    /// Written to the stick with this label and unchanged since.
    Current(Text),
    NeverWritten,
    Changed,
    Unchanged,
}

/// A vault file seen this power-on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultFile {
    pub name: Text,
    /// The open vault it is, by index.
    pub open: Option<usize>,
    pub sha: Option<[u8; 32]>,
    /// A summary is remembered of it.
    pub summarised: bool,
    pub currency: Option<Currency>,
}

/// What is remembered of a locked vault when it was open (`main`'s `VaultSummary`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub name: Text,
    /// The seeds it holds, by fingerprint, and each one's master id where one is kept.
    pub keys: Vec<[u8; 4]>,
    pub ids: Vec<Option<[u8; 32]>>,
    /// Each wallet's name and shape.
    pub wallets: Vec<(Text, Text)>,
    pub sums: Vec<Text>,
    pub wallet_ids: Vec<Text>,
    /// The hashes of the files seen to be copies of it.
    pub copies: Vec<[u8; 32]>,
    /// The ids of the wallets whose plan it keeps.
    pub plan_ids: Vec<Text>,
}

impl Summary {
    pub fn holds_wallet_id(&self, id: &str) -> bool {
        !id.is_empty() && self.wallet_ids.iter().any(|w| w == id)
    }

    pub fn plans_wallet_id(&self, id: &str) -> bool {
        self.plan_ids.iter().any(|w| w == id)
    }
}

/// The vaults, open and locked.
#[derive(Default)]
pub struct Vaults {
    pub open: Vec<OpenVault>,
    pub files: Vec<VaultFile>,
    pub summaries: Vec<Summary>,
}

/// Everything the lines read besides the records.
pub struct Facts<'a> {
    pub medium: Medium,
    pub tz_min: i16,
    pub outbox: &'a [Waiting],
    pub receipt: Option<&'a Receipt>,
    /// Each thing's date at a place (`None`: never checked) into how they read.
    pub age: &'a dyn Fn(&[Option<Text>]) -> Option<Age>,
    pub vaults: &'a Vaults,
    /// The master id of each seed the session holds, by fingerprint.
    pub keys: &'a [([u8; 4], [u8; 32])],
}

impl Facts<'_> {
    /// Seed `fp`'s master id: the session key's, else the one record `r` kept.
    pub(crate) fn seed_id(
        &self,
        r: Option<&crate::record::Record>,
        fp: [u8; 4],
    ) -> Option<[u8; 32]> {
        self.keys
            .iter()
            .find(|(f, _)| *f == fp)
            .map(|(_, id)| *id)
            .or_else(|| r?.id_of(fp))
    }

    /// Whether an open or known vault holds the wallet with id `id` (hex).
    pub fn wallet_in_a_vault(&self, id: &str) -> bool {
        self.vaults.summaries.iter().any(|s| s.holds_wallet_id(id))
    }
}

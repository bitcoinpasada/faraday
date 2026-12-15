use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_bip::silent_wallet::SilentWallet;
use faraday_kernel::{AtLock, Derived, FileId, Flow, Public, View, WalletId};
use faraday_keys::vault::VaultId;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_text_field::{Rules, State as Field};

use crate::Step;
use crate::payment::Verdict;
use faraday_kernel::shared::silent::RecordCheck;

/// What the page's work was done for: the cache's key. A change of any of it works the page out
/// again. It holds what the work reads and not the session's whole edit count, which moves with
/// changes the page is sent no notice of (a file renamed, a backup marked checked, the entropy
/// pool refilled): the page then stays as it was.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct ShownOf {
    pub(crate) key: Option<Fingerprint>,
    pub(crate) label: u32,
    pub(crate) wallet: Option<WalletId>,
    /// The wallet's record, labels counted, where the page is a wallet's.
    pub(crate) record: Option<WalletPolicy>,
    /// The fingerprints of the loaded keys, in their order: what the addresses are derived from.
    pub(crate) loaded: Vec<Fingerprint>,
    /// The page's key waits for its backup.
    pub(crate) held: bool,
    pub(crate) network: Network,
    /// The DNS record's name and domain as typed.
    pub(crate) dns: (Text, Text),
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
    /// The most labels the record (a wallet's page) or the session's silent wallet for the key
    /// (a key's page) has handed out.
    pub(crate) handed: u32,
    /// The record the page is of (the wallet's, or the key's at account 0): its identity, public
    /// values only. None where no loaded key gives the points of a key's page.
    pub(crate) record: Option<WalletPolicy>,
    /// The DNS record the typed name and domain make of the address.
    pub(crate) dns: Dns,
}

/// The DNS record of the address on show (BIP-353): which typed part is not a valid DNS name,
/// and once both are filled and valid the name as it reads and the record line.
#[derive(Public, Default)]
pub(crate) struct Dns {
    pub(crate) name_bad: bool,
    pub(crate) domain_bad: bool,
    /// The name and the domain that made the record, and the record.
    pub(crate) record: Option<(Text, Text, Text)>,
}

/// The two fields of the DNS record.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum DnsField {
    /// The name before the `@`.
    Name,
    /// The domain after it.
    Domain,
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
    /// The most labels this session's pages have handed out for each record (fingerprint, account,
    /// scan and spend points), kept whichever page is open and never lowered.
    #[lock(public)]
    pub(crate) handed_out: Vec<WalletPolicy>,
    /// The raises a vault refused that were told: by vault, the vault's version when told, whether
    /// the refusal holds until the vault changes (read-only, no room) and the record sent. One that
    /// holds is told once until the vault's version moves; another, until the count is raised again.
    #[lock(public)]
    pub(crate) told: Vec<(VaultId, u64, bool, WalletPolicy)>,
    /// The raises a vault could not take for want of memory or a seal that could not write, one
    /// for each record at its highest count: each sent again at the next press, storage event and worker answer.
    #[lock(public)]
    pub(crate) pending: Vec<WalletPolicy>,
    /// The session wallet this is the page of, once there is one.
    #[lock(public)]
    pub(crate) wallet: Option<WalletId>,
    /// The page's work, kept by what it was derived from; worked out in `update` only.
    #[lock(public)]
    pub(crate) shown: Derived<ShownOf, Shown>,
    /// The session's answer to the wallet added is awaited.
    #[lock(public)]
    pub(crate) adding: bool,
    /// The files being read for a check of a payment.
    #[lock(typed)]
    pub(crate) gather: Option<Gather>,
    /// What the last check of a payment came to: public values.
    #[lock(public)]
    pub(crate) answered: Option<Verdict>,
    /// The DNS record's name, as typed: the text-field part's field.
    #[lock(typed)]
    pub(crate) name: Field,
    /// The DNS record's domain, as typed.
    #[lock(typed)]
    pub(crate) domain: Field,
    /// The field typing goes to, if one.
    #[lock(public)]
    pub(crate) focus: Option<DnsField>,
    /// The record file the Outbox took, for the take-away.
    #[lock(public)]
    pub(crate) record: Option<RecordFile>,
}

/// The record file the Outbox took, which the take-away offers to write: its name is public.
#[derive(Public, PartialEq, Eq)]
pub struct RecordFile {
    /// The name the record was put under.
    pub(crate) name: Text,
    /// The take-away's Write was pressed: a file that leaves the Outbox is then written.
    pub(crate) wrote: bool,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Silent>;

/// The most characters either DNS field takes: BIP-353's owner name is at most 253.
const DNS_MAX: usize = 253;

impl Silent {
    pub(crate) fn new() -> Silent {
        Silent {
            at: Step::Key,
            key: None,
            label: 0,
            handed_out: Vec::new(),
            told: Vec::new(),
            pending: Vec::new(),
            wallet: None,
            shown: Derived::default(),
            adding: false,
            gather: None,
            answered: None,
            name: Field::new(Rules::public().capped(DNS_MAX)),
            domain: Field::new(Rules::public().capped(DNS_MAX)),
            focus: None,
            record: None,
        }
    }

    /// Make another record: the flow begins again at its key. What this session's pages handed
    /// out stays, as `handed_out`, `told` and `pending` say what the vaults were sent.
    pub(crate) fn another(&mut self) {
        *self = Silent {
            handed_out: core::mem::take(&mut self.handed_out),
            told: core::mem::take(&mut self.told),
            pending: core::mem::take(&mut self.pending),
            ..Silent::new()
        };
    }

    /// The most labels handed out for `rec`'s record in this session.
    pub(crate) fn count(&self, rec: &SilentWallet) -> u32 {
        self.handed_out
            .iter()
            .filter_map(WalletPolicy::silent)
            .filter(|w| same_record(w, rec))
            .map(|w| w.labels)
            .max()
            .unwrap_or(0)
    }

    /// Keeps `rec.labels` as the record's count unless a higher one is kept.
    pub(crate) fn keep(&mut self, rec: &SilentWallet) {
        let at = self
            .handed_out
            .iter()
            .position(|p| p.silent().is_some_and(|w| same_record(w, rec)));
        match at {
            Some(i)
                if self.handed_out[i]
                    .silent()
                    .is_some_and(|w| w.labels >= rec.labels) => {}
            Some(i) => self.handed_out[i] = WalletPolicy::of_silent(rec.clone()),
            None => self.handed_out.push(WalletPolicy::of_silent(rec.clone())),
        }
    }

    /// What the page's work was done for, as the view stands.
    pub(crate) fn shown_of(&self, view: &View<'_>) -> ShownOf {
        let keys = view.session.keys();
        let record = self.wallet.and_then(|id| {
            let w = view.session.wallet(id)?;
            Some(w.policy.clone())
        });
        let fp = record
            .as_ref()
            .and_then(WalletPolicy::silent)
            .map(|w| w.fingerprint)
            .or(self.key);
        ShownOf {
            key: self.key,
            label: self.label,
            wallet: self.wallet,
            record,
            loaded: (0..keys.len())
                .filter_map(|i| keys.info(i).map(|k| k.fingerprint))
                .collect(),
            held: fp.is_some_and(|fp| crate::update::held(view, fp)),
            network: keys.network(),
            dns: (
                Text::of(self.name.read(0).text()),
                Text::of(self.domain.read(0).text()),
            ),
        }
    }

    /// The page's work, where it was worked out for what the view holds now.
    pub(crate) fn shown<'a>(&'a self, view: &View<'_>) -> Option<&'a Shown> {
        self.shown.get(&self.shown_of(view))
    }
}

/// Whether two records are the same wallet: the same key, account and points.
pub(crate) fn same_record(a: &SilentWallet, b: &SilentWallet) -> bool {
    a.fingerprint == b.fingerprint
        && a.account == b.account
        && a.scan == b.scan
        && a.spend == b.spend
}

/// A wallet's fingerprint as the name a file or a wallet takes: the same eight hex digits the
/// screens show.
pub(crate) fn fp_name(fp: Fingerprint) -> Text {
    Text::from_utf8_lossy(&fp.to_hex())
}

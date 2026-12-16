//! The kinds of file Faraday writes for a wallet, one row each (`main`'s `public_kind.rs`): what
//! the file is, the wallet app that reads it (each variant's comment), and whether making it is a
//! job on the worker ([`ROWS`]). Another wallet app's file is one new variant and row here and its
//! making in [`crate::files`].
//!
//! The numbers are the kinds' wire values; they do not change. A value read from anywhere else
//! (a message, a file, a saved box) names a kind only when it is one of the rows: no other value
//! is guessed into the nearest kind.

/// A kind of public file.
#[derive(Copy, PartialEq, Eq, faraday_kernel::Public)]
#[repr(u8)]
pub enum PublicFile {
    /// The descriptor as text; any wallet app.
    Descriptor = 1,
    /// The multisig config; Coldcard, Keystone and Passport.
    MultisigConfig = 2,
    /// The backup sheet as a PDF; to print.
    BackupSheet = 3,
    /// The split shares, their sheets and pictures; Faraday's own.
    SplitShares = 4,
    /// The wallet's `.json`; Sparrow.
    WalletJson = 5,
    /// The BIP 129 descriptor record; Nunchuk.
    Bsms = 6,
    /// The `importdescriptors` file; Bitcoin Core.
    CoreImport = 7,
    /// The descriptor's code as a labelled picture; any wallet app.
    DescriptorQr = 8,
    /// The import for Bitcoin Core before 29.
    CoreBefore29 = 9,
    /// The wallet file; Electrum.
    Electrum = 10,
    /// The config; Caravan.
    Caravan = 11,
    /// The `addwallet` command; Specter DIY.
    SpecterDiy = 12,
    /// The wallet file; Wasabi.
    Wasabi = 13,
    /// The `addwallet` command's codes as labelled pictures; Specter DIY.
    SpecterDiyQr = 14,
    /// A silent payments wallet's BIP-392 descriptor: not written here (it carries the scan key
    /// and goes through the secret sheet).
    SpDescriptor = 15,
}

/// One kind's row.
struct Row {
    kind: PublicFile,
    /// Making it rebuilds a wallet to check it, or makes several pictures or PDFs: a job on the
    /// worker when a person asks.
    slow: bool,
}

const fn row(kind: PublicFile, slow: bool) -> Row {
    Row { kind, slow }
}

/// Every kind.
const ROWS: [Row; 15] = [
    row(PublicFile::Descriptor, false),
    row(PublicFile::MultisigConfig, true),
    row(PublicFile::BackupSheet, false),
    row(PublicFile::SplitShares, true),
    row(PublicFile::WalletJson, false),
    row(PublicFile::Bsms, false),
    row(PublicFile::CoreImport, false),
    row(PublicFile::DescriptorQr, false),
    row(PublicFile::CoreBefore29, false),
    row(PublicFile::Electrum, false),
    row(PublicFile::Caravan, false),
    row(PublicFile::SpecterDiy, false),
    row(PublicFile::Wasabi, false),
    row(PublicFile::SpecterDiyQr, true),
    row(PublicFile::SpDescriptor, false),
];

impl PublicFile {
    /// The kind a wire value names; `None` for a value that names none.
    #[must_use]
    pub fn from_wire(n: u8) -> Option<Self> {
        ROWS.iter().map(|r| r.kind).find(|k| *k as u8 == n)
    }

    /// The wire value of the kind.
    #[must_use]
    pub fn wire(self) -> u8 {
        self as u8
    }

    /// Whether a person's press on the kind is a job on the worker.
    #[must_use]
    pub fn slow(self) -> bool {
        ROWS.iter().any(|r| r.kind == self && r.slow)
    }

    /// Every kind, in the rows' order.
    pub fn all() -> impl Iterator<Item = PublicFile> {
        ROWS.iter().map(|r| r.kind)
    }
}

/// The kinds the sheet offers, in its order (`main`'s Public files rows): the descriptor and its
/// picture, the wallet's `.json`, the multisig config, the backup sheet, the split sheets, BIP
/// 129's record, Bitcoin Core's import, then the other software's files, Specter DIY's picture
/// after its command. A wallet is offered those it has ([`offers`]).
pub const OFFERED: [PublicFile; 14] = [
    PublicFile::Descriptor,
    PublicFile::DescriptorQr,
    PublicFile::WalletJson,
    PublicFile::MultisigConfig,
    PublicFile::BackupSheet,
    PublicFile::SplitShares,
    PublicFile::Bsms,
    PublicFile::CoreImport,
    PublicFile::CoreBefore29,
    PublicFile::Electrum,
    PublicFile::Caravan,
    PublicFile::SpecterDiy,
    PublicFile::SpecterDiyQr,
    PublicFile::Wasabi,
];

/// Whether the wallet `p` has a file of kind `what` the sheet offers (`main`'s rows): a
/// multisig config and split sheets only where they rebuild the wallet, BIP 129's record for a
/// `wsh` or `sh(wsh)` multisig, Bitcoin Core's import for any wallet but a silent payments one,
/// and each other software's file where it writes one. `held` is that the wallet is a silent
/// payments one whose key waits for its backup: its descriptor is its address, which has no
/// picture then. A lookup.
#[must_use]
pub fn offers(p: &faraday_bip::policy::WalletPolicy, held: bool, what: PublicFile) -> bool {
    use faraday_bip::policy::{Template, Wrapper};
    use faraday_intake::rebuild::{Rebuilt, rebuilt_as};
    if !OFFERED.contains(&what) {
        return false;
    }
    match what {
        PublicFile::MultisigConfig => matches!(rebuilt_as(p), Some(Rebuilt::Config(_))),
        PublicFile::SplitShares => rebuilt_as(p).is_some(),
        PublicFile::Bsms => matches!(
            p.template(),
            Template::Multi {
                wrapper: Wrapper::Wsh | Wrapper::ShWsh,
                ..
            }
        ),
        PublicFile::CoreImport => p.silent().is_none(),
        PublicFile::CoreBefore29 => faraday_bip::core_import::writes_pair(p),
        PublicFile::Electrum => faraday_intake::electrum::writes(p),
        PublicFile::Caravan => faraday_intake::caravan::writes(p),
        PublicFile::DescriptorQr => !held,
        PublicFile::SpecterDiy | PublicFile::SpecterDiyQr => faraday_intake::specter_diy::writes(p),
        PublicFile::Wasabi => faraday_intake::single_key::wasabi_writes(p),
        PublicFile::Descriptor
        | PublicFile::WalletJson
        | PublicFile::BackupSheet
        | PublicFile::SpDescriptor => true,
    }
}

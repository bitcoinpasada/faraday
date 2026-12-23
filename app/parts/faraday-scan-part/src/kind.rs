//! What a code read is (`main`'s `scan_read::Kind`, `docs/SCANNING.md` §2): the one classifier
//! every scanner and Paste go through, so the camera and Paste name and take the same kinds.
//! A secret is told apart on the one code read ([`crate::secret_kind`]); anything else once a
//! transfer in parts is whole, from what Files would file it as ([`crate::public_kind`]).
//! The words that name a kind are the owner's (this part holds no strings).

use faraday_forms::Form;
use faraday_kernel::ScanFor;

/// Whether a kind is a whole key of its form or a part of a set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    /// A whole key.
    Whole,
    /// A part of a set (a share).
    Part,
}

/// What a scanner that loads a seed does with a kind ([`Kind::route`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// A whole key it loads at once, of the form.
    Load(Form),
    /// A part of a set, which goes to its form's collection.
    Part(Form),
    /// A whole key of one line of text, which goes to its form in Add a key and loads there: an
    /// extended private key, whose refusals (a key that is not a master key, the other
    /// network's) are the typed form's.
    Line(Form),
    /// A Krux code, opened under its passphrase on its own sheet.
    Sheet,
    /// Not a form: the kind's row of `docs/SCANNING.md` §4.2.
    Other,
}

/// What a code is: §2's kinds. Public: the kind is said, never the code.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 12 to 24 BIP-39 words whose checksum holds.
    SeedWords,
    /// A SeedQR's 48 or 96 digits.
    SeedQr,
    /// A CompactSeedQR's 16 or 32 bytes.
    CompactSeedQr,
    /// A codex32 string with share index `s`.
    Codex32Secret,
    /// A codex32 string with another share index.
    Codex32Share,
    /// A SLIP-39 share.
    Slip39Share,
    /// Words of a BIP-39 list that are no BIP-39 seed.
    BadChecksum,
    /// English words whose BIP-39 checksum fails and that are a standard or segwit Electrum
    /// seed: taken only typed on its own form (`docs/KEY-FORMS.md` §8.1).
    ElectrumSeed,
    /// 24 English words that are an LND aezeed by its own checksum.
    Aezeed,
    /// A WIF private key.
    Wif,
    /// An extended private key.
    Xprv,
    /// `ur:crypto-seed`.
    UrSeed,
    /// A Nostr secret key, `nsec1…`.
    Nostr,
    /// BIP-392's silent payments spend private key, alone or in an `sp()` descriptor.
    SpendKey,
    /// A GPG key's paperkey, in either of its forms.
    Paperkey,
    /// One `otpauth://` URI.
    Totp,
    /// Vault entries: `field: value` lines, several `otpauth://` URIs.
    Entries,
    /// A PSBT.
    Psbt,
    /// A finished transaction.
    Transaction,
    /// A wallet description.
    Wallet,
    /// A multisig config with keys left off.
    SplitSheets,
    /// An account key.
    AccountKey,
    /// An address.
    Address,
    /// A `bitcoin:` URI (BIP-21).
    PaymentRequest,
    /// A silent payment address.
    SilentAddress,
    /// A signed message.
    Message,
    /// An armoured GPG public key.
    Gpg,
    /// A file Faraday keeps as it came: a Faraday file envelope, a vault, a PDF, a sheet.
    File,
    /// BIP-329 labels.
    Labels,
    /// A Lightning invoice.
    Invoice,
    /// A web address.
    Web,
    /// A Krux encrypted code: the last arm, after every stricter kind has said no.
    Kef,
    /// Printable text that is none of these.
    Text,
    /// Bytes that are none of these.
    Unreadable,
}

impl Kind {
    /// Whether the kind is a secret: never filed by a scanner, never shown.
    pub fn secret(self) -> bool {
        matches!(
            self,
            Kind::SeedWords
                | Kind::SeedQr
                | Kind::CompactSeedQr
                | Kind::Codex32Secret
                | Kind::Codex32Share
                | Kind::Slip39Share
                | Kind::BadChecksum
                | Kind::ElectrumSeed
                | Kind::Aezeed
                | Kind::Wif
                | Kind::Xprv
                | Kind::UrSeed
                | Kind::Nostr
                | Kind::SpendKey
                | Kind::Paperkey
                | Kind::Totp
                | Kind::Entries
        )
    }

    /// The form the kind is, whole or a part, or none.
    pub fn form(self) -> Option<(Form, Piece)> {
        match self {
            Kind::SeedWords | Kind::SeedQr | Kind::CompactSeedQr => {
                Some((Form::Words, Piece::Whole))
            }
            Kind::Codex32Secret => Some((Form::Codex32, Piece::Whole)),
            Kind::Codex32Share => Some((Form::Codex32, Piece::Part)),
            Kind::Slip39Share => Some((Form::Slip39, Piece::Part)),
            Kind::Kef => Some((Form::Krux, Piece::Whole)),
            // Every xprv: whether it is a master key is the form's to say.
            Kind::Xprv => Some((Form::Xprv, Piece::Whole)),
            Kind::BadChecksum
            | Kind::ElectrumSeed
            | Kind::Aezeed
            | Kind::Wif
            | Kind::UrSeed
            | Kind::Nostr
            | Kind::SpendKey
            | Kind::Paperkey
            | Kind::Totp
            | Kind::Entries
            | Kind::Psbt
            | Kind::Transaction
            | Kind::Wallet
            | Kind::SplitSheets
            | Kind::AccountKey
            | Kind::Address
            | Kind::PaymentRequest
            | Kind::SilentAddress
            | Kind::Message
            | Kind::Gpg
            | Kind::File
            | Kind::Labels
            | Kind::Invoice
            | Kind::Web
            | Kind::Text
            | Kind::Unreadable => None,
        }
    }

    /// What a scanner that loads a seed does with the kind, read from its form and whether it is
    /// whole or a part (`docs/KEY-FORMS.md` §3.3). Every form is named, so a form added to the
    /// table fails to compile here until it is said what a scanner does with it.
    pub fn route(self) -> Route {
        let Some((form, piece)) = self.form() else {
            return Route::Other;
        };
        match (form, piece) {
            (Form::Words | Form::Codex32, Piece::Whole) => Route::Load(form),
            (Form::Codex32 | Form::Slip39, Piece::Part) => Route::Part(form),
            (Form::Krux, Piece::Whole) => Route::Sheet,
            // No kind is a whole SLIP-39 or Seed XOR key, a part of a words, Seed XOR or Krux key.
            (Form::Slip39 | Form::Xor, Piece::Whole)
            | (Form::Words | Form::Xor | Form::Krux, Piece::Part) => Route::Other,
            (Form::Xprv, Piece::Whole) => Route::Line(form),
            // A hex seed has no kind (hex text is any text), and nothing is a part of an xprv or
            // a hex seed.
            (Form::Xprv, Piece::Part) | (Form::HexSeed, _) => Route::Other,
            // Electrum's words have no scan kind: a scanned run of words is BIP-39's
            // (`docs/KEY-FORMS.md` §8.1).
            (Form::Electrum, _) => Route::Other,
        }
    }

    /// Whether the kind is a whole seed a scanner that loads one takes: a Krux code is not, it
    /// is opened on its own sheet first.
    pub fn seed(self) -> bool {
        matches!(self.route(), Route::Load(_))
    }

    /// The form of shares or a secret a scanner sends to Add a key's form for it, if the kind is
    /// one: read from `route`.
    pub fn part_form(self) -> Option<Form> {
        match self.route() {
            Route::Part(form) | Route::Load(form @ Form::Codex32) => Some(form),
            Route::Load(_) | Route::Line(_) | Route::Sheet | Route::Other => None,
        }
    }
}

/// Whether a scan for `ask` takes `kind` into its flow, and so hands it on rather than showing
/// the read card (`main`'s `scan_read::asked`, `docs/SCANNING.md` §4.3). A lookup.
///
/// Home's Scan, a text scan and a backup copy's check take every kind (`Any`, `Text`,
/// `CheckCopy`): a copy check compares whatever it reads and never loads it, and Back up's
/// comparison names what is not a SeedQR. A file or address scan takes every kind that is no
/// secret; a PSBT scan
/// takes a PSBT; a wallet scan takes a wallet description, split sheets and an account key; a
/// key slot's scan an account key or a wallet, and Make a new wallet's also a seed or a share; a
/// cosigner's an account key; a key scan takes
/// what a seed form routes (`Kind::route`), and Add a key's own Scan Electrum's seed words too;
/// a sweep scan a WIF and a PSBT; a message scan takes text; the scans that file nothing
/// (a tool's text, a timestamp's header and hash, a multisig setup, My seed's Compare, an
/// invoice) take only what their asker judges (`docs/SCANNING.md` §1). Home's Scan takes an
/// account key too while a wallet being made waits for one (`HomeForSlot`).
pub fn asked(ask: ScanFor, kind: Kind) -> bool {
    match ask {
        ScanFor::Text => true,
        // Spend from a backup's intake takes what its card names and can act on: a seed in any of
        // its three forms or in a Krux code, a SLIP-39 share or a codex32 string, a wallet's
        // description or a split sheet of one, and a PSBT. The other kinds are named on the scanner's line.
        ScanFor::Any | ScanFor::Description => matches!(
            kind,
            Kind::Kef
                | Kind::SeedWords
                | Kind::SeedQr
                | Kind::CompactSeedQr
                | Kind::Slip39Share
                | Kind::Codex32Share
                | Kind::Codex32Secret
                | Kind::Wallet
                | Kind::SplitSheets
                | Kind::Psbt
        ),
        // Home's Scan takes the kinds that have a destination on next: a seed in any of its three
        // forms, to the seed sheet; a wallet description, loaded as a wallet; a PSBT, filed or
        // added to the spend under way; a GPG file, filed. Each lands on Home with its row marked (F356). Every other
        // kind is named on its line (`docs/SCANNING.md` §4.3).
        ScanFor::Home => matches!(
            kind,
            Kind::SeedWords
                | Kind::SeedQr
                | Kind::CompactSeedQr
                | Kind::Wallet
                | Kind::Psbt
                | Kind::Gpg
        ),
        // A scan that files nothing secret never takes one: it is carded with its ways.
        ScanFor::File | ScanFor::Address => !kind.secret(),
        ScanFor::Psbt => kind == Kind::Psbt,
        // Check a signer's cards take a PSBT or a finished transaction, and nothing else.
        ScanFor::CheckSent | ScanFor::CheckReturned => {
            matches!(kind, Kind::Psbt | Kind::Transaction)
        }
        ScanFor::Wallet => matches!(kind, Kind::Wallet | Kind::SplitSheets | Kind::AccountKey),
        // A key slot takes an account key or a wallet; a cosigner an account key
        // (`main`'s `scan_read::asked`).
        ScanFor::Xpub(_) => matches!(kind, Kind::AccountKey | Kind::Wallet),
        // Make a new wallet's slot also takes a seed, a codex32 or SLIP-39 share, and a Krux code:
        // each loads the slot's key (`main`'s `read_into_slot` and `scan_lands`).
        ScanFor::SlotKey(_) => {
            matches!(kind, Kind::AccountKey | Kind::Wallet)
                || matches!(kind.route(), Route::Load(_) | Route::Part(_) | Route::Sheet)
        }
        // Home's Scan while a slot of a wallet being made waits for a cosigner's key.
        ScanFor::HomeForSlot => kind == Kind::AccountKey || asked(ScanFor::Home, kind),
        ScanFor::Cosigner => kind == Kind::AccountKey,
        // A Krux scan answers a Krux encrypted code whole.
        ScanFor::Krux => kind == Kind::Kef,
        ScanFor::Key => kind.route() != Route::Other,
        // A wallet's key scanner takes a seed and a form's line or part; a Krux code is carded
        // with its way, as it is opened on its own sheet first.
        ScanFor::WalletKey(_) => !matches!(kind.route(), Route::Other | Route::Sheet),
        // Add a key's own Scan takes Electrum's seed words too, and opens its Electrum form with
        // them in (`docs/KEY-FORMS.md` §8.1); every other key scan names them.
        ScanFor::AddKey => kind.route() != Route::Other || kind == Kind::ElectrumSeed,
        // Sweep takes a WIF and then its PSBT (`main`'s `sweep_scanned`).
        ScanFor::Sweep => matches!(kind, Kind::Wif | Kind::Psbt),
        // Sign a message takes plain text alone (`main`'s `message_scanned`); Check a message
        // takes a signed message and plain text (`main`'s Files scan, which carded it with the
        // Check way) and names every secret, where `main`'s Home scan routed one to its form.
        ScanFor::Message => kind == Kind::Text,
        ScanFor::CheckMessage => matches!(kind, Kind::Message | Kind::Text),
        // A vault's setup code scan takes a TOTP code and vault entries; the paperkey scan
        // hands every code to the restore, which checks each line (`main`'s
        // `entry_code_scanned`, `gpg_paperkey_scanned`).
        ScanFor::Entries => matches!(kind, Kind::Totp | Kind::Entries),
        ScanFor::Paperkey => true,
        ScanFor::GpgPublic => kind == Kind::Gpg,
        // A backup copy's check compares whatever it reads and never loads it: every read goes
        // to Back up's comparison, which names what is not a SeedQR (`main`'s `copy_scanned`).
        ScanFor::CheckCopy | ScanFor::CheckKef => true,
        // Convert's Check my copy takes the form of code its result is, and names every other
        // kind on the line, the other SeedQR form among them (`main`'s `convert_copy_scanned`).
        ScanFor::CheckSeedQr { compact } => {
            kind == if compact {
                Kind::CompactSeedQr
            } else {
                Kind::SeedQr
            }
        }
        // A tool's field takes any code that is no secret, and judges it as typed text.
        ScanFor::ToolText => !kind.secret(),
        // Decode a Lightning invoice takes an invoice or an offer; the rest is carded.
        ScanFor::Invoice => kind == Kind::Invoice,
        // Check a timestamp's header and hash: what is no other kind, judged by the check.
        ScanFor::OtsHeader | ScanFor::OtsFileHash => matches!(kind, Kind::Text | Kind::Unreadable),
        // Check a multisig setup takes a wallet description, and carries no other kind over.
        ScanFor::MultisigSetup => kind == Kind::Wallet,
        // My seed's Compare takes a key, an address or a wallet, judged as typed text is: any
        // code that is no secret.
        ScanFor::SeedCompare => !kind.secret(),
        // Every whole file goes to Transfer, a secret too: its hold decides.
        ScanFor::Transfer => true,
    }
}

/// Whether reading `kind` for a scan asked for `ask` loads a key, which waits for the stick to
/// be out (`main` refused it at the scanner, before dispatch).
pub fn loads_a_key(ask: ScanFor, kind: Kind) -> bool {
    // The paperkey scan reads nothing while a stick is in, whatever the code is.
    ask == ScanFor::Paperkey
        || matches!(
            ask,
            ScanFor::Key
                | ScanFor::WalletKey(_)
                | ScanFor::AddKey
                | ScanFor::Any
                | ScanFor::Description
                | ScanFor::Home
                | ScanFor::HomeForSlot
                | ScanFor::SlotKey(_)
                | ScanFor::Krux
        ) && kind.route() != Route::Other
}

//! The calculators' state: the calculator open, what is typed (one entry, or one per amount of
//! Units), how it is read and what it worked out. Everything typed or worked out from it goes at
//! a lock.

use faraday_kernel::{AtLock, Flow, Public, Waiting, plain_at_lock};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Rules, State as Field};

/// What typing puts in one field, characters (`main`'s typed line).
pub const TYPED_MAX: usize = 1024;
/// What a scan, a file or a fill puts in a field, characters (`main`'s `FIELD_MAX`).
pub const FILL_MAX: usize = 8192;
/// The most amounts Units holds at once, one tab each.
pub const MAX_AMOUNTS: usize = 6;
/// Every satoshi there will ever be.
pub const MAX_SATS: u64 = 2_100_000_000_000_000;

/// The calculators, in the order Tools lists them.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Hash a value.
    Hashes,
    /// Encode and decode values.
    Encodings,
    /// Read a descriptor.
    Descriptor,
    /// The calculator that converts a key between its forms.
    ConvertKey,
    /// Convert between bitcoin units.
    Units,
    /// Compile a miniscript policy.
    Miniscript,
}

impl Tool {
    /// Every calculator, in the order Tools lists them.
    pub const ALL: [Tool; 6] = [
        Tool::Hashes,
        Tool::Encodings,
        Tool::Descriptor,
        Tool::ConvertKey,
        Tool::Units,
        Tool::Miniscript,
    ];

    /// The ones with Scan and From Files: those whose input usually arrives as a code or a file.
    pub const fn takes_codes(self) -> bool {
        matches!(self, Tool::Descriptor | Tool::ConvertKey | Tool::Miniscript)
    }
}

/// How the Hashes field is read.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Read {
    /// Read the field as it looks: hex or text.
    Auto,
    /// Read the field as text.
    Text,
    /// Read the field as hex.
    Hex,
}

impl Read {
    /// Every reading, in the order drawn.
    pub const ALL: [Read; 3] = [Read::Auto, Read::Text, Read::Hex];
}

/// What a compiled policy is wrapped in.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Script {
    /// A segwit script.
    Segwit,
    /// A taproot script.
    Taproot,
}

impl Script {
    /// Every script wrapping, in the order drawn.
    pub const ALL: [Script; 2] = [Script::Segwit, Script::Taproot];
}

/// A calculator's steps: what it takes, then what it works out. Units is one card: its Input,
/// with its conversions under the field.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Card {
    /// The input card.
    Input,
    /// The result card.
    Result,
}

/// Where what the field holds came from, as Your choices names it: never the text itself, which
/// may be a mistyped secret.
#[derive(Public, PartialEq, Eq)]
pub enum Source {
    /// Typed or pasted.
    Typed,
    /// A scan's answer.
    Scanned,
    /// A held file, by its name.
    File(Text),
}

impl Source {
    pub(crate) fn duplicate(&self) -> Source {
        match self {
            Source::Typed => Source::Typed,
            Source::Scanned => Source::Scanned,
            Source::File(name) => Source::File(name.duplicate()),
        }
    }
}

plain_at_lock!(Tool, Read, Script, Card, Source);

/// One field: its text and, for Units, the unit it is typed in (0 sat, 1 BTC, 2 mBTC, 3 bits).
#[derive(AtLock)]
pub(crate) struct Entry {
    #[lock(typed)]
    pub(crate) field: Field,
    #[lock(session)]
    pub(crate) unit: u8,
}

impl Entry {
    pub(crate) fn new() -> Entry {
        Entry {
            // Typing is capped by characters in `update`; a fill by `FILL_MAX` characters, which
            // is at most four bytes each.
            field: Field::new(Rules::secret().capped(FILL_MAX * 4)),
            unit: 0,
        }
    }

    pub(crate) fn text(&self) -> &str {
        self.field.secret().as_str()
    }
}

/// What a row names.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Head {
    /// The bytes hashed.
    Bytes,
    /// The SHA-256 hash.
    Sha256,
    /// The double SHA-256 hash.
    Sha256d,
    /// The HASH160 hash.
    Hash160,
    /// The encoding the value is in.
    Encoding,
    /// The prefix of the value.
    Prefix,
    /// The version of the value.
    Version,
    /// The checksum of the value.
    Checksum,
    /// The checksum the descriptor was given with.
    Given,
    /// The descriptor with its checksum.
    WithChecksum,
    /// Whether the descriptor loads as a wallet.
    Wallet,
    /// The keys of the descriptor.
    Keys,
    /// The BIP-32 form of the key.
    Bip32,
    /// The legacy address.
    Legacy,
    /// The nested segwit address.
    NestedSegwit,
    /// The native segwit address.
    NativeSegwit,
    /// The taproot address.
    Taproot,
    /// The depth of the key.
    Depth,
    /// The fingerprint of the key.
    Fingerprint,
    /// The child index of the key.
    Child,
    /// A row that names the wallet descriptor.
    Descriptor,
    /// The ways the script can be spent.
    SpendPaths,
}

/// A value that is words, not data.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Word {
    /// The name of the Base58Check encoding.
    Base58Check,
    /// The name of the Base58 encoding.
    Base58,
    /// The name of the Bech32 encoding.
    Bech32,
    /// The name of the Bech32m encoding.
    Bech32m,
    /// The name of the hexadecimal encoding.
    Hex,
    /// The checksum holds.
    Holds,
    /// The checksum does not hold.
    DoesNotHold,
    /// The descriptor loads as a wallet on this device.
    OneThisDevice,
    /// The descriptor cannot be loaded.
    NotLoadable,
    /// The descriptor's keys need their origins.
    KeysNeedOrigins,
}

/// Why a calculator shows a line in place of rows.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Note {
    /// The value is not hex.
    NotHex,
    /// The value is in no encoding the calculator reads.
    NotEncoded,
    /// The value is not a descriptor.
    NotDescriptor,
    /// The value is an extended private key.
    ExtendedPrivate,
    /// The value is not a key.
    NotKey,
    /// The compiler refused: the policy.
    NotPolicy,
    /// The compiler refused: no script compiles.
    NoScript,
    /// A taproot script on a lone key.
    LoneKeyTaproot,
}

/// One fact of a result: what it names, and its data or its words, or both (a given checksum and
/// whether it holds). The data may be what a mistyped secret decodes to, so it is wiped.
#[derive(AtLock)]
pub(crate) struct Row {
    #[lock(public)]
    pub(crate) head: Head,
    #[lock(typed)]
    pub(crate) data: SecretText,
    #[lock(public)]
    pub(crate) word: Option<Word>,
}

/// What the open calculator worked out of what is typed.
#[derive(AtLock)]
pub(crate) struct Outcome {
    #[lock(typed)]
    pub(crate) rows: Vec<Row>,
    #[lock(public)]
    pub(crate) note: Option<Note>,
    /// The compiler's own message of a refusal.
    #[lock(typed)]
    pub(crate) detail: SecretText,
    /// Keys used twice, `(first, later)`, as the descriptor checksum's facts give them.
    #[lock(public)]
    pub(crate) repeats: Vec<(usize, usize)>,
    /// The descriptor is a wallet this device loads: Take to Wallets is offered.
    #[lock(public)]
    pub(crate) take: bool,
}

impl Outcome {
    pub(crate) fn rows(rows: Vec<Row>) -> Outcome {
        Outcome {
            rows,
            note: None,
            detail: SecretText::new(),
            repeats: Vec::new(),
            take: false,
        }
    }

    pub(crate) fn note(note: Note) -> Outcome {
        Outcome {
            note: Some(note),
            ..Outcome::rows(Vec::new())
        }
    }
}

/// The calculators' own state, as a step flow: the calculator open, its step, and what is typed
/// and worked out.
#[derive(AtLock)]
pub struct Calculators {
    #[lock(session)]
    tool: Tool,
    /// One entry, or one per amount of Units.
    #[lock(typed)]
    entries: Vec<Entry>,
    #[lock(session)]
    shown: usize,
    #[lock(session)]
    read_as: Read,
    #[lock(session)]
    script: Script,
    #[lock(session)]
    card: Card,
    /// The account keys of a held key file of several, one row each under the field's buttons.
    #[lock(session)]
    file_keys: Vec<Text>,
    /// What the shown entry works out to, worked out when it last changed.
    #[lock(typed)]
    outcome: Option<Outcome>,
    /// Where the shown entry's text came from.
    #[lock(session)]
    source: Option<Source>,
    /// The held file asked for: its answer is taken once, and only while it is live.
    #[lock(session)]
    pub(crate) asked: Waiting,
}

/// The state of the flow: the kernel's part and the calculators' own.
pub type State = Flow<Calculators>;

impl Calculators {
    pub(crate) fn new() -> Calculators {
        Calculators {
            tool: Tool::Hashes,
            entries: vec![Entry::new()],
            shown: 0,
            read_as: Read::Auto,
            script: Script::Segwit,
            card: Card::Input,
            file_keys: Vec::new(),
            outcome: None,
            source: None,
            asked: Waiting::default(),
        }
    }

    /// A lock empties the entries; one stands again before anything is typed.
    pub(crate) fn ensure(&mut self) {
        if self.entries.is_empty() {
            self.entries.push(Entry::new());
            self.shown = 0;
        }
    }

    /// The calculator open.
    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub(crate) fn read_as(&self) -> Read {
        self.read_as
    }

    pub(crate) fn script(&self) -> Script {
        self.script
    }

    pub(crate) fn card(&self) -> Card {
        self.card
    }

    pub(crate) fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }

    pub(crate) fn file_keys(&self) -> &[Text] {
        &self.file_keys
    }

    pub(crate) fn entry(&self) -> Option<&Entry> {
        self.entries.get(self.shown)
    }

    pub(crate) fn entry_mut(&mut self) -> Option<&mut Entry> {
        self.entries.get_mut(self.shown)
    }

    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub(crate) fn shown(&self) -> usize {
        self.shown
    }

    /// The text of the shown entry.
    pub(crate) fn text(&self) -> &str {
        self.entry().map_or("", Entry::text)
    }

    pub(crate) fn set_outcome(&mut self, o: Option<Outcome>) {
        self.outcome = o;
    }

    pub(crate) fn set_file_keys(&mut self, keys: Vec<Text>) {
        self.file_keys = keys;
    }

    pub(crate) fn set_read_as(&mut self, r: Read) {
        self.read_as = r;
    }

    pub(crate) fn set_script(&mut self, s: Script) {
        self.script = s;
    }

    pub(crate) fn set_card(&mut self, c: Card) {
        self.card = c;
    }

    pub(crate) fn source(&self) -> Option<&Source> {
        self.source.as_ref()
    }

    pub(crate) fn set_source(&mut self, s: Option<Source>) {
        self.source = s;
    }

    /// A calculator is chosen: one empty entry, the Input card, nothing held from the last.
    pub(crate) fn choose(&mut self, tool: Tool) {
        self.tool = tool;
        self.entries = vec![Entry::new()];
        self.shown = 0;
        self.card = Card::Input;
        self.file_keys = Vec::new();
        self.outcome = None;
        self.source = None;
        self.asked.forget();
    }

    /// Units: amount `i` is shown.
    pub(crate) fn show_amount(&mut self, i: usize) {
        if self.tool == Tool::Units && i < self.entries.len() {
            self.shown = i;
        }
    }

    /// Units: a new, empty amount, shown; none past [`MAX_AMOUNTS`].
    pub(crate) fn add_amount(&mut self) {
        if self.tool == Tool::Units && self.entries.len() < MAX_AMOUNTS {
            self.entries.push(Entry::new());
            self.shown = self.entries.len() - 1;
        }
    }

    /// Units: amount `i` goes; the last cannot. When the one shown goes, the one that took its
    /// place is shown.
    pub(crate) fn remove_amount(&mut self, i: usize) {
        if self.tool != Tool::Units || self.entries.len() <= 1 || i >= self.entries.len() {
            return;
        }
        self.entries.remove(i);
        self.shown = if i == self.shown {
            i.min(self.entries.len() - 1)
        } else if i < self.shown {
            self.shown - 1
        } else {
            self.shown
        };
    }

    /// None of the calculators' pages is shown any more.
    pub(crate) fn left(&mut self) {
        // The ticket count goes on, so an answer to an ask made before is never taken.
        self.asked.forget();
        let asked = core::mem::take(&mut self.asked);
        *self = Calculators::new();
        self.asked = asked;
    }
}

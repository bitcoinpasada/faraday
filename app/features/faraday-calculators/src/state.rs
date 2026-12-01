//! The calculators' state: the calculator open, what is typed (one entry, or one per amount of
//! Units), how it is read and what it worked out. Everything typed or worked out from it goes at
//! a lock.

use faraday_kernel::{AtLock, Public, Waiting, plain_at_lock};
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
    Hashes,
    Encodings,
    Descriptor,
    ConvertKey,
    Units,
    Miniscript,
}

impl Tool {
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
    Auto,
    Text,
    Hex,
}

impl Read {
    pub const ALL: [Read; 3] = [Read::Auto, Read::Text, Read::Hex];
}

/// What a compiled policy is wrapped in.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Script {
    Segwit,
    Taproot,
}

impl Script {
    pub const ALL: [Script; 2] = [Script::Segwit, Script::Taproot];
}

/// Which card of a calculator is drawn.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Card {
    Input,
    Result,
}

plain_at_lock!(Tool, Read, Script, Card);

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
            field: Field::new(Rules::any().capped(FILL_MAX * 4)),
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
    Bytes,
    Sha256,
    Sha256d,
    Hash160,
    Encoding,
    Prefix,
    Version,
    Checksum,
    Given,
    WithChecksum,
    Wallet,
    Keys,
    Bip32,
    Legacy,
    NestedSegwit,
    NativeSegwit,
    Taproot,
    Depth,
    Fingerprint,
    Child,
    Descriptor,
    SpendPaths,
}

/// A value that is words, not data.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Word {
    Base58Check,
    Base58,
    Bech32,
    Bech32m,
    Hex,
    Holds,
    DoesNotHold,
    OneThisDevice,
    NotLoadable,
    KeysNeedOrigins,
}

/// Why a calculator shows a line in place of rows.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Note {
    NotHex,
    NotEncoded,
    NotDescriptor,
    ExtendedPrivate,
    NotKey,
    /// The compiler refused: the policy.
    NotPolicy,
    /// The compiler refused: no script compiles.
    NoScript,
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
    #[lock(public)]
    pub(crate) warn: bool,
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

/// The calculators' state.
#[derive(AtLock)]
pub struct State {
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
    /// The held file asked for: its answer is taken once, and only while it is live.
    #[lock(session)]
    pub(crate) asked: Waiting,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            tool: Tool::Hashes,
            entries: vec![Entry::new()],
            shown: 0,
            read_as: Read::Auto,
            script: Script::Segwit,
            card: Card::Input,
            file_keys: Vec::new(),
            outcome: None,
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

    pub(crate) fn tool(&self) -> Tool {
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

    /// A calculator is chosen: one empty entry, the Input card, nothing held from the last.
    pub(crate) fn choose(&mut self, tool: Tool) {
        self.tool = tool;
        self.entries = vec![Entry::new()];
        self.shown = 0;
        self.card = Card::Input;
        self.file_keys = Vec::new();
        self.outcome = None;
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
        *self = State::new();
        self.asked = asked;
    }
}

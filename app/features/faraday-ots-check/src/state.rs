use faraday_kernel::{AtLock, FileId, Flow, Public, Waiting};
use faraday_ots::{Header, Proof};
use faraday_port::Text;
use faraday_text_field::{Rules, State as TextField};

use crate::Step;
use crate::read::{FIELD_CHARS, HashName, Why};

/// The flow's own state: public data throughout (a proof, a digest, a header), kept until the
/// tool is left. No file's bytes are kept: a file is asked for again where it must be hashed
/// under another operation.
#[derive(AtLock)]
pub struct OtsCheck {
    #[lock(public)]
    pub(crate) at: Step,
    #[lock(session)]
    pub(crate) proof: Option<ProofGiven>,
    #[lock(public)]
    pub(crate) file: Option<FileGiven>,
    #[lock(session)]
    pub(crate) header: Option<HeaderGiven>,
    /// What is typed in each field.
    #[lock(typed)]
    pub(crate) hash_text: TextField,
    #[lock(typed)]
    pub(crate) header_text: TextField,
    #[lock(public)]
    pub(crate) typing: Option<Field>,
    /// Why a card refused what it was given.
    #[lock(public)]
    pub(crate) refused: [Option<Why>; 3],
    #[lock(public)]
    pub(crate) shown: Option<ResultShown>,
    /// The file asked for or hashed, whose answer is awaited.
    #[lock(public)]
    pub(crate) waiting: Waiting,
    /// A scan for the header was asked.
    #[lock(public)]
    pub(crate) scanning: bool,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<OtsCheck>;

/// The three cards that take a value, in the order of the steps.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Which {
    Proof,
    File,
    Header,
}

/// The two fields typing goes to.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Field {
    Hash,
    Header,
}

/// Where a value came from.
#[derive(Public, PartialEq, Eq)]
pub enum Named {
    File(Text),
    Typed,
    Scanned,
    /// A SHA-256 read from a text file of this name.
    DigestFrom(Text),
}

pub struct ProofGiven {
    pub(crate) name: Named,
    pub(crate) id: Option<FileId>,
    pub(crate) proof: Proof,
}

pub struct HeaderGiven {
    pub(crate) name: Named,
    pub(crate) id: Option<FileId>,
    pub(crate) header: Header,
}

faraday_kernel::plain_at_lock!(ProofGiven, HeaderGiven);

/// The file a proof stamps, as hashes: the SHA-256 until a proof is in, then the one the proof
/// names.
#[derive(Public)]
pub struct FileGiven {
    pub(crate) name: Named,
    /// The held file, none where only a digest was given.
    pub(crate) id: Option<FileId>,
    pub(crate) digests: Vec<(HashName, Vec<u8>)>,
    pub(crate) digest_only: bool,
    pub(crate) from_text: bool,
    /// The file is held and is not what the proof states (its hash is not known here).
    pub(crate) differs: bool,
    /// The held key line file the session compared (never read here): asked again where another
    /// proof comes in.
    pub(crate) keyline: Option<FileId>,
}

impl FileGiven {
    pub(crate) fn digest(&self, op: faraday_ots::HashOp) -> Option<&[u8]> {
        let name = HashName::of(op);
        self.digests
            .iter()
            .find(|(o, _)| *o == name)
            .map(|(_, d)| d.as_slice())
    }
}

/// How the result stands.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Verdict {
    Committed,
    CommittedDigest,
    NotCommitted,
    FileDiffers,
    NeedsFile,
}

#[derive(Public, Copy, PartialEq, Eq)]
pub struct BlockFacts {
    pub hash: [u8; 32],
    pub height: u32,
    pub time: u32,
}

/// One line about an attestation that is not counted.
#[derive(Public, PartialEq, Eq)]
pub enum Item {
    CountedAlso(u32),
    Mismatch(u32),
    NotCounted {
        height: u32,
        op: HashName,
        reaches: bool,
    },
    Pending(Text),
    Litecoin(u32),
    Ethereum(u32),
    Unknown([u8; 8]),
    More(usize),
    NeedsFile(HashName),
}

#[derive(Public, PartialEq, Eq)]
pub struct ResultShown {
    pub verdict: Verdict,
    pub block: Option<BlockFacts>,
    pub items: Vec<Item>,
}

impl OtsCheck {
    pub(crate) fn new() -> OtsCheck {
        OtsCheck {
            at: Step::Proof,
            proof: None,
            file: None,
            header: None,
            hash_text: TextField::new(Rules::any().capped(FIELD_CHARS)),
            header_text: TextField::new(Rules::any().capped(FIELD_CHARS)),
            typing: None,
            refused: [None, None, None],
            shown: None,
            waiting: Waiting::default(),
            scanning: false,
        }
    }

    /// What is typed in a field.
    pub(crate) fn typed_in(&self, f: Field) -> &str {
        match f {
            Field::Hash => self.hash_text.secret().as_str(),
            Field::Header => self.header_text.secret().as_str(),
        }
    }

    pub(crate) fn field_mut(&mut self, f: Field) -> &mut TextField {
        match f {
            Field::Hash => &mut self.hash_text,
            Field::Header => &mut self.header_text,
        }
    }

    /// Whether the card is filled.
    pub(crate) fn filled(&self, step: Step) -> bool {
        match step {
            Step::Proof => self.proof.is_some(),
            Step::File => self.file.is_some(),
            Step::Header => self.header.is_some(),
            Step::Result => self.shown.is_some(),
        }
    }

    pub fn result(&self) -> Option<&ResultShown> {
        self.shown.as_ref()
    }
}

//! The Krux read: the code's header, the passphrase asked, the forms tried one by one, and what
//! the contents are once opened (`main`'s `seeds/kef.rs`). The open itself is the shared
//! owner's job (rule A35); this state only holds a ticket for it and drops an answer that is
//! not the live one.

use faraday_kernel::session::{KefRefusal, OpenFailure as OpenFailed};
use faraday_kernel::{AtLock, Public, Ticket, Waiting};
use faraday_port::bytes::Bytes;
use faraday_text::secret::SecretText;

use crate::Sealed;
use crate::rules::{Code, DEPTH_MAX, is_note_text, unhex};

/// What the read is doing.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The code is asked for.
    Ask,
    /// A job runs.
    Working,
    /// The forms found are offered.
    Offer,
    /// The read gave a note.
    Note,
    /// The read gave bytes.
    Bytes,
}

/// Why an open gave nothing, as the card says it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum OpenFailure {
    /// Stopped: its answer is never a failure of the passphrase.
    Cancelled,
    /// No form opened it: a wrong passphrase or a damaged code read the same.
    Wrong,
    /// The session refused before any work: a stick in the way.
    Stick,
    /// The session refused before any work for another reason (moving, self-test).
    Held,
}

impl From<OpenFailed> for OpenFailure {
    fn from(f: OpenFailed) -> OpenFailure {
        match f {
            OpenFailed::Failed => OpenFailure::Wrong,
            OpenFailed::Stopped => OpenFailure::Cancelled,
            OpenFailed::Refused(KefRefusal::Stick) => OpenFailure::Stick,
            OpenFailed::Refused(
                KefRefusal::Moving
                | KefRefusal::SelfTest
                | KefRefusal::NoKey
                | KefRefusal::NotOffered,
            ) => OpenFailure::Held,
        }
    }
}

/// What came out of an open, as the road takes it.
#[derive(Public, PartialEq, Eq)]
pub enum Landing {
    /// A seed for the seed sheet, sealed in this form: 16 or 32 bytes that are not text, or
    /// BIP-39 words or a SeedQR's digits as text. Its words wait in the read to be handed on.
    Seed(Sealed),
    /// Another encrypted code inside, offered.
    Deeper,
    /// Text that names nothing, shown as a note.
    Note,
    /// Bytes shown as hex.
    Bytes,
    /// Something the scanner reads (a public code, another secret).
    Scanner,
}

/// One Krux read.
#[derive(AtLock)]
pub struct Read {
    #[lock(public)]
    pub(crate) code: Code,
    #[lock(public)]
    pub(crate) depth: u8,
    #[lock(public)]
    pub(crate) stage: Stage,
    #[lock(public)]
    pub(crate) hex: bool,
    #[lock(typed)]
    pub(crate) shown: Option<SecretText>,
    #[lock(typed)]
    pub(crate) offered: Option<Bytes>,
    /// The words of a seed the open gave, until they are handed to the seed sheet.
    #[lock(typed)]
    pub(crate) seed: Option<SecretText>,
    /// What the open gave that the scanner reads, until it is handed on to where its kind goes.
    #[lock(typed)]
    pub(crate) contents: Option<Bytes>,
    #[lock(public)]
    pub(crate) sure: bool,
    #[lock(public)]
    pub(crate) failed: bool,
    #[lock(public)]
    pub(crate) bad_hex: bool,
    /// The last open was refused for a stick in the way.
    #[lock(public)]
    pub(crate) blocked: bool,
    /// The last open was refused by the session for another reason (moving, self-test).
    #[lock(public)]
    pub(crate) held: bool,
    /// The open passed only after putting NULs back (`docs/KEF.md` §4.2).
    #[lock(public)]
    pub(crate) retried: bool,
}

/// What a press on Open does next.
pub enum Go {
    /// Nothing runs: the count was asked, the hex is bad, or Open stepped into a code inside.
    Nothing,
    /// The forms go to the owner under this ticket, the typed one first.
    Open(Ticket, Vec<Bytes>),
}

impl Read {
    /// A read of this code, at this depth of codes inside codes.
    pub fn new(code: Code, depth: u8) -> Read {
        Read {
            code,
            depth,
            stage: Stage::Ask,
            hex: false,
            shown: None,
            offered: None,
            seed: None,
            contents: None,
            sure: false,
            failed: false,
            bad_hex: false,
            blocked: false,
            held: false,
            retried: false,
        }
    }

    /// What the read is doing.
    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Whether the sheet's open is out.
    pub fn working(&self) -> bool {
        self.stage == Stage::Working
    }

    /// Open (`seeds/kef.rs:401-479`). Nothing runs before it; a count above 550,000 needs a
    /// second press; hex that is not whole bytes is refused; the typed form goes first. All the
    /// forms go to the owner in one change, which tries them in order.
    pub fn open(&mut self, typed: &SecretText, work: &mut Waiting) -> Go {
        if self.stage == Stage::Offer {
            if self.code.high() && !self.sure {
                self.sure = true;
            } else {
                self.stage = Stage::Ask;
                self.offered = None;
            }
            return Go::Nothing;
        }
        if self.stage != Stage::Ask {
            return Go::Nothing;
        }
        if self.code.high() && !self.sure {
            self.sure = true;
            return Go::Nothing;
        }
        let forms = if self.hex {
            match unhex(typed.as_str()) {
                Some(b) => vec![b],
                None => {
                    self.bad_hex = true;
                    return Go::Nothing;
                }
            }
        } else if typed.is_empty() {
            vec![Bytes::new(Vec::new())]
        } else {
            faraday_keys::kef::reading_passphrases(typed.as_str())
                .into_iter()
                .map(|z| Bytes::new(z.to_vec()))
                .collect()
        };
        self.bad_hex = false;
        self.failed = false;
        self.blocked = false;
        self.held = false;
        self.stage = Stage::Working;
        Go::Open(work.begin(), forms)
    }

    /// The owner's answer to an open, with the ticket of the ask that made it. One that is not
    /// the live ticket's (a stopped job's, an older ask's) is dropped and changes nothing.
    /// Returns where the contents landed, or `None` when the read went back to Ask.
    pub fn opened(
        &mut self,
        ticket: Ticket,
        answer: Result<(Bytes, bool), OpenFailure>,
        work: &mut Waiting,
        c: &faraday_crypto::work::Compute,
    ) -> Option<Option<Landing>> {
        if !work.take(ticket) || self.stage != Stage::Working {
            return None;
        }
        match answer {
            Ok((plain, retried)) => {
                self.retried = retried;
                Some(Some(self.road(plain, true, c)))
            }
            Err(why) => {
                self.stage = Stage::Ask;
                match why {
                    OpenFailure::Cancelled => {}
                    OpenFailure::Wrong => self.failed = true,
                    OpenFailure::Stick => self.blocked = true,
                    OpenFailure::Held => self.held = true,
                }
                Some(None)
            }
        }
    }

    /// Cancel while working stops the job (its ticket is forgotten, so its late answer is
    /// dropped) and asks again; elsewhere the caller closes the read.
    pub fn stop(&mut self, work: &mut Waiting) -> bool {
        if self.stage != Stage::Working {
            return false;
        }
        work.forget();
        self.stage = Stage::Ask;
        true
    }

    /// "Not encrypted" on an offered code: its bytes go the road again, past the offer
    /// (`seeds/kef.rs:422-427`).
    pub fn not_encrypted(&mut self, c: &faraday_crypto::work::Compute) -> Option<Landing> {
        if self.stage != Stage::Offer {
            return None;
        }
        let plain = self.offered.take()?;
        self.stage = Stage::Ask;
        Some(self.road(plain, false, c))
    }

    /// The seed's words the road left, taken to be handed on: none stay in the read.
    pub fn take_seed(&mut self) -> Option<SecretText> {
        self.seed.take()
    }

    /// What the open gave that the scanner reads, taken to be handed on: none stays in the read.
    pub fn take_contents(&mut self) -> Option<Bytes> {
        self.contents.take()
    }

    /// Whether the note shown is exactly 16 or 32 bytes: it offers **Read as a seed**
    /// (`docs/KEF.md` §6). A note of another length never does.
    pub fn note_seed_sized(&self) -> bool {
        self.stage == Stage::Note
            && self
                .shown
                .as_ref()
                .is_some_and(|t| matches!(t.as_str().len(), 16 | 32))
    }

    /// **Read as a seed** on a note of 16 or 32 bytes: those same bytes are a seed's entropy, and
    /// the note is no longer held. Elsewhere nothing happens.
    pub fn note_as_seed(&mut self) -> Option<SecretText> {
        if !self.note_seed_sized() {
            return None;
        }
        let words = faraday_intake::seedqr_words(self.shown.as_ref()?.as_str().as_bytes())?;
        self.shown = None;
        Some(SecretText::of(words.as_str()))
    }

    /// **Use as a passphrase** on a note: the note's text, no longer held here.
    pub fn take_note(&mut self) -> Option<SecretText> {
        if self.stage != Stage::Note {
            return None;
        }
        self.shown.take()
    }

    /// The road for what came out (`seeds/kef.rs:529-704`, the part that needs no scanner).
    fn road(&mut self, plain: Bytes, offer: bool, c: &faraday_crypto::work::Compute) -> Landing {
        let bytes = plain.expose().clone();
        if matches!(bytes.len(), 16 | 32)
            && !is_note_text(&bytes)
            && let Some(words) = faraday_intake::seedqr_words(&bytes)
        {
            self.seed = Some(SecretText::of(words.as_str()));
            return Landing::Seed(Sealed::Entropy);
        }
        if offer
            && self.depth + 1 < DEPTH_MAX
            && let Some(inner) = Code::of(&bytes)
        {
            // The code inside is read as a new code one level down (`seeds/kef.rs:624-634`).
            // A fresh read: the outer one's NUL retry and hex form are not the inner code's.
            let mut next = Read::new(inner, self.depth + 1);
            next.offered = Some(plain);
            next.stage = Stage::Offer;
            *self = next;
            return Landing::Deeper;
        }
        let Ok(text) = core::str::from_utf8(&bytes) else {
            self.shown = Some(SecretText::of(&faraday_crypto::hex::encode_secret(&bytes)));
            self.stage = Stage::Bytes;
            return Landing::Bytes;
        };
        let check = faraday_secrets::check(c, text);
        if let Some((words, sealed)) = sealed_seed(&check, text) {
            self.seed = Some(words);
            return Landing::Seed(sealed);
        }
        let is_code = faraday_codec::kef::recognize(&bytes).is_some();
        let secret = is_secret(&check, &bytes);
        if is_code || secret || (!is_code && names_something(c, &bytes)) {
            self.contents = Some(plain);
            return Landing::Scanner;
        }
        self.shown = Some(SecretText::of(text));
        self.stage = Stage::Note;
        Landing::Note
    }
}

/// A seed sealed as text, as the shared text check found it: BIP-39 words, one space between,
/// or a SeedQR's digits read as their words (`docs/KEF.md` §6). Costs a SeedQR's decoding.
fn sealed_seed(check: &faraday_secrets::TextCheck, text: &str) -> Option<(SecretText, Sealed)> {
    use faraday_secrets::{SecretKind, TextCheck};
    match check {
        TextCheck::Secret(SecretKind::SeedWords) => {
            // The words the check judged: the text without the characters that show nothing, read
            // as a word list is (a place number before a word and a comment line are not words).
            let cleaned = faraday_secrets::without_invisible(text);
            let listed = faraday_intake::file_words(cleaned.as_deref().unwrap_or(text));
            let mut words = SecretText::new();
            for (n, word) in listed.as_str().split_whitespace().enumerate() {
                if n > 0 {
                    words.push(' ');
                }
                words.push_str(word);
            }
            Some((words, Sealed::Words))
        }
        TextCheck::Secret(SecretKind::SeedQr) => {
            let words = faraday_intake::seedqr_words(text.trim().as_bytes())?;
            Some((SecretText::of(words.as_str()), Sealed::Digits))
        }
        _ => None,
    }
}

/// Whether text that came out of a code is a secret the scanner takes (`main`'s
/// `scan_read::secret_kind`, `seeds/kef.rs:672-677`), from the shared text check, whose first
/// step is that classifier. 16 or 32 bytes of note text are a note here, though a scanned code of
/// those bytes is a CompactSeedQR. What the check cannot judge (over its text limit, part of a
/// code) goes to the scanner, never shown as a note.
fn is_secret(check: &faraday_secrets::TextCheck, bytes: &[u8]) -> bool {
    use faraday_secrets::{SecretKind, TextCheck};
    match check {
        TextCheck::Fine | TextCheck::SeedHex => false,
        TextCheck::Secret(SecretKind::CompactSeedQr) => !is_note_text(bytes),
        TextCheck::TooLong | TextCheck::Partial | TextCheck::Secret(_) | TextCheck::Inside(_) => {
            true
        }
    }
}

/// Costs what `faraday_secrets::classify` costs. Whether a plain text that is no code names
/// something the scanner reads: a file kind Files files it as, else a payload the codec names
/// (`main`'s `public_kind`, `seeds/kef.rs:678-690`).
fn names_something(c: &faraday_crypto::work::Compute, bytes: &[u8]) -> bool {
    use faraday_kernel::session::FileKind;
    match faraday_secrets::classify(c, "", bytes) {
        // A CompactSeedQR reading of 16 or 32 bytes is a secret kind, which `is_secret` judges
        // (and leaves a note when the bytes are note text): it names nothing public here.
        FileKind::Text | FileKind::KeyLine | FileKind::Other => !matches!(
            faraday_codec::classify::classify(bytes),
            faraday_codec::classify::PayloadKind::Unknown
                | faraday_codec::classify::PayloadKind::CompactSeedQr { .. }
        ),
        _ => true,
    }
}

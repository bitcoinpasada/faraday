//! The Krux read: the code's header, the passphrase asked, the forms tried one by one, and what
//! the contents are once opened (`main`'s `seeds/kef.rs`). The open itself is the shared
//! owner's job (rule A35); this state only holds a ticket for it and drops an answer that is
//! not the live one.

use faraday_kernel::{AtLock, Public, Ticket, Waiting};
use faraday_port::bytes::Bytes;
use faraday_text::secret::SecretText;

use crate::rules::{Code, DEPTH_MAX, is_note_text, unhex};

/// What the read is doing.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Stage {
    Ask,
    Working,
    Offer,
    Note,
    Bytes,
}

/// Why an open gave nothing.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum OpenFailure {
    /// Stopped: its answer is never a failure of the passphrase.
    Cancelled,
    /// Wrong passphrase or damaged code.
    Wrong,
}

/// What came out of an open, as the road takes it.
#[derive(Public, PartialEq, Eq)]
pub enum Landing {
    /// 16 or 32 bytes that are not text: a seed's entropy for the seed sheet, and the code's id.
    Seed,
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
    pub(crate) typed: SecretText,
    /// The passphrase forms still to try, the typed one first (popped from the back).
    #[lock(typed)]
    pub(crate) forms: Vec<Bytes>,
    #[lock(typed)]
    pub(crate) shown: Option<SecretText>,
    #[lock(typed)]
    pub(crate) offered: Option<Bytes>,
    #[lock(public)]
    pub(crate) sure: bool,
    #[lock(public)]
    pub(crate) failed: bool,
    #[lock(public)]
    pub(crate) bad_hex: bool,
    #[lock(session)]
    pub(crate) work: Waiting,
}

/// What a press on Open does next.
#[derive(Public, PartialEq, Eq)]
pub enum Go {
    /// Nothing runs: the count was asked, the hex is bad, or no form is left.
    Nothing,
    /// The next form goes to the owner under this ticket.
    Open(Ticket),
}

impl Read {
    pub fn new(code: Code, depth: u8) -> Read {
        Read {
            code,
            depth,
            stage: Stage::Ask,
            hex: false,
            typed: SecretText::new(),
            forms: Vec::new(),
            shown: None,
            offered: None,
            sure: false,
            failed: false,
            bad_hex: false,
            work: Waiting::default(),
        }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Whether the sheet's open is out.
    pub fn working(&self) -> bool {
        self.stage == Stage::Working
    }

    /// Open (`seeds/kef.rs:401-479`). Nothing runs before it; a count above 550,000 needs a
    /// second press; hex that is not whole bytes is refused; the typed form goes first.
    pub fn open(&mut self) -> Go {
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
        let mut forms = if self.hex {
            match unhex(self.typed.as_str()) {
                Some(b) => vec![b],
                None => {
                    self.bad_hex = true;
                    return Go::Nothing;
                }
            }
        } else if self.typed.is_empty() {
            vec![Bytes::new(Vec::new())]
        } else {
            faraday_keys::kef::reading_passphrases(self.typed.as_str())
                .into_iter()
                .map(|z| Bytes::new(z.to_vec()))
                .collect()
        };
        forms.reverse();
        self.forms = forms;
        self.bad_hex = false;
        self.failed = false;
        self.try_next()
    }

    /// The next form is asked, or none is left and the read fails back to Ask.
    fn try_next(&mut self) -> Go {
        if self.forms.pop().is_none() {
            self.stage = Stage::Ask;
            self.failed = true;
            return Go::Nothing;
        }
        self.stage = Stage::Working;
        Go::Open(self.work.begin())
    }

    /// The owner's answer to an open. One that is not the live ticket's (a stopped job's, an
    /// older ask's) is dropped and changes nothing. A wrong form tries the next.
    pub fn opened(
        &mut self,
        ticket: Ticket,
        answer: Result<Bytes, OpenFailure>,
        c: &faraday_crypto::work::Compute,
    ) -> Option<(Go, Option<Landing>)> {
        if !self.work.take(ticket) || self.stage != Stage::Working {
            return None;
        }
        match answer {
            Ok(plain) => {
                self.forms.clear();
                Some((Go::Nothing, Some(self.road(plain, true, c))))
            }
            Err(OpenFailure::Cancelled) => {
                self.stage = Stage::Ask;
                self.forms.clear();
                Some((Go::Nothing, None))
            }
            Err(OpenFailure::Wrong) => Some((self.try_next(), None)),
        }
    }

    /// Cancel while working stops the job (its ticket is forgotten, so its late answer is
    /// dropped) and asks again; elsewhere the caller closes the read.
    pub fn stop(&mut self) -> bool {
        if self.stage != Stage::Working {
            return false;
        }
        self.work.forget();
        self.stage = Stage::Ask;
        self.forms.clear();
        true
    }

    /// The road for what came out (`seeds/kef.rs:529-704`, the part that needs no scanner).
    fn road(&mut self, plain: Bytes, offer: bool, c: &faraday_crypto::work::Compute) -> Landing {
        let bytes = plain.expose().clone();
        if matches!(bytes.len(), 16 | 32)
            && !is_note_text(&bytes)
            && faraday_intake::seedqr_words(&bytes).is_some()
        {
            return Landing::Seed;
        }
        if offer && self.depth + 1 < DEPTH_MAX && faraday_codec::kef::recognize(&bytes).is_some() {
            self.offered = Some(plain);
            self.stage = Stage::Offer;
            return Landing::Deeper;
        }
        let Ok(text) = core::str::from_utf8(&bytes) else {
            self.shown = Some(SecretText::of(&faraday_crypto::hex::encode_secret(&bytes)));
            self.stage = Stage::Bytes;
            return Landing::Bytes;
        };
        let is_code = faraday_codec::kef::recognize(&bytes).is_some();
        let secret = faraday_intake::secret_text(c, text.trim()).is_some()
            || faraday_intake::seed_in_code(c, &bytes).is_some();
        let public = !is_code
            && faraday_codec::classify::classify(&bytes)
                != faraday_codec::classify::PayloadKind::Unknown;
        if (is_code && !secret) || secret || public {
            return Landing::Scanner;
        }
        self.shown = Some(SecretText::of(text));
        self.stage = Stage::Note;
        Landing::Note
    }
}

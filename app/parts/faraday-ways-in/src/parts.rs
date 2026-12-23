//! The parts of a key collected one at a time: SLIP-39 shares, codex32 strings and Seed XOR parts
//! (`main`'s `forms::Parts` and the `add_*` of its state). Each is typed, collected and put
//! together by `faraday-bip` or `faraday-entropy`, the crates that read them. A SLIP-39 or codex32
//! key is a master seed and has no words; a Seed XOR key is BIP-39 words again.
//!
//! Every element wipes itself on drop; no part has `Clone` or `Debug`.

use faraday_bip::bip39::{self, Language};
use faraday_bip::codex32::{self, Codex32};
use faraday_bip::slip39;
use faraday_entropy::SeedXor;
use faraday_forms::Form;
use faraday_kernel::session::Mark;
use faraday_kernel::{AtLock, Ctx, Holds, Wiped};

/// Room for every codex32 string a set can have, made at the start: one per character of the
/// bech32 alphabet. A list that grows moves its strings to a larger buffer and frees the old one as
/// it is, which would leave a copy of each behind.
const PART_ROOM: usize = 32;

/// Room for every SLIP-39 share a set can have, made at the start for the same reason: 16 groups
/// of 16 members, SLIP-39's most. A share past it is refused rather than moving the others.
const SLIP39_ROOM: usize = 16 * 16;

/// The parts collected so far.
pub struct Parts {
    /// SLIP-39 shares.
    slip39: Vec<slip39::Share>,
    /// codex32 strings.
    codex32: Vec<Codex32>,
    /// Seed XOR parts.
    xor: SeedXor,
    /// How many strings of the codex32 strings' set the open vaults keep at other indices
    /// (`docs/CODEX32.md` §9.5): they count towards `k`. A count, kept in step at every string
    /// taken.
    codex32_vaults: usize,
}

impl Default for Parts {
    fn default() -> Self {
        Parts {
            slip39: Vec::with_capacity(SLIP39_ROOM),
            codex32: Vec::with_capacity(PART_ROOM),
            xor: SeedXor::default(),
            codex32_vaults: 0,
        }
    }
}

/// Why a line typed is no part of the key being put together; `present` words it (A30).
pub enum PartProblem {
    /// A share that is not one.
    NotSlip39(slip39::Error),
    /// A share that is in already.
    ShareDuplicate,
    /// No room for another share.
    SharesFull,
    /// A string that is not a codex32 string; `index` is its share index character, lower case.
    NotCodex32 {
        /// What the string fails.
        error: codex32::Error,
        /// Its share index.
        index: Option<u8>,
    },
    /// A string of another seed.
    OtherSeedString,
    /// A Seed XOR part whose words are not BIP-39 words.
    NotWords(bip39::Error),
    /// A Seed XOR part past the parts' room, or of another size.
    EveryPartHas,
    /// Seed XOR needs more parts.
    XorNeeds,
}

/// A codex32 string at an index already in, which differs from the one held
/// (`docs/CODEX32.md` §8.5): held for the answer, and wiped as it is dropped.
#[derive(AtLock)]
pub struct Clash {
    #[lock(typed)]
    string: Wiped<Codex32>,
    /// What it carries where it went in by a correction (`docs/CODEX32.md` §8.4).
    #[lock(public)]
    mark: Option<Mark>,
}

impl Clash {
    /// The string that came second, held for the answer.
    #[must_use]
    pub fn new(string: Codex32) -> Clash {
        Clash {
            string: Wiped::dropped(string),
            mark: None,
        }
    }

    /// The string came by a correction: it carries `mark` where it takes the other's place.
    #[must_use]
    pub fn marked(self, mark: Option<Mark>) -> Clash {
        Clash { mark, ..self }
    }

    /// What the string carries where it came by a correction.
    #[must_use]
    pub fn mark(&self) -> Option<Mark> {
        self.mark
    }

    /// The string that came second.
    #[must_use]
    pub fn string(&self) -> &Codex32 {
        &self.string
    }

    /// The share index both strings are at.
    #[must_use]
    pub fn index(&self) -> u8 {
        self.string.share_index()
    }

    /// The index both strings are at, upper case.
    #[must_use]
    pub fn letter(&self) -> char {
        share_letter(self.string.share_index())
    }

    fn into_string(self) -> Codex32 {
        self.string.into_inner()
    }
}

/// What one more part did to the parts in.
pub enum Took {
    /// It went in.
    In,
    /// It went in, and the codex32 strings in are the key already.
    Whole,
    /// The same string is in already.
    Already,
    /// Another string is in at its index: the person keeps one of them.
    Clash(Clash),
}

/// What one codex32 string more did to the strings in.
enum Added {
    /// It went in.
    New,
    /// The same string is in already.
    Already,
    /// Another string is in at its index.
    Clash(Codex32),
}

impl Parts {
    /// Whether `form` is put together from parts, typed or read one at a time.
    #[must_use]
    pub fn takes(form: Form) -> bool {
        match form {
            Form::Slip39 | Form::Codex32 | Form::Xor => true,
            Form::Words | Form::Krux | Form::Xprv | Form::HexSeed | Form::Electrum => false,
        }
    }

    /// No part in, with the lock rule beside it: any part in is a secret on its way, and a lock
    /// forgets every part.
    pub fn held() -> Wiped<Parts> {
        Wiped::new(
            Parts::default(),
            |p| Holds::secret(p.holds_any()),
            Parts::clear,
        )
    }

    /// Whether any share, string or part is in: each is a secret held.
    #[must_use]
    pub fn holds_any(&self) -> bool {
        !self.slip39.is_empty() || !self.codex32.is_empty() || self.xor.parts() > 0
    }

    /// How many parts of the form are in.
    #[must_use]
    pub fn count(&self, form: Form) -> usize {
        match form {
            Form::Slip39 => self.slip39.len(),
            Form::Codex32 => self.codex32.len(),
            Form::Xor => self.xor.parts(),
            Form::Words | Form::Krux | Form::Xprv | Form::HexSeed | Form::Electrum => 0,
        }
    }

    /// Whether enough is in to put the key together.
    #[must_use]
    pub fn ready(&self, form: Form) -> bool {
        match form {
            // Enough members of the first share's group; a backup of several groups is checked
            // whole when the key is made.
            Form::Slip39 => self
                .slip39
                .first()
                .is_some_and(|s| self.slip39.len() >= usize::from(s.member_threshold())),
            Form::Codex32 => self.codex32.first().is_some_and(|c| {
                c.is_secret()
                    || self.codex32.len() + self.codex32_vaults >= usize::from(c.threshold())
            }),
            Form::Xor => self.xor.parts() >= faraday_entropy::MIN_XOR_PARTS,
            Form::Words | Form::Krux | Form::Xprv | Form::HexSeed | Form::Electrum => false,
        }
    }

    /// Whether the codex32 strings in are of a split set, which **Make the rest** and **Add a
    /// share** make more strings of (`docs/CODEX32.md` §8.1, §8.2).
    #[must_use]
    pub fn offers_more(&self) -> bool {
        self.codex32.first().is_some_and(|c| c.threshold() >= 2)
    }

    /// Whether enough of a split set is typed to make more of it: `k` strings, the secret counting
    /// as one and those the open vaults keep not at all.
    #[must_use]
    pub fn makes_more(&self) -> bool {
        self.offers_more()
            && self
                .codex32
                .first()
                .is_some_and(|c| self.codex32.len() >= usize::from(c.threshold()))
    }

    /// The threshold the strings in call for: the first string's `k`.
    #[must_use]
    pub fn threshold(&self, form: Form) -> Option<u8> {
        match form {
            Form::Slip39 => self.slip39.first().map(slip39::Share::member_threshold),
            Form::Codex32 => self.codex32.first().map(Codex32::threshold),
            Form::Xor => Some(faraday_entropy::MIN_XOR_PARTS as u8),
            Form::Words | Form::Krux | Form::Xprv | Form::HexSeed | Form::Electrum => None,
        }
    }

    /// The codex32 string at share index `index` is forgotten.
    pub fn forget_codex32(&mut self, index: u8) {
        self.codex32.retain(|s| s.share_index() != index);
    }

    /// The identifier of the set the codex32 strings in are of (all of one set), lower case: a
    /// set made on this device takes another (`docs/CODEX32.md` §6.4.5). A public fact of the
    /// strings' header.
    #[must_use]
    pub fn codex32_identifier(&self) -> Option<[u8; 4]> {
        self.codex32
            .first()
            .map(|c| c.identifier().map(|b| b.to_ascii_lowercase()))
    }

    /// Costs at most a checksum and a hash. The line typed as one more part of `form`: a share, a
    /// string or a Seed XOR part.
    pub fn take(&mut self, form: Form, line: &str, cx: &Ctx<'_>) -> Result<Took, PartProblem> {
        match form {
            Form::Slip39 => self.add_slip39(line).map(|()| Took::In),
            Form::Xor => {
                let text = faraday_text::Text::lowercase(line.trim());
                self.add_xor(cx, &text).map(|()| Took::In)
            }
            // Read as typed: BIP 93 refuses mixed case.
            Form::Codex32 => self.add_codex32(line.trim()).map(|added| match added {
                Added::New if self.whole(cx) => Took::Whole,
                Added::New => Took::In,
                Added::Already => Took::Already,
                Added::Clash(string) => Took::Clash(Clash::new(string)),
            }),
            Form::Words | Form::Krux | Form::Xprv | Form::HexSeed | Form::Electrum => Ok(Took::In),
        }
    }

    /// One SLIP-39 share more, refused when it is not one or is a repeat.
    fn add_slip39(&mut self, text: &str) -> Result<(), PartProblem> {
        let share = faraday_intake::slip39_share(text).map_err(PartProblem::NotSlip39)?;
        if let Some(first) = self.slip39.first()
            && first.identifier() != share.identifier()
        {
            return Err(PartProblem::OtherSeedString);
        }
        if self.slip39.iter().any(|t| t.indices() == share.indices()) {
            return Err(PartProblem::ShareDuplicate);
        }
        // Never past the room made at the start: a list that grows leaves a copy of every share
        // behind.
        if self.slip39.len() >= self.slip39.capacity().min(SLIP39_ROOM) {
            return Err(PartProblem::SharesFull);
        }
        self.slip39.push(share);
        Ok(())
    }

    /// One codex32 string more, refused when it is not one or is of another seed. The same string
    /// again changes nothing; another at an index already in is handed back to ask about
    /// (`docs/CODEX32.md` §8.5).
    fn add_codex32(&mut self, given: &str) -> Result<Added, PartProblem> {
        let c = faraday_intake::codex32::share(given).map_err(|error| PartProblem::NotCodex32 {
            error,
            index: given.as_bytes().get(8).map(u8::to_ascii_lowercase),
        })?;
        if let Some(first) = self.codex32.first()
            && first.identifier() != c.identifier()
        {
            return Err(PartProblem::OtherSeedString);
        }
        if let Some(at) = self
            .codex32
            .iter()
            .position(|d| d.share_index() == c.share_index())
        {
            let same = self.codex32[at].encode().as_str() == c.encode().as_str();
            return Ok(if same {
                Added::Already
            } else {
                Added::Clash(c)
            });
        }
        self.codex32.push(c);
        Ok(Added::New)
    }

    /// Costs what reading the words costs, a checksum and a hash. One Seed XOR part more, its
    /// words checked.
    fn add_xor(&mut self, cx: &Ctx<'_>, text: &str) -> Result<(), PartProblem> {
        let m = faraday_keys::words::parse(cx.compute, Language::English, text)
            .map_err(PartProblem::NotWords)?;
        let ent = m.entropy();
        self.xor
            .push(ent.expose().as_bytes())
            .map_err(|_| PartProblem::EveryPartHas)
    }

    /// Takes the clash's string in place of the one held at its index; whether the strings in
    /// now make the key.
    pub fn put_in_place(&mut self, clash: Clash, cx: &Ctx<'_>) -> bool {
        let string = clash.into_string();
        if let Some(at) = self
            .codex32
            .iter()
            .position(|d| d.share_index() == string.share_index())
        {
            self.codex32[at] = string;
        }
        self.whole(cx)
    }

    /// The strings the open vaults keep of the set are counted again; whether they and those in
    /// make the key.
    fn whole(&mut self, cx: &Ctx<'_>) -> bool {
        self.codex32_vaults = cx.view.vaults.open().codex32_count(&self.codex32);
        self.ready(Form::Codex32)
    }

    /// The SLIP-39 shares in.
    #[must_use]
    pub fn slip39(&self) -> &[slip39::Share] {
        &self.slip39
    }

    /// The codex32 strings in.
    #[must_use]
    pub fn codex32(&self) -> &[Codex32] {
        &self.codex32
    }

    /// How many more strings of the codex32 strings' set the open vaults keep.
    #[must_use]
    pub fn codex32_in_vaults(&self) -> usize {
        self.codex32_vaults
    }

    /// How many words each Seed XOR part in has; none in, none.
    #[must_use]
    pub fn xor_part_words(&self) -> usize {
        self.xor.strength().map_or(0, |s| s.words())
    }

    /// The words the Seed XOR parts in make.
    pub fn xor_words(&self) -> Result<bip39::Mnemonic, PartProblem> {
        let entropy = self.xor.entropy().map_err(|_| PartProblem::XorNeeds)?;
        faraday_keys::words::from_entropy(Language::English, entropy.as_bytes())
            .map_err(PartProblem::NotWords)
    }

    /// Forgets every part.
    pub fn clear(&mut self) {
        *self = Parts::default();
    }
}

/// The index a refusal names: the bad string's share index, upper case.
pub fn share_letter(index: u8) -> char {
    char::from(index.to_ascii_uppercase())
}

/// Whether the error is a checksum that fails.
pub fn bad_checksum(e: &codex32::Error) -> bool {
    *e == codex32::Error::BadChecksum
}

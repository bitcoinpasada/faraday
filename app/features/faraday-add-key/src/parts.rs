//! The parts of a key collected one at a time: SLIP-39 shares, codex32 strings and Seed XOR parts
//! (`main`'s `forms::Parts` and the `add_*` of its state). Each is typed, collected and put
//! together by `faraday-bip` or `faraday-entropy`, the crates that read them. A SLIP-39 or codex32
//! key is a master seed and has no words; a Seed XOR key is BIP-39 words again.
//!
//! Every element wipes itself on drop; no part has `Clone` or `Debug`.

use faraday_bip::bip39::Language;
use faraday_bip::codex32::{self, Codex32};
use faraday_bip::slip39;
use faraday_entropy::SeedXor;
use faraday_forms::Form;
use faraday_kernel::{Ctx, Holds, Wiped};

use crate::state::Problem;

/// Room for every codex32 string a set can have, made at the start: one per character of the
/// bech32 alphabet. A list that grows moves its strings to a larger buffer and frees the old one as
/// it is, which would leave a copy of each behind.
const PART_ROOM: usize = 32;

/// Room for every SLIP-39 share a set can have, made at the start for the same reason: 16 groups
/// of 16 members, SLIP-39's most. A share past it is refused rather than moving the others.
pub(crate) const SLIP39_ROOM: usize = 16 * 16;

/// The parts collected so far.
pub struct Parts {
    /// SLIP-39 shares.
    pub(crate) slip39: Vec<slip39::Share>,
    /// codex32 strings.
    pub(crate) codex32: Vec<Codex32>,
    /// Seed XOR parts.
    pub(crate) xor: SeedXor,
    /// How many strings of the codex32 strings' set the open vaults keep at other indices
    /// (`docs/CODEX32.md` §9.5): they count towards `k`. A count, kept in step at every string
    /// taken.
    pub(crate) codex32_vaults: usize,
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

/// What one codex32 string more did to the strings in.
pub(crate) enum Added {
    /// It went in.
    New,
    /// The same string is in already.
    Already,
    /// Another string is in at its index.
    Clash(Codex32),
}

impl Parts {
    /// No part in, with the lock rule beside it: any part in is a secret on its way, and a lock
    /// forgets every part.
    pub(crate) fn held() -> Wiped<Parts> {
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

    /// The identifier of the set the codex32 strings in are of (all of one set), lower case: a
    /// set made on this device takes another (`docs/CODEX32.md` §6.4.5). A public fact of the
    /// strings' header.
    #[must_use]
    pub fn codex32_identifier(&self) -> Option<[u8; 4]> {
        self.codex32
            .first()
            .map(|c| c.identifier().map(|b| b.to_ascii_lowercase()))
    }

    /// One SLIP-39 share more, refused when it is not one or is a repeat.
    pub(crate) fn add_slip39(&mut self, text: &str) -> Result<(), Problem> {
        let share = slip39::Share::parse(text).map_err(Problem::NotSlip39)?;
        if let Some(first) = self.slip39.first()
            && first.identifier() != share.identifier()
        {
            return Err(Problem::OtherSeedString);
        }
        if self.slip39.iter().any(|t| t.indices() == share.indices()) {
            return Err(Problem::ShareDuplicate);
        }
        // Never past the room made at the start: a list that grows leaves a copy of every share
        // behind.
        if self.slip39.len() >= self.slip39.capacity().min(SLIP39_ROOM) {
            return Err(Problem::SharesFull);
        }
        self.slip39.push(share);
        Ok(())
    }

    /// One codex32 string more, refused when it is not one or is of another seed. The same string
    /// again changes nothing; another at an index already in is handed back to ask about
    /// (`docs/CODEX32.md` §8.5).
    pub(crate) fn add_codex32(&mut self, given: &str) -> Result<Added, Problem> {
        let c = Codex32::parse(given).map_err(|error| Problem::NotCodex32 {
            error,
            index: given.as_bytes().get(8).map(u8::to_ascii_lowercase),
        })?;
        if let Some(first) = self.codex32.first()
            && first.identifier() != c.identifier()
        {
            return Err(Problem::OtherSeedString);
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
    pub(crate) fn add_xor(&mut self, cx: &Ctx<'_>, text: &str) -> Result<(), Problem> {
        let m = faraday_keys::words::parse(cx.compute, Language::English, text)
            .map_err(Problem::NotWords)?;
        let ent = m.entropy();
        self.xor
            .push(ent.expose().as_bytes())
            .map_err(|_| Problem::EveryPartHas)
    }

    /// Takes the clash's string in place of the one held at its index; whether the strings in
    /// now make the key.
    pub(crate) fn replace(&mut self, string: Codex32) -> bool {
        if let Some(at) = self
            .codex32
            .iter()
            .position(|d| d.share_index() == string.share_index())
        {
            self.codex32[at] = string;
        }
        self.ready(Form::Codex32)
    }

    /// Whether `k` strings of a split set are in, the secret counting as one: Make the rest and
    /// Add a share are offered.
    #[must_use]
    pub fn offers_more(&self) -> bool {
        self.codex32.first().is_some_and(|c| c.threshold() >= 2)
    }

    /// Forgets every part.
    pub(crate) fn clear(&mut self) {
        *self = Parts::default();
    }
}

/// The index a refusal names: the bad string's share index, upper case.
pub(crate) fn share_letter(index: u8) -> char {
    char::from(index.to_ascii_uppercase())
}

/// Whether the error is a checksum that fails.
pub(crate) fn bad_checksum(e: &codex32::Error) -> bool {
    *e == codex32::Error::BadChecksum
}

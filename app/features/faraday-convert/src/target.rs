//! What a row under To writes, which keys it is offered for, and the settings' bounds (`main`'s
//! `convert/mod.rs` `Target`, `ROWS`, `slip_after`). Which targets a key is offered follows from
//! what its form makes, read from the key-form registry (`docs/KEY-FORMS.md` §3.4).

use faraday_bip::bip39::Language;
use faraday_forms::Form;
use faraday_kernel::Public;
use faraday_kernel::session::ANSWER_POOL;
use faraday_keys::{KeyInfo, Makes};

/// The most SLIP-39 groups, and shares in a group: SLIP-39's own limit.
pub(crate) const MAX_SLIP: usize = faraday_bip::slip39::MAX_COUNT;

/// The most bytes one draw gives (the session's own limit).
pub(crate) const TAKE_MAX: usize = ANSWER_POOL * 32;

/// What a row that is offered writes.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Target {
    /// The seed as hexadecimal.
    SeedHex,
    /// The extended private key.
    Xprv,
    /// The seed's words.
    Words,
    /// A SeedQR, the digits that encode a seed's words, is written.
    SeedQr,
    /// A CompactSeedQR, the binary form of a SeedQR, is written.
    CompactSeedQr,
    /// The entropy as hexadecimal.
    HexEntropy,
    /// The words as their numbers.
    WordNumbers,
    /// The first letters of each word.
    Starts,
    /// A set of seed XOR parts.
    SeedXor,
    /// One SLIP-39 share.
    SlipOne,
    /// A set of SLIP-39 shares.
    SlipSet,
    /// A codex32 string.
    Codex32,
}

/// A row that is a line saying why a form is not offered.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum NotOffered {
    /// SLIP-39 is not offered for a seed of 64 bytes.
    Slip39Of64,
    /// The key has no words.
    NoWords,
    /// The key has no shares.
    NoShares,
    /// There is no list to read from.
    NoList,
    /// SLIP-39 is not offered for a set of Shamir shares.
    NoShamir39,
}

/// What a row under To is.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum What {
    /// A form that is offered.
    Target(Target),
    /// A line saying why a form is not offered.
    Not(NotOffered),
}

/// What a loaded key holds, as the registry names it (`Form::makes`): its words, else its master
/// seed, else only its master key (an xprv). A key read from SLIP-39 shares or codex32 holds the
/// master seed they carry.
pub fn makes(key: &KeyInfo) -> Makes {
    if key.has_words() {
        Makes::Words
    } else if key.seed_len.is_some() {
        Makes::MasterSeed
    } else {
        Makes::MasterKey
    }
}

/// Whether what a source holds (`source`) can be written as a form that holds `wanted`: words give
/// every form; a master seed, or the shares that carry one, every form but the words; a master
/// key only a master key.
fn gives(source: Makes, wanted: Makes) -> bool {
    match source {
        Makes::Words => true,
        Makes::MasterSeed | Makes::Slip39Shares => wanted != Makes::Words,
        Makes::MasterKey => wanted == Makes::MasterKey,
    }
}

/// The targets offered for a source that holds `source`, in To's order (`docs/KEY-FORMS.md`
/// §3.4): a target that is a form is offered where the source gives what that form holds; a
/// writing of the words that is no form, only for words.
pub fn offered(source: Makes) -> impl Iterator<Item = Target> {
    Target::in_order().filter(move |t| t.offered_for(source))
}

/// The rows under To for `key`, in `main`'s order: each target offered for it, each line saying
/// why a form is not, after the target it is drawn under.
pub fn rows(key: &KeyInfo) -> impl Iterator<Item = What> + '_ {
    Target::in_order().flat_map(move |t| {
        let shown = t.applies(key).then_some(What::Target(t));
        let lines = NotOffered::ALL
            .into_iter()
            .filter(move |n| n.after() == t && n.shown(key))
            .map(What::Not);
        shown.into_iter().chain(lines)
    })
}

fn english_words(key: &KeyInfo) -> bool {
    key.has_words() && key.language == Language::English
}

/// English words, 12 or 24 of them: what SeedQR is defined on.
fn seedqr_words(key: &KeyInfo) -> bool {
    english_words(key) && matches!(key.word_count, Some(12 | 24))
}

impl NotOffered {
    /// Every line, in the order drawn under one target.
    const ALL: [NotOffered; 5] = [
        NotOffered::Slip39Of64,
        NotOffered::NoWords,
        NotOffered::NoShares,
        NotOffered::NoList,
        NotOffered::NoShamir39,
    ];

    /// The target the line is drawn under.
    fn after(self) -> Target {
        match self {
            NotOffered::Slip39Of64 => Target::Codex32,
            NotOffered::NoWords
            | NotOffered::NoShares
            | NotOffered::NoList
            | NotOffered::NoShamir39 => Target::Xprv,
        }
    }

    /// Whether the line is drawn for `key`.
    fn shown(self, key: &KeyInfo) -> bool {
        match self {
            NotOffered::Slip39Of64 => key.seed_len == Some(64),
            NotOffered::NoWords => !key.has_words(),
            NotOffered::NoShares | NotOffered::NoList => key.has_words(),
            NotOffered::NoShamir39 => true,
        }
    }
}

impl Target {
    /// The target at `place` in To's order (`main`'s), the place a press carries.
    pub fn at(place: u8) -> Option<Target> {
        Some(match place {
            0 => Target::Words,
            1 => Target::SeedQr,
            2 => Target::CompactSeedQr,
            3 => Target::HexEntropy,
            4 => Target::WordNumbers,
            5 => Target::Starts,
            6 => Target::SeedXor,
            7 => Target::SlipOne,
            8 => Target::SlipSet,
            9 => Target::Codex32,
            10 => Target::SeedHex,
            11 => Target::Xprv,
            _ => return None,
        })
    }

    /// Its place in To's order, the place a press carries.
    pub fn place(self) -> u8 {
        (0..=u8::MAX)
            .find(|&p| Target::at(p) == Some(self))
            .unwrap_or(u8::MAX)
    }

    /// Every target, in To's order.
    pub fn in_order() -> impl Iterator<Item = Target> {
        (0..=u8::MAX).map_while(Target::at)
    }

    /// The form of the registry it writes, where it is one, so its result is read back by that
    /// form's reader; `None` for a writing of the words that is no form.
    pub fn form(self) -> Option<Form> {
        match self {
            Target::Words => Some(Form::Words),
            Target::SeedXor => Some(Form::Xor),
            Target::SlipOne | Target::SlipSet => Some(Form::Slip39),
            Target::Codex32 => Some(Form::Codex32),
            Target::SeedHex => Some(Form::HexSeed),
            Target::Xprv => Some(Form::Xprv),
            Target::SeedQr
            | Target::CompactSeedQr
            | Target::HexEntropy
            | Target::WordNumbers
            | Target::Starts => None,
        }
    }

    /// Whether it is offered for a source that holds `source` ([`offered`]).
    fn offered_for(self, source: Makes) -> bool {
        match self.form() {
            Some(f) => gives(source, f.makes()),
            None => source == Makes::Words,
        }
    }

    /// Whether it is offered for `key`: what the key holds allows it, and the key is one its
    /// standard is defined on (SeedQR's English 12 or 24 words, the English list a Seed XOR
    /// part and the first letters are read with, SLIP-39's 16 or 32 bytes, a seed kept beside
    /// the key for codex32 and SLIP-39, and no Electrum key for codex32).
    pub fn applies(self, key: &KeyInfo) -> bool {
        self.offered_for(makes(key))
            && match self {
                Target::SeedQr | Target::CompactSeedQr => seedqr_words(key),
                Target::Starts | Target::SeedXor => english_words(key),
                Target::SlipOne | Target::SlipSet => matches!(key.seed_len, Some(16 | 32)),
                // An Electrum key is offered its master seed hex and xprv alone, though its seed
                // is kept beside it (`docs/SEED-CONVERSION.md` §4.5).
                Target::Codex32 => key.seed_len.is_some() && key.electrum.is_none(),
                Target::Words
                | Target::HexEntropy
                | Target::WordNumbers
                | Target::SeedHex
                | Target::Xprv => true,
            }
    }

    pub(crate) fn has_settings(self) -> bool {
        matches!(self, Target::SeedXor | Target::Codex32 | Target::SlipSet)
    }

    /// Seed XOR's random parts and a SLIP-39 set's identifier and shares.
    pub(crate) fn draws_randomness(self) -> bool {
        matches!(self, Target::SeedXor | Target::SlipSet)
    }

    /// Whether the value carries no list: numbers and entropy are the words' own, so another
    /// list's must be named.
    pub(crate) fn lacks_list(self) -> bool {
        matches!(self, Target::HexEntropy | Target::WordNumbers)
    }

    pub(crate) fn is_code(self) -> bool {
        matches!(self, Target::SeedQr | Target::CompactSeedQr)
    }

    /// Whether the value leaves the key's passphrase out.
    pub fn keeps_passphrase_apart(self) -> bool {
        !matches!(self, Target::SeedHex | Target::Xprv)
    }

    /// Whether Check my copy is offered for a key on `lang`.
    pub(crate) fn checks(self, lang: Language) -> bool {
        !matches!(self, Target::Words | Target::SeedXor) || lang == Language::English
    }
}

/// The SLIP-39 shape after a change, kept to what the split takes: groups 1 to 16, a group
/// added 2 of 3; groups needed 1 for one group, else 2 to the count; shares needed 1 for one
/// share, else 2 to the count; shares made 1 to 16.
pub(crate) fn slip_fit(t: u8, slip: &[(u8, u8)]) -> (u8, Vec<(u8, u8)>) {
    let fit = |t: u8, of: u8| if of <= 1 { 1 } else { t.clamp(2, of) };
    let mut slip = slip.to_vec();
    let t = fit(t, slip.len() as u8);
    for g in &mut slip {
        g.0 = fit(g.0, g.1);
    }
    (t, slip)
}

/// A change to the SLIP-39 shape.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Slip {
    /// Change the number of groups.
    Groups(i8),
    /// Change the number of groups needed.
    GroupK(i8),
    /// Change the shares needed in a group.
    K(u8, i8),
    /// Change the shares made in a group.
    N(u8, i8),
}

pub(crate) fn slip_after(t: u8, slip: &[(u8, u8)], by: Slip) -> (u8, Vec<(u8, u8)>) {
    let (mut t, mut slip) = (t, slip.to_vec());
    match by {
        Slip::Groups(by) => {
            let n = slip.len().saturating_add_signed(isize::from(by));
            slip.resize(n.clamp(1, MAX_SLIP), (2, 3));
        }
        Slip::GroupK(by) => t = t.saturating_add_signed(by),
        Slip::K(g, by) => {
            if let Some(group) = slip.get_mut(usize::from(g)) {
                group.0 = group.0.saturating_add_signed(by);
            }
        }
        Slip::N(g, by) => {
            if let Some(group) = slip.get_mut(usize::from(g)) {
                group.1 = group.1.saturating_add_signed(by).clamp(1, MAX_SLIP as u8);
            }
        }
    }
    slip_fit(t, &slip)
}

/// The fresh bytes a SLIP-39 set of this shape takes for a key of `len` seed bytes.
pub(crate) fn slip_need(len: usize, t: u8, slip: &[(u8, u8)]) -> usize {
    faraday_keys::slip39_random_len(len, t, &groups(slip))
}

pub(crate) fn groups(slip: &[(u8, u8)]) -> Vec<faraday_bip::slip39::GroupSpec> {
    slip.iter()
        .map(|&(threshold, count)| faraday_bip::slip39::GroupSpec { threshold, count })
        .collect()
}

/// Whether `by` leaves a shape the randomness can pay for.
pub(crate) fn slip_fits(len: usize, t: u8, slip: &[(u8, u8)], by: Slip) -> bool {
    let (t, slip) = slip_after(t, slip, by);
    slip_need(len, t, &slip) <= TAKE_MAX
}

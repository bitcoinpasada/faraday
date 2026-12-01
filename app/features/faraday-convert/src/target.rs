//! What a row under To writes, which keys it applies to, and the settings' bounds (`main`'s
//! `convert/mod.rs` `Target`, `ROWS`, `slip_after`).

use faraday_bip::bip39::Language;
use faraday_kernel::Public;
use faraday_kernel::session::ANSWER_POOL;
use faraday_keys::KeyInfo;

/// The most SLIP-39 groups, and shares in a group: SLIP-39's own limit.
pub(crate) const MAX_SLIP: usize = faraday_bip::slip39::MAX_COUNT;

/// The most bytes one draw gives (the session's own limit).
pub(crate) const TAKE_MAX: usize = ANSWER_POOL * 32;

/// What a row that is offered writes.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Target {
    SeedHex,
    Xprv,
    Words,
    SeedQr,
    CompactSeedQr,
    HexEntropy,
    WordNumbers,
    Starts,
    SeedXor,
    SlipOne,
    SlipSet,
    Codex32,
}

/// A row that is a line saying why a form is not offered.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum NotOffered {
    Slip39Of64,
    NoWords,
    NoShares,
    NoList,
    NoShamir39,
}

/// What a row under To is.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum What {
    Target(Target),
    Not(NotOffered),
}

pub struct Row {
    pub what: What,
    applies: fn(&KeyInfo) -> bool,
}

impl Row {
    pub fn applies(&self, key: &KeyInfo) -> bool {
        (self.applies)(key)
    }

    pub fn target(&self) -> Option<Target> {
        match self.what {
            What::Target(t) => Some(t),
            What::Not(_) => None,
        }
    }
}

fn english_words(key: &KeyInfo) -> bool {
    key.has_words() && key.language == Language::English
}

/// English words, 12 or 24 of them: what SeedQR is defined on.
fn seedqr_words(key: &KeyInfo) -> bool {
    english_words(key) && matches!(key.word_count, Some(12 | 24))
}

const fn t(t: Target, applies: fn(&KeyInfo) -> bool) -> Row {
    Row {
        what: What::Target(t),
        applies,
    }
}

const fn n(n: NotOffered, applies: fn(&KeyInfo) -> bool) -> Row {
    Row {
        what: What::Not(n),
        applies,
    }
}

/// Every row under To, in `main`'s order: the index is the press's payload.
pub const ROWS: [Row; 17] = [
    t(Target::Words, KeyInfo::has_words),
    t(Target::SeedQr, seedqr_words),
    t(Target::CompactSeedQr, seedqr_words),
    t(Target::HexEntropy, KeyInfo::has_words),
    t(Target::WordNumbers, KeyInfo::has_words),
    t(Target::Starts, english_words),
    t(Target::SeedXor, english_words),
    t(Target::SlipOne, |k| matches!(k.seed_len, Some(16 | 32))),
    t(Target::SlipSet, |k| matches!(k.seed_len, Some(16 | 32))),
    t(Target::Codex32, |k| k.seed_len.is_some()),
    n(NotOffered::Slip39Of64, |k| k.seed_len == Some(64)),
    // A key loaded from an xprv holds no seed and no words.
    t(Target::SeedHex, |k| k.seed_len.is_some() || k.has_words()),
    t(Target::Xprv, |_| true),
    n(NotOffered::NoWords, |k| !k.has_words()),
    n(NotOffered::NoShares, KeyInfo::has_words),
    n(NotOffered::NoList, KeyInfo::has_words),
    n(NotOffered::NoShamir39, |_| true),
];

impl Target {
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
    Groups(i8),
    GroupK(i8),
    K(u8, i8),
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

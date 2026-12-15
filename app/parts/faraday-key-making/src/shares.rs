//! A key made as SLIP-39 shares (`main`'s `keygen` with `slip39`): the entropy the entries give is
//! the master secret, written only as shares. One group, any `needed` of the `dealt` restore it.

use faraday_bip::keys::Fingerprint;
use faraday_bip::slip39::{self, GroupSpec, Share};
use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;

/// The word counts of a share, in the order the Length card lists them: 20 words for a 128-bit
/// secret, 33 for 256.
pub const SHARE_COUNTS: [u8; 2] = [slip39::MIN_WORDS as u8, slip39::MAX_WORDS as u8];

/// The most shares a key is dealt as, the standard's own.
pub const MOST_SHARES: u8 = slip39::MAX_COUNT as u8;

/// The fewest shares a key is dealt as, and the fewest that restore it.
const LEAST: u8 = 2;

/// The shape of the split and, once the entries are in, the master secret and its shares. The
/// secret and the shares wipe on drop.
pub(crate) struct Sharing {
    needed: u8,
    count: u8,
    secret: Option<Zeroizing<Vec<u8>>>,
    dealt: Vec<Share>,
    /// The key the secret is, worked out once as the shares are dealt.
    fingerprint: Option<Fingerprint>,
    /// The share on screen.
    at: usize,
    /// The share the quiz is on.
    pub(crate) quizzed: usize,
    /// The split's bytes were asked for and are not in.
    pub(crate) asked: bool,
    /// The quiz of the share after `quizzed` waits for its order's bytes: the share before it is
    /// passed, and the right answer that passed it is kept.
    pub(crate) next_waits: bool,
}

impl Sharing {
    pub(crate) fn new() -> Sharing {
        Sharing {
            needed: 2,
            count: 3,
            secret: None,
            dealt: Vec::new(),
            fingerprint: None,
            at: 0,
            quizzed: 0,
            asked: false,
            next_waits: false,
        }
    }

    /// Drops the secret and the shares; the shape stays.
    pub(crate) fn forget(&mut self) {
        *self = Sharing {
            needed: self.needed,
            count: self.count,
            ..Sharing::new()
        };
    }

    pub(crate) fn shape(&self) -> (u8, u8) {
        (self.needed, self.count)
    }

    /// Steps the shares needed: never under two, never over the shares dealt. Whether it moved.
    pub(crate) fn step_needed(&mut self, by: i8) -> bool {
        let to = self
            .needed
            .saturating_add_signed(by)
            .clamp(LEAST, self.count);
        core::mem::replace(&mut self.needed, to) != to
    }

    /// Steps the shares dealt, up to the standard's most, taking the shares needed down with them.
    /// Whether it moved.
    pub(crate) fn step_dealt(&mut self, by: i8) -> bool {
        let to = self
            .count
            .saturating_add_signed(by)
            .clamp(LEAST, MOST_SHARES);
        self.needed = self.needed.min(to);
        core::mem::replace(&mut self.count, to) != to
    }

    pub(crate) fn set_secret(&mut self, entropy: &[u8]) {
        self.secret = Some(Zeroizing::new(entropy.to_vec()));
    }

    pub(crate) fn secret(&self) -> Option<&[u8]> {
        self.secret.as_ref().map(|s| s.as_slice())
    }

    pub(crate) fn dealt(&self) -> &[Share] {
        &self.dealt
    }

    pub(crate) fn fingerprint(&self) -> Option<Fingerprint> {
        self.fingerprint
    }

    pub(crate) fn at(&self) -> usize {
        self.at
    }

    /// Turns to the share before or after the one on screen. Whether it moved.
    pub(crate) fn turn(&mut self, by: i8) -> bool {
        let last = self.dealt.len().saturating_sub(1);
        let to = self.at.saturating_add_signed(isize::from(by)).min(last);
        core::mem::replace(&mut self.at, to) != to
    }

    /// Turns to the share the quiz asks.
    pub(crate) fn turn_to_quizzed(&mut self) {
        self.at = self.quizzed;
    }

    /// The fresh bytes the split of the secret takes (a lookup): none before the entries are in.
    pub(crate) fn random_len(&self) -> Option<usize> {
        let group = GroupSpec {
            threshold: self.needed,
            count: self.count,
        };
        let len = self.secret.as_ref()?.len();
        Some(faraday_keys::slip39_random_len(len, 1, &[group]))
    }

    /// Costs SLIP-39's PBKDF2 rounds and a master key (the fingerprint). Deals the secret into
    /// `needed` of `count` shares with `random`, fresh bytes of exactly [`Sharing::random_len`]:
    /// the first two the identifier, the rest the split's own, taken in turn. Any other length,
    /// or a split refused, deals nothing.
    pub(crate) fn deal(&mut self, c: &Compute, random: &[u8]) -> bool {
        let Some(secret) = self.secret.as_ref() else {
            return false;
        };
        if self.random_len() != Some(random.len()) {
            return false;
        }
        let Some((&[a, b], mut rest)) = random.split_first_chunk::<2>() else {
            return false;
        };
        let identifier = u16::from_le_bytes([a, b]) & 0x7fff;
        // One that would run past the bytes gets nothing, and the deal is refused.
        let mut short = false;
        let mut fill = |out: &mut [u8]| match rest.split_at_checked(out.len()) {
            Some((now, after)) => {
                out.copy_from_slice(now);
                rest = after;
            }
            None => short = true,
        };
        let mut out: Vec<Share> = Vec::new();
        out.resize_with(usize::from(self.count), Share::default);
        let made = faraday_keys::words::slip39_split(
            c,
            secret,
            identifier,
            self.needed,
            self.count,
            &mut fill,
            &mut out,
        );
        let Ok(n) = made else {
            return false;
        };
        if short || !rest.is_empty() || n != out.len() {
            return false;
        }
        self.fingerprint = faraday_keys::identity::fingerprint_of_seed(c, secret);
        self.dealt = out;
        self.at = 0;
        true
    }
}

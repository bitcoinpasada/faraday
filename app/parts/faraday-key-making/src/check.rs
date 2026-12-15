//! The randomness check on the entries (`main`'s `check_rows` and `caution_lines`): what was
//! counted and what looks unlike chance. A caution refuses nothing: the person decides.

use faraday_entropy::{DICE_CHI_SQUARE_LIMIT, DICE_SKEW_MIN, SUITS, Source};
use faraday_kernel::Public;

use crate::state::State;

/// Something in the entries that chance seldom gives.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Caution {
    /// A long run of one result.
    LongRun,
    /// One result came up much more than the others.
    Skewed,
    /// A long run counting up or down.
    Sequential,
    /// Cards in the order of a new deck.
    InOrder,
}

/// The counts of one source's entries.
pub enum Counts {
    /// Dice rolls.
    Rolls {
        /// How many rolls.
        rolls: usize,
        /// How often each face came up, the 1 first.
        faces: [u32; 6],
        /// The chi-square against a fair die and whether it is high: none under direct selection,
        /// which keeps only some faces.
        chi_square: Option<(f32, bool)>,
        /// The longest run and its face.
        run: (u32, u8),
    },
    /// Coin flips, or dice read as flips.
    Flips {
        /// Heads.
        heads: u32,
        /// Tails.
        tails: u32,
        /// The longest run and whether it was heads.
        run: (u32, bool),
    },
    /// Cards drawn.
    Cards {
        /// How many cards.
        cards: usize,
        /// Each suit and how often it came up.
        suits: [(char, u32); 4],
    },
    /// Hex digits typed.
    Digits(usize),
    /// The sources a mix took, each with the start of its SHA-256.
    Mixed(Vec<(Source, [u8; 8])>),
    /// This device's generator.
    Device,
}

impl State {
    /// The cautions on the entries of the source being entered, in the order they are listed.
    /// Entries still to come are not one.
    pub fn cautions(&self) -> Vec<Caution> {
        let w = self.warnings();
        [
            (w.long_run, Caution::LongRun),
            (w.skewed, Caution::Skewed),
            (w.sequential, Caution::Sequential),
            (w.in_order, Caution::InOrder),
        ]
        .into_iter()
        .filter_map(|(on, caution)| on.then_some(caution))
        .collect()
    }

    /// The counts of the entries. Lent only with the proof that no stick is in: they are the
    /// key's own entries, counted.
    pub fn counted(&self, _: faraday_kernel::NoStick<'_>) -> Counts {
        match self.source() {
            Source::Coins => self.flips_counted(),
            Source::Dice if self.by_die() => self.flips_counted(),
            Source::Dice => {
                let st = self.dice().stats();
                let rolls = self.dice().len();
                let high = st.chi_square > DICE_CHI_SQUARE_LIMIT && rolls >= DICE_SKEW_MIN;
                Counts::Rolls {
                    rolls,
                    faces: st.counts,
                    chi_square: (!self.procedure().direct()).then_some((st.chi_square, high)),
                    run: (st.longest_run, st.run_face),
                }
            }
            Source::Cards => {
                let mut suits = SUITS.map(|s| (s, 0));
                let drawn = self.cards().stats().suits;
                suits.iter_mut().zip(drawn).for_each(|(s, n)| s.1 = n);
                Counts::Cards {
                    cards: self.cards().len(),
                    suits,
                }
            }
            Source::Hex => Counts::Digits(self.progress().0),
            Source::Mix => Counts::Mixed(self.mix_commitments()),
            Source::Device | Source::SeedXor | Source::Camera => Counts::Device,
        }
    }

    fn flips_counted(&self) -> Counts {
        let st = self.coins().stats();
        Counts::Flips {
            heads: st.heads,
            tails: st.tails,
            run: (st.longest_run, st.run_heads),
        }
    }

    /// Whether New key's Entries card shows the randomness check: every entry of words made from
    /// one's own entries is in. SLIP-39 shares have a card of their own for it, and a source that
    /// the device makes or a mix has no counts.
    pub fn checks(&self) -> bool {
        !self.shares()
            && self.ready()
            && matches!(
                self.source(),
                Source::Dice | Source::Coins | Source::Cards | Source::Hex
            )
    }
}

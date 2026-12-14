//! Check my copy: the typed check is the copy-check part's (`faraday-copy-check`); the copy grid's
//! mark, which the kit's grid counts, is the feature's.

use faraday_organisms::qr_grid::copy_blocks;

pub use faraday_copy_check::{
    MISSES, Numbers, PIN_MAX, Typed, WordCheck, copy_indices, copy_key, electrum_extension_matches,
    electrum_words_match, seedqr_side,
};

/// A grid's mark `pin` kept on a SeedQR of side `n`: at most its last row, or its last block.
#[must_use]
pub fn pin_on(rows: bool, pin: usize, n: usize) -> usize {
    let count = if rows { n } else { copy_blocks(n).pow(2) };
    pin.min(count.saturating_sub(1))
}

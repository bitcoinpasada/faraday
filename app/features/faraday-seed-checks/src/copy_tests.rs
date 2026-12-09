//! Check my copy's grid mark, which the kit's grid counts: the feature's own (the typed check's
//! tests are the copy-check part's).

use crate::copy_check::pin_on;

/// Invariant: The copy grid's mark stays on the grid whatever it was: at most its last row, or its last block of five.
/// Regression: The copy grid's mark is left past the last block after a smaller grid.
/// Owner: app
#[test]
fn the_copy_grids_mark_stays_on_it() {
    // Blocks of five: 21 is five a side, 29 six a side.
    assert_eq!(pin_on(false, 35, 21), 24);
    assert_eq!(pin_on(false, 35, 29), 35);
    assert_eq!(pin_on(true, 40, 25), 24);
    assert_eq!(pin_on(false, 3, 25), 3);
}

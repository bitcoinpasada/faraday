//! Read a Bitcoin Core wallet's confirmation sheet is the one every wallet comes in through
//! (`docs/WALLETS.md` §3.5): each key, then the descriptor checksum. Core's file gives each half
//! of its pair a checksum of its own and none of the wallet, so the sheet shows the wallet's own,
//! worked out.

use faraday_strings::EN;
use faraday_text::Text;

use super::{ctx, sheet_drawn, view, waiting_for_the_sheet};

/// Invariant: Read a Bitcoin Core wallet's confirmation sheet shows each of the wallet's keys and its descriptor checksum, the wallet's own labelled "worked out here, none given", since Core's file gives no checksum of the wallet as a whole.
/// Regression: Core import draws a sheet of its own again, with no checksum row, or labels the worked-out checksum as one the file gave.
/// Owner: app
#[test]
fn a_core_wallet_on_its_sheet_shows_the_checksum_worked_out() {
    let view = view();
    let cx = ctx(&view);
    let state = waiting_for_the_sheet(&cx);
    let sheet = state
        .inner()
        .confirm
        .as_ref()
        .expect("the wallet on its sheet");
    let own = sheet.0.confirm().policy.checksum();
    let row = format!(
        "{}: {}",
        EN.mscheck_checksum,
        Text::fill(EN.mscheck_checksum_worked_out, &[own]).as_str()
    );
    let shown = sheet_drawn(&state, &view);
    let second = Text::fill(EN.mscheck_key, &["2"]);
    assert!(
        shown.iter().any(|l| l.starts_with(second.as_str())),
        "{shown:?}"
    );
    assert!(shown.contains(&row), "{shown:?}");
    let holds = format!(
        "{}: {}",
        EN.mscheck_checksum,
        Text::fill(EN.mscheck_checksum_holds, &[own]).as_str()
    );
    assert!(!shown.contains(&holds), "{shown:?}");
}

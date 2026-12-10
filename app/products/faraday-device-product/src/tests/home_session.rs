//! What is loaded shows in Home's session pane on every layout Home has (`docs/SESSION-PANE.md`
//! §2 and §3): a key typed in Add a key and a wallet a finished Restore made, read from the
//! pane's rows (a key's details name it on the wide layout; the compact box's key row carries it).

use faraday_present::SessionPress as S;

use super::home_scan::pane_keys;
use super::restore_slot::{add_words, at_the_slot, onward, restore, words_way};
use super::{ORDINARY, Run, home, session_press, with_typed_at};

/// The owner's windows (a laptop's and a full-HD monitor's), then the Pi's panel and a phone,
/// where Home's pane is the compact box.
const SIZES: [(u16, u16, u16); 4] = [
    (1280, 800, 96),
    (1920, 1080, 96),
    (480, 640, 286),
    (412, 915, 420),
];

/// ORDINARY's master fingerprint, worked out outside Faraday.
const ORDINARY_KEY: [u8; 4] = [0xbf, 0x45, 0x9b, 0x98];

/// The keys Home's pane names: the compact box's key rows by their Make a wallet, else the wide
/// pane's Keys rows by their details.
fn home_keys(run: &mut Run) -> Vec<[u8; 4]> {
    let boxed: Vec<[u8; 4]> = run
        .runtime
        .hits()
        .iter()
        .filter_map(|h| match session_press(&h.press) {
            Some(S::MakeWallet(fp)) => Some(*fp),
            _ => None,
        })
        .collect();
    if boxed.is_empty() {
        pane_keys(run)
    } else {
        boxed
    }
}

/// Whether Home's pane draws a row whose press is `is`.
fn pane_row(run: &Run, is: impl Fn(&S) -> bool) -> bool {
    run.runtime
        .hits()
        .iter()
        .any(|h| session_press(&h.press).is_some_and(&is))
}

/// Whether the display of `size` lays Home out with the compact box (the Pi's panel, a phone).
fn compact(size: (u16, u16, u16)) -> bool {
    size.0 < 600
}

/// Invariant: A key typed in Add a key shows in Home's session pane on the owner's windows, the Pi's panel and a phone: a Keys row on the wide layout, a key row of the compact box on the others, each naming that key.
/// Regression: The owner saw nothing loaded reach Home's pane; Home's pane was checked on one window size alone (1366 by 768).
/// Owner: app
#[test]
fn a_key_typed_in_shows_in_homes_pane_on_every_layout() {
    for size in SIZES {
        let mut run = with_typed_at(size, ORDINARY);
        home(&mut run);
        run.rest();
        assert_eq!(home_keys(&mut run), vec![ORDINARY_KEY], "{size:?}");
    }
}

/// Invariant: A wallet a finished Restore made (one key, its seed typed for the slot) shows in Home's session pane on the owner's windows as a row that opens it; on the Pi's panel and a phone the compact box, which lists a wallet only while it needs something and a key only while no wallet uses it, holds All keys with the wallet's key counted (`docs/SESSION-PANE.md` §3).
/// Regression: The owner saw no wallet reach Home's pane; no test looked at Home's pane after a Restore.
/// Owner: app
#[test]
fn a_restored_wallet_shows_in_homes_pane_on_every_layout() {
    for size in SIZES {
        let mut run = at_the_slot(size);
        run.touch(&words_way());
        run.rest();
        add_words(&mut run, ORDINARY);
        onward(&mut run);
        onward(&mut run);
        assert!(
            run.draws_where(
                |p| *p == restore(faraday_restore::Press::Then(faraday_restore::Then::Wallets))
            ),
            "{size:?}: Restore is done"
        );
        home(&mut run);
        run.rest();
        if compact(size) {
            assert!(
                pane_row(&run, |s| matches!(s, S::AllKeys)),
                "{size:?}: the box's All keys"
            );
        } else {
            assert!(
                pane_row(&run, |s| matches!(s, S::Wallet(_))),
                "{size:?}: the wallet's row"
            );
        }
    }
}

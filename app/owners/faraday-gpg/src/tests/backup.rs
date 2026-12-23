//! The key shown waiting for its backup, as the app's backup flow tells it (F32).

use faraday_kernel::{Feature, route, vaults};

use super::{THEN, checked_cx, fingerprint_of, held, made};
use crate::{Gpg, Msg, Press, Refusal, State};

/// Invariant: a key whose backup flow has a place not yet written neither signs nor renews, and once every place is written it does; another key's backup holds nothing up.
/// Regression: a key signed while its backup was still half written, or every key waited for the backup of one (F32).
/// Owner: app
#[test]
fn a_key_with_a_backup_not_written_everywhere_waits() {
    let key = made("Ann <ann@example.org>", 0);
    let h = held(Some(&key), None);
    let cx = checked_cx(&h, Some(THEN + 60));
    let mut state = State::new();
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    drop(route::<Gpg>(&mut state, Press::Term(1).into(), &cx));
    let mine = fingerprint_of(&key);
    for (fingerprint, all, waits) in [
        (mine, false, true),
        (mine, true, false),
        ([9; 20], false, false),
    ] {
        let backup = vaults::GpgBackup {
            fingerprint,
            written: if all { 2 } else { 1 },
            places: 2,
            all,
        };
        drop(route::<Gpg>(&mut state, Msg::Backups(vec![backup]), &cx));
        for press in [Press::Sign, Press::Renew] {
            assert_eq!(
                Gpg::refuses(&state, &Msg::Press(press), &cx.view),
                waits.then_some(Refusal::WaitsForBackup)
            );
        }
    }
}

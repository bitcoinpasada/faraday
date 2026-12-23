//! The kept old parts' and shares' tests' ways in (`docs/BACKUP-FLOW.md` §17.26): a backup of the
//! test wallet whose key's Seed XOR set was split again before its checklist, so the parts Begin
//! placed are kept old parts, and the presses of the checklist's paper section as it draws them.

use faraday_kernel::{Ctx, StepFlow};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use super::{Pressing, Run, begun_run, press_bar, tell};
use crate::{Old, Press, Step};

/// The key's own set's two parts, as the test kit records them: kept old parts once it is split
/// again.
pub(super) const OLD_A: [u8; 4] = [9, 9, 9, 0];
pub(super) const OLD_B: [u8; 4] = [9, 9, 9, 1];

/// The backup of the test wallet begun and its plan made into the checklist, the key's set split
/// again `splits` times on the seed's copy item, the parts put away, and Back to the checklist:
/// the checklist's first save is still out.
pub(super) fn split_again(cx: &Ctx<'_>, splits: u8) -> Run {
    let mut state = begun_run(cx);
    for salt in 1..=splits {
        let (_, made) = super::split_parts::split_kept(&mut state, cx, salt);
        assert!(tell(&mut state, cx, made).notes.is_empty());
    }
    super::split_parts::put_away(&mut state, cx);
    let _ = press_bar(&mut state, cx, Pressing::Back);
    assert_eq!(state.inner().at(), Step::Checklist);
    state
}

/// **I destroyed it** on `old`.
pub(super) fn destroyed(old: Old) -> Pressing {
    FlowPress::Own(Press::OldDestroyed(old))
}

/// **Still kept** on `old`.
pub(super) fn still_kept(old: Old) -> Pressing {
    FlowPress::Own(Press::OldKept(old))
}

/// Where the plan keeps `old` now, by place.
pub(super) fn places_of(state: &Run, old: Old) -> Vec<usize> {
    crate::old::kept(state.inner().answers())
        .into_iter()
        .filter(|(o, _)| *o == old)
        .map(|(_, p)| p)
        .collect()
}

/// Kept old part `n`'s row, as the section draws it at place `p` (no place named by the plan).
pub(super) fn part_row(n: u64, p: usize) -> String {
    let place = crate::board::view::place_name(p);
    Text::fill(
        EN.paper_old_part_row,
        &[Text::num(n).as_str(), place.as_str()],
    )
    .as_str()
    .to_owned()
}

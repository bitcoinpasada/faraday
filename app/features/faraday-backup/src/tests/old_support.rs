//! The kept old parts' and shares' tests' ways in (`docs/BACKUP-FLOW.md` §17.26): a backup of the
//! test wallet whose key's Seed XOR set was split again before its checklist, so the parts Begin
//! placed are kept old parts, and the presses of the checklist's paper section as it draws them.

use faraday_kernel::{Carried, Ctx, Feature, FlowMsg, StepFlow, WalletId};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use super::{Pressing, Run, Seen, press_drawn};
use crate::{BackUp, From, Old, Own, Press, Step};

/// The key's own set's two parts, as the test kit records them: kept old parts once it is split
/// again.
pub(super) const OLD_A: [u8; 4] = [9, 9, 9, 0];
pub(super) const OLD_B: [u8; 4] = [9, 9, 9, 1];

/// A message routed to the backup as the runner routes it.
pub(super) fn route(state: &mut Run, cx: &Ctx<'_>, m: Own) -> Seen {
    faraday_app_test::seen(faraday_kernel::route::<BackUp>(state, FlowMsg::Own(m), cx))
}

/// The backup of the test wallet begun, the key's set split again into each of `splits` in turn,
/// then its plan made into the checklist by the drawn Continue: the checklist's first save is
/// still out.
pub(super) fn split_again(cx: &Ctx<'_>, splits: &[[[u8; 4]; 2]]) -> Run {
    let (mut state, _) = <BackUp as Feature>::start(&mut Carried::empty(), cx);
    let begin = Own::Begin {
        wallet: WalletId::minted(0),
        from: From::Wallet,
    };
    let _ = route(&mut state, cx, begin);
    for parts in splits {
        let made = Own::PartsMade {
            seed: 0,
            parts: parts.to_vec(),
        };
        assert!(route(&mut state, cx, made).notes.is_empty());
    }
    let _ = press_drawn(&mut state, cx, false, Pressing::continue_hit());
    assert_eq!(state.inner().at(), Step::Checklist);
    state
}

/// The checklist begun on `cx` as it stands, by the drawn Continue: the first save still out.
pub(super) fn to_checklist(cx: &Ctx<'_>) -> Run {
    split_again(cx, &[])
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

//! The kept old Seed XOR parts and SLIP-39 shares of Back up's paper sections
//! (`docs/BACKUP-FLOW.md` §17.26, F285, F293): each one the plan's map keeps at a place, with
//! **I destroyed it**, which takes it off the plan, and **Still kept**, which leaves it there,
//! marked for this visit.
//!
//! A part is named by its seed and its own master fingerprint, a share by its seed, its old set's
//! identifier, its group and its member, as the plan's spot lines name them: never by where it
//! stands in a list, so a press from a frame drawn before the plan changed takes off no other.

use faraday_kernel::Ctx;
use faraday_plan::{Answers, At, Edit, What};

use crate::BackUp;

/// A kept old Seed XOR part or SLIP-39 share, as Back up's paper sections name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Old {
    /// A kept old Seed XOR part: its seed and its own master fingerprint.
    Part(usize, [u8; 4]),
    /// A kept old SLIP-39 share: its seed, its old set's identifier, its group and its member.
    Share(usize, u16, usize, usize),
}

impl Old {
    /// What the plan's map keeps for it.
    pub(crate) fn what(self) -> What {
        match self {
            Old::Part(i, fp) => What::XorKept(i, fp),
            Old::Share(i, id, g, m) => What::Slip39Kept(i, id, g, m),
        }
    }

    /// It leaves the plan `a` wherever it is kept.
    pub(crate) fn leave(self, a: &mut Answers) {
        match self {
            Old::Part(i, fp) => a.destroy_kept(i, fp),
            Old::Share(i, id, g, m) => a.destroy_kept_slip39(i, id, g, m),
        }
    }

    /// The kept old part or share `w` is, where it is one.
    fn of(w: What) -> Option<Old> {
        match w {
            What::XorKept(i, fp) => Some(Old::Part(i, fp)),
            What::Slip39Kept(i, id, g, m) => Some(Old::Share(i, id, g, m)),
            _ => None,
        }
    }

    /// The seed it is an old part or share of.
    pub(crate) fn seed(self) -> usize {
        match self {
            Old::Part(i, _) | Old::Share(i, ..) => i,
        }
    }
}

/// Each kept old part and share the plan's map keeps at a place, in the map's order, with the
/// place (`main`'s `kept_old` and `kept_old_shares`). A plan with no map of its own keeps none.
pub(crate) fn kept(a: &Answers) -> Vec<(Old, usize)> {
    let mut out = Vec::new();
    for spot in a.map.iter().flatten() {
        if let At::Place(p) = spot.at {
            out.extend(
                spot.holds
                    .iter()
                    .filter_map(|(w, _)| Old::of(*w))
                    .map(|o| (o, p)),
            );
        }
    }
    out
}

impl BackUp {
    /// **I destroyed it** on a kept old part or share: it leaves the plan wherever it is kept,
    /// its old set's line going once none of the set is left on the map, and the drop is
    /// recorded at each of its places so that the save takes its notes off with it (`main`'s
    /// 8a9450198: the notes go even when no vault takes this save, at the next one). One the plan
    /// no longer keeps (a press from a frame drawn before) changes nothing.
    pub(crate) fn old_destroyed(&mut self, old: Old, cx: &Ctx<'_>) {
        let places: Vec<usize> = kept(self.answers())
            .into_iter()
            .filter(|(o, _)| *o == old)
            .map(|(_, p)| p)
            .collect();
        if places.is_empty() {
            return;
        }
        let mut a = self.answers().clone();
        old.leave(&mut a);
        for p in places {
            self.note_edit(Edit::Drop(At::Place(p), old.what()));
        }
        self.old_answered_mut().retain(|o| *o != old);
        self.set_answers(a, cx);
    }

    /// **Still kept** on a kept old part or share the plan keeps: it stays where it is, marked
    /// as answered for this visit, and the plan is as it was.
    pub(crate) fn old_still_kept(&mut self, old: Old) {
        let on = kept(self.answers()).iter().any(|(o, _)| *o == old);
        if on && !self.old_answered().contains(&old) {
            self.old_answered_mut().push(old);
        }
    }
}

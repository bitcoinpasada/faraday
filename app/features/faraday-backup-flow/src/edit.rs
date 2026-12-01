//! The rules of the Where card: which edits of the plan are allowed and what each leaves behind.
//!
//! These are pure edits of a [`Plan`]. What an edit also does to the flow (the slots, the open
//! vaults, the reading) is the flow's, and is told by [`Edit`]: the vaults the edit left no place
//! for, in their number before [`settle`] renumbers them.

use crate::kind::Kind;
use crate::plan::{Plan, Tidied, VaultPlan};

/// Why an edit of the plan is not done. `main` ignores each of these without a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Declined {
    /// A wallet's places and sticks are its map's, not this card's.
    Wallet,
    /// The plan has no such place or vault.
    NoSuch,
    /// A written place is only taken out as destroyed, and an unwritten one only before its
    /// write.
    WrongState,
    /// A place with a written stick keeps its vaults.
    Written,
    /// The flow keeps at least the fewest places its kind needs.
    AtMinimum,
    /// The made key would be left in no vault it was made in.
    KeyLost,
    /// A place keeps at least one vault's stick.
    LastVault,
    /// One stick for both needs a place with two vaults.
    NeedsTwo,
}

/// What the flow knows of one place's slots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PlaceSlots {
    /// The place has a slot: a stick is asked for there.
    pub has_slots: bool,
    /// One of them was written.
    pub written: bool,
}

/// What the rules read of the flow besides the plan.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rules<'a> {
    /// What the flow makes.
    pub kind: Kind,
    /// The key is made.
    pub made: bool,
    /// The vaults the key was made in.
    pub made_in: &'a [usize],
    /// Each place's slots, by place; a place past the end has none.
    pub places: &'a [PlaceSlots],
}

impl Rules<'_> {
    fn at(&self, p: usize) -> PlaceSlots {
        self.places.get(p).copied().unwrap_or_default()
    }

    /// The made key stays in a vault it was made in once `after` is the plan.
    fn keeps_key(&self, after: &Plan) -> bool {
        !self.made || after.used_vaults().iter().any(|v| self.made_in.contains(v))
    }
}

/// What an edit left for the flow to settle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Edit {
    /// The vaults no place keeps any more, by their number before [`settle`].
    pub dropped: Vec<usize>,
}

fn dropped_since(plan: &Plan, used_before: &[usize]) -> Edit {
    let now = plan.used_vaults();
    Edit {
        dropped: used_before
            .iter()
            .copied()
            .filter(|v| !now.contains(v))
            .collect(),
    }
}

/// A place is added, keeping the first vault in use (a wallet's places are its map's).
pub(crate) fn add_place(plan: &mut Plan, kind: Kind) -> Result<(), Declined> {
    if kind.is_wallet() {
        return Err(Declined::Wallet);
    }
    let v = plan.used_vaults().first().copied().unwrap_or(0);
    if plan.vaults.is_empty() {
        plan.vaults.push(VaultPlan::default());
    }
    plan.places.push(vec![v]);
    Ok(())
}

/// Takes place `p` out of the plan: before its write at once, after it only as "I destroyed this
/// copy". The key is never taken out of the last vault that holds it. What the flow does to its
/// slots is the flow's: a slot of the place goes ([`crate::plan::Target::after_removing`]) and its
/// public files go to the first slot left.
pub(crate) fn remove_place(
    plan: &mut Plan,
    rules: &Rules<'_>,
    p: usize,
    destroyed: bool,
) -> Result<Edit, Declined> {
    // A wallet's places are its plan's: Back up's questions take them out.
    if rules.kind.is_wallet() && !destroyed {
        return Err(Declined::Wallet);
    }
    if p >= plan.places.len() {
        return Err(Declined::NoSuch);
    }
    let at = rules.at(p);
    if !at.has_slots {
        return Err(Declined::NoSuch);
    }
    if at.written != destroyed {
        return Err(Declined::WrongState);
    }
    if plan.stick_places().len() <= rules.kind.min_places() {
        return Err(Declined::AtMinimum);
    }
    let used_before = plan.used_vaults();
    // As `main` reads it: only the place's own row goes, not what is joined to it.
    let mut after = plan.clone();
    after.places.remove(p);
    if !rules.keeps_key(&after) {
        return Err(Declined::KeyLost);
    }
    plan.remove_place(p);
    if plan.public_at == p {
        plan.public_at = 0;
    } else if plan.public_at > p {
        plan.public_at -= 1;
    }
    for vp in &mut plan.vaults {
        if let Some((fp, _)) = vp.from.as_mut()
            && *fp > p
        {
            *fp -= 1;
        }
    }
    Ok(dropped_since(plan, &used_before))
}

/// Place `p` keeps vault `v`'s stick alone; a vault number past the last names a new vault.
pub(crate) fn place_vault(
    plan: &mut Plan,
    rules: &Rules<'_>,
    p: usize,
    v: usize,
) -> Result<Edit, Declined> {
    if rules.kind.is_wallet() {
        return Err(Declined::Wallet);
    }
    if p >= plan.places.len() {
        return Err(Declined::NoSuch);
    }
    if rules.at(p).written {
        return Err(Declined::Written);
    }
    let v = v.min(plan.vaults.len());
    let used_before = plan.used_vaults();
    let mut after = plan.clone();
    if let Some(place) = after.places.get_mut(p) {
        *place = vec![v];
    }
    if !rules.keeps_key(&after) {
        return Err(Declined::KeyLost);
    }
    if v >= plan.vaults.len() {
        plan.vaults.push(VaultPlan::default());
    }
    if let Some(place) = plan.places.get_mut(p) {
        *place = vec![v];
    }
    plan.together.retain(|&q| q != p);
    plan.joined.retain(|j| j.0 != p);
    Ok(dropped_since(plan, &used_before))
}

/// Place `p` also keeps the stick of vault `v`, or stops.
pub(crate) fn also_vault(
    plan: &mut Plan,
    rules: &Rules<'_>,
    p: usize,
    v: usize,
) -> Result<Edit, Declined> {
    if rules.kind.is_wallet() {
        return Err(Declined::Wallet);
    }
    if p >= plan.places.len() || v >= plan.vaults.len() {
        return Err(Declined::NoSuch);
    }
    if rules.at(p).written {
        return Err(Declined::Written);
    }
    let used_before = plan.used_vaults();
    let mut after = plan.clone();
    if !after.toggle_place_vault(p, v) {
        return Err(Declined::LastVault);
    }
    if !rules.keeps_key(&after) {
        return Err(Declined::KeyLost);
    }
    if let (Some(place), Some(new)) = (plan.places.get_mut(p), after.places.get(p)) {
        place.clone_from(new);
    }
    plan.joined = after.joined;
    Ok(dropped_since(plan, &used_before))
}

/// **One stick for both**: a place that keeps several vaults keeps them on one stick, or on one
/// each.
pub(crate) fn together(plan: &mut Plan, rules: &Rules<'_>, p: usize) -> Result<(), Declined> {
    // A wallet's sticks are its map's, a vault on each.
    if rules.kind.is_wallet() {
        return Err(Declined::Wallet);
    }
    if plan.places.get(p).is_none_or(|vs| vs.len() < 2) {
        return Err(Declined::NeedsTwo);
    }
    if rules.at(p).written {
        return Err(Declined::Written);
    }
    if plan.together.contains(&p) {
        plan.together.retain(|&q| q != p);
    } else {
        plan.together.push(p);
    }
    Ok(())
}

/// Drops the vaults no place keeps and renumbers the rest, once the flow has done what it does for
/// the vaults an edit dropped. A wallet's vaults are its map's and are not tidied.
pub(crate) fn settle(plan: &mut Plan, kind: Kind) -> Option<Tidied> {
    (!kind.is_wallet()).then(|| plan.tidy())
}

/// Whether Continue on the Where card is allowed: a non-wallet keeps its fewest stick places.
/// (A wallet may keep nothing on a stick at all: its plan decides.)
pub(crate) fn can_continue(plan: &Plan, kind: Kind) -> bool {
    kind.is_wallet() || plan.stick_places().len() >= kind.min_places()
}

/// A press the flow gates while a write is under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gated {
    /// Any press that changes the plan or goes on from its card.
    PlanPress,
    /// Back or Leave.
    Out,
    /// Anything else.
    Other,
}

/// Whether a press is ignored while `writing`: the plan does not change under a write, and
/// leaving is no way out of one, where pulling the stick is the way to stop.
pub(crate) fn ignored_while_writing(writing: bool, press: Gated) -> bool {
    writing && press != Gated::Other
}

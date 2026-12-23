//! The Sticks and vaults card's edits of the plan (`docs/STICK-SETUP.md` §2): its two counts and
//! its layout. Each stick of the card is a place of the plan with one stick, holding the vaults
//! laid on it (several on one stick are kept together, §6.3). Unlike the place edits of
//! `edit.rs`, a vault taken off every stick stays in the plan, on the list of vaults on no stick,
//! and Continue waits for it (§2.5).
//!
//! These are pure edits of a [`Plan`], refused as `edit.rs` refuses: a wallet's places are its
//! map's, a written stick keeps its vaults, and the made key is never left in no vault it was
//! made in or on fewer sticks than its kind needs.

use crate::edit::{Declined, Edit, Rules};
use crate::plan::{Plan, VaultPlan};

/// The most sticks the card counts.
pub(crate) const MAX_STICKS: usize = 1024;
/// The most vaults a plan holds.
pub(crate) const MAX_VAULTS: usize = faraday_plan::MAX_VAULTS;

/// The card's first layout of `vaults` vaults on `sticks` sticks (§2.3): Vault 1 on the first
/// stick, Vault 2 on the second and so on; with more vaults than sticks the rest go on the last
/// stick, and with more sticks than vaults the sticks after them hold a copy of the last vault.
pub(crate) fn at_first(vaults: usize, sticks: usize) -> Vec<Vec<usize>> {
    let last = vaults.checked_sub(1);
    let mut out: Vec<Vec<usize>> = (0..sticks)
        .map(|s| match last {
            Some(l) => vec![s.min(l)],
            None => Vec::new(),
        })
        .collect();
    if let Some(on) = out.last_mut()
        && vaults > sticks
    {
        on.extend(sticks..vaults);
    }
    out
}

/// Whether the plan is still the first layout of its counts: a count changed then lays the
/// vaults out again by the same rule.
fn is_first(plan: &Plan) -> bool {
    plan.joined.is_empty() && plan.places == at_first(plan.vaults.len(), plan.places.len())
}

/// The vaults stick `p` of the card holds: its place's vaults and those joined to its stick.
pub(crate) fn on_stick(plan: &Plan, p: usize) -> Vec<usize> {
    let mut out: Vec<usize> = plan.places.get(p).cloned().unwrap_or_default();
    for &(q, _, v) in &plan.joined {
        if q == p && !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

/// Each stick holding several vaults keeps them together on one stick.
fn together_follows(plan: &mut Plan) {
    plan.together = (0..plan.places.len())
        .filter(|&p| plan.places.get(p).is_some_and(|vs| vs.len() > 1))
        .collect();
}

/// The plan for the flow's checks: refused for a wallet and for a written stick.
fn check(plan: &Plan, rules: &Rules<'_>, p: Option<usize>) -> Result<(), Declined> {
    if rules.kind.is_wallet() {
        return Err(Declined::Wallet);
    }
    if let Some(p) = p {
        if p >= plan.places.len() {
            return Err(Declined::NoSuch);
        }
        if rules.places.get(p).is_some_and(|s| s.written) {
            return Err(Declined::Written);
        }
    }
    Ok(())
}

/// `after` is taken where every written stick holds what it held and the made key stays in a
/// vault it was made in and on the fewest sticks its kind needs.
fn keep_key(plan: &mut Plan, rules: &Rules<'_>, mut after: Plan) -> Result<Edit, Declined> {
    // A written stick keeps what it holds: a count's new layout does not move it either.
    let kept = (0..plan.places.len()).all(|p| {
        !rules.places.get(p).is_some_and(|s| s.written) || on_stick(&after, p) == on_stick(plan, p)
    });
    if !kept {
        return Err(Declined::Written);
    }
    if rules.made
        && !after
            .used_vaults()
            .iter()
            .any(|v| rules.made_in.contains(v))
    {
        return Err(Declined::KeyLost);
    }
    // Nor does it leave a made key fewer sticks than its kind needs: the copies written so far
    // would read as every copy there is (`docs/BACKUP-FLOW.md` §13).
    let sticks = after.stick_places().len();
    if rules.made && sticks < rules.kind.min_places() && sticks < plan.stick_places().len() {
        return Err(Declined::AtMinimum);
    }
    together_follows(&mut after);
    let before = plan.used_vaults();
    *plan = after;
    let now = plan.used_vaults();
    Ok(Edit {
        dropped: before.into_iter().filter(|v| !now.contains(v)).collect(),
    })
}

/// The Vaults count: one more vault, placed by the first layout's rule, or the last vault taken
/// away from every stick and from the plan. The count stays within 1 and [`MAX_VAULTS`].
pub(crate) fn vaults(plan: &mut Plan, rules: &Rules<'_>, more: bool) -> Result<Edit, Declined> {
    check(plan, rules, None)?;
    let n = plan.vaults.len();
    let mut after = plan.clone();
    if more {
        if n >= MAX_VAULTS {
            return Err(Declined::NoSuch);
        }
        let first = is_first(plan);
        after.vaults.push(VaultPlan::default());
        if first {
            after.places = at_first(n + 1, after.places.len());
        } else if let Some(p) = after.places.len().checked_sub(1).map(|l| n.min(l))
            && !rules.places.get(p).is_some_and(|s| s.written)
            && let Some(on) = after.places.get_mut(p)
        {
            // A layout the person changed: the new vault goes on its own stick by the rule, beside
            // what that stick holds; on a written stick it waits on the list.
            on.push(n);
        }
        return keep_key(plan, rules, after);
    }
    let Some(v) = n.checked_sub(1).filter(|&v| v > 0) else {
        return Err(Declined::LastVault);
    };
    let on_written = (0..plan.places.len())
        .any(|p| rules.places.get(p).is_some_and(|s| s.written) && on_stick(plan, p).contains(&v));
    if on_written {
        return Err(Declined::Written);
    }
    let first = is_first(plan);
    for on in &mut after.places {
        on.retain(|&u| u != v);
    }
    after.joined.retain(|j| j.2 != v);
    after.vaults.truncate(v);
    if first {
        after.places = at_first(v, after.places.len());
    }
    let mut edit = keep_key(plan, rules, after)?;
    if !edit.dropped.contains(&v) {
        edit.dropped.push(v);
    }
    Ok(edit)
}

/// The Sticks count: one more stick at the end, holding a copy of the last vault, or the last
/// stick taken away, a vault on no stick then going back to the list. The count stays within 1
/// and [`MAX_STICKS`].
pub(crate) fn sticks(plan: &mut Plan, rules: &Rules<'_>, more: bool) -> Result<Edit, Declined> {
    check(plan, rules, None)?;
    let m = plan.places.len();
    let mut after = plan.clone();
    if more {
        if m >= MAX_STICKS {
            return Err(Declined::NoSuch);
        }
        if is_first(plan) {
            after.places = at_first(plan.vaults.len(), m + 1);
        } else {
            after
                .places
                .push(plan.vaults.len().checked_sub(1).into_iter().collect());
        }
        return keep_key(plan, rules, after);
    }
    let Some(p) = m.checked_sub(1).filter(|&p| p > 0) else {
        return Err(Declined::AtMinimum);
    };
    check(plan, rules, Some(p))?;
    if is_first(plan) {
        after.places = at_first(plan.vaults.len(), p);
    } else {
        after.remove_place(p);
    }
    if after.public_at >= p {
        after.public_at = 0;
    }
    keep_key(plan, rules, after)
}

/// Vault `v` put on stick `p`, beside what it holds: from the list, or as a copy of the vault
/// chosen on another stick. Refused where the stick holds it already.
pub(crate) fn put_on(
    plan: &mut Plan,
    rules: &Rules<'_>,
    p: usize,
    v: usize,
) -> Result<Edit, Declined> {
    check(plan, rules, Some(p))?;
    if v >= plan.vaults.len() || on_stick(plan, p).contains(&v) {
        return Err(Declined::NoSuch);
    }
    let mut after = plan.clone();
    if let Some(on) = after.places.get_mut(p) {
        on.push(v);
    }
    keep_key(plan, rules, after)
}

/// Vault `v` taken off stick `p`: back to the list where no other stick holds it.
pub(crate) fn take_off(
    plan: &mut Plan,
    rules: &Rules<'_>,
    p: usize,
    v: usize,
) -> Result<Edit, Declined> {
    check(plan, rules, Some(p))?;
    if !on_stick(plan, p).contains(&v) {
        return Err(Declined::NoSuch);
    }
    let mut after = plan.clone();
    if let Some(on) = after.places.get_mut(p) {
        on.retain(|&u| u != v);
    }
    after.joined.retain(|&(q, _, u)| !(q == p && u == v));
    keep_key(plan, rules, after)
}

/// Vault `v` moved from stick `from` to stick `to`: taken off the one and put on the other, both
/// or neither.
pub(crate) fn move_to(
    plan: &mut Plan,
    rules: &Rules<'_>,
    from: usize,
    to: usize,
    v: usize,
) -> Result<Edit, Declined> {
    let mut after = plan.clone();
    // The key is checked once, on the plan with both done: a move never leaves it nowhere.
    let free = Rules {
        made: false,
        ..*rules
    };
    take_off(&mut after, &free, from, v)?;
    put_on(&mut after, &free, to, v)?;
    keep_key(plan, rules, after)
}

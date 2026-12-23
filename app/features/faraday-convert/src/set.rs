//! The SLIP-39 set as Convert's source (`main`'s `convert/set.rs`): shares typed one at a time and
//! held by the session owner, and the three actions on them. The flow holds no share: it sees the
//! facts of the set (`Keys::slip39_set_facts`) and what the actions make.

use faraday_kernel::Public;
use faraday_keys::slip39_set::{RotateGroup, SetFacts, SetRefused};
use faraday_text::Text;

/// What can be done with the set held.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum SetAct {
    /// One more share of a group.
    Add,
    /// The share that was lost, again.
    Replace,
    /// A new set of the same secret.
    Rotate,
}

/// The flow's state for the set source. Nothing here is a secret.
#[derive(Public, PartialEq, Eq)]
pub struct SetState {
    /// The set's identifier when it was last held.
    pub identifier: u16,
    /// The action pressed.
    pub act: Option<SetAct>,
    /// The group a share is made for, 0-based.
    pub group: u8,
    /// The member number, 0-based (shown 1 to 16).
    pub member: u8,
    /// Per group, shares lost or exposed.
    pub lost: Vec<u8>,
    /// The typed shares pressed destroyed, as (group, member).
    pub destroyed: Vec<(u8, u8)>,
    /// Every other share held is destroyed.
    pub others: bool,
    /// Why nothing was made, for Result.
    pub refused: Option<Text>,
}

impl SetState {
    /// The state of a set just held, nothing pressed.
    pub(crate) fn fresh(identifier: u16) -> SetState {
        SetState {
            identifier,
            act: None,
            group: 0,
            member: 0,
            lost: Vec::new(),
            destroyed: Vec::new(),
            others: false,
            refused: None,
        }
    }

    /// The state of `act` pressed: the first group with a quorum and its first free member.
    pub(crate) fn acting(f: &SetFacts, act: SetAct) -> SetState {
        let group = quorum_groups(f).first().copied().unwrap_or(0);
        SetState {
            act: Some(act),
            group,
            member: free_member(f, group, 0, 1),
            lost: vec![0; usize::from(f.group_count)],
            ..SetState::fresh(f.identifier)
        }
    }
}

/// Whether `act` is offered for `f`; else how many more are needed (shares of one group, or
/// groups).
pub(crate) fn offered(f: &SetFacts, act: SetAct) -> Result<(), u8> {
    match act {
        SetAct::Add | SetAct::Replace => {
            if f.groups.iter().any(|g| g.quorum) {
                return Ok(());
            }
            let short = f
                .groups
                .iter()
                .map(|g| g.threshold.saturating_sub(g.members.len() as u8))
                .min();
            Err(short.unwrap_or(1))
        }
        SetAct::Rotate => {
            if f.recoverable {
                return Ok(());
            }
            let met = f.groups.iter().filter(|g| g.quorum).count() as u8;
            Err(f.group_threshold.saturating_sub(met))
        }
    }
}

/// The groups with a met quorum, 0-based.
pub(crate) fn quorum_groups(f: &SetFacts) -> Vec<u8> {
    f.groups
        .iter()
        .filter(|g| g.quorum)
        .map(|g| g.index)
        .collect()
}

/// The groups as the count of lost or exposed shares sees them.
pub(crate) fn rotate_groups(f: &SetFacts, lost: &[u8]) -> Vec<RotateGroup> {
    (0..f.group_count)
        .map(|g| RotateGroup {
            threshold: f.groups.iter().find(|x| x.index == g).map(|x| x.threshold),
            lost_or_exposed: lost.get(usize::from(g)).copied().unwrap_or(0),
        })
        .collect()
}

/// Whether every typed share and every other share is pressed destroyed.
pub(crate) fn all_destroyed(f: &SetFacts, s: &SetState) -> bool {
    s.others
        && f.groups.iter().all(|g| {
            g.members
                .iter()
                .all(|&m| s.destroyed.contains(&(g.index, m)))
        })
}

/// Whether Rotate may make: the set is not in other hands by the count lost, and every share
/// is destroyed.
pub(crate) fn rotate_ready(f: &SetFacts, s: &SetState) -> bool {
    let count =
        faraday_keys::slip39_set::rotate_count(f.group_threshold, &rotate_groups(f, &s.lost));
    !count.may_be_in_other_hands && all_destroyed(f, s)
}

/// The first member number not typed in `group`, from `from` on and round.
pub(crate) fn free_member(f: &SetFacts, group: u8, from: u8, step: i8) -> u8 {
    let typed: &[u8] = f
        .groups
        .iter()
        .find(|g| g.index == group)
        .map_or(&[], |g| &g.members);
    let mut m = from;
    for _ in 0..16 {
        if !typed.contains(&m) {
            return m;
        }
        m = (m + 16).wrapping_add_signed(step) % 16;
    }
    from
}

/// What a refusal of the keys says, as `main` worded it.
pub(crate) fn refused_text(r: &SetRefused) -> Text {
    let s = &faraday_strings::EN;
    match r {
        SetRefused::SelfTest => Text::of(s.vault_load_after_selftest),
        SetRefused::Stick(noun) => Text::fill(s.stick_keys_keys_load, &[noun]),
        SetRefused::Practice => Text::of(s.practice_refused),
        SetRefused::Sample => Text::of(s.published_sample_line),
        SetRefused::Share(e) => faraday_strings::bip::slip39_error(e),
        SetRefused::NotGiven => Text::of(s.convert_not_given),
        SetRefused::NoRandomness => Text::of(s.no_randomness),
        SetRefused::SameIdentifier | SetRefused::NotSameSet => Text::of(s.convert_not_same_set),
    }
}

/// Costs a PBKDF2 and a derivation for each Seed XOR part (a part is a BIP-39 phrase; its
/// fingerprint is taken with no passphrase, the part not being the key). The public facts of
/// `parts`, the whole set `target` made (`main`'s `set::facts_of`; `docs/VAULT.md` §7), for the
/// session owner's `RecordSet`: no part or share is kept. `None` for another target, or parts
/// Convert's set cannot be (a part that does not parse, a group with no share, a count the
/// layout cannot hold). The parts are Convert's own, so they are taken to be one set: the
/// identifier and counts are read from the first share.
pub fn facts_of<S: AsRef<str>>(
    c: &faraday_crypto::work::Compute,
    target: crate::Target,
    parts: &[S],
) -> Option<faraday_kernel::session::SetMade> {
    use faraday_kernel::session::SetMade;
    use faraday_vault::{slip39 as v39, xor as vxor};
    match target {
        crate::Target::SeedXor => {
            let fps = parts
                .iter()
                .map(|p| {
                    faraday_keys::identity::fingerprint_of_words(c, p.as_ref(), "")
                        .ok()
                        .map(|fp| fp.0)
                })
                .collect::<Option<Vec<[u8; 4]>>>()?;
            Some(SetMade::Xor(vxor::XorFacts { parts: fps }))
        }
        crate::Target::SlipSet => {
            // Each share is dropped as soon as its header is read.
            let heads = parts
                .iter()
                .map(|p| {
                    faraday_bip::slip39::Share::parse(p.as_ref())
                        .ok()
                        .map(|sh| {
                            (
                                sh.identifier(),
                                sh.iteration_exponent(),
                                sh.group_threshold(),
                                sh.group_count(),
                                sh.group_index(),
                                sh.member_index(),
                                sh.member_threshold(),
                                sh.fingerprint(),
                            )
                        })
                })
                .collect::<Option<Vec<_>>>()?;
            let first = heads.first()?;
            let mut groups: Vec<v39::Group> = Vec::new();
            let mut prints: Vec<(u8, u8, [u8; 4])> = Vec::new();
            for g in 0..first.3 {
                let of_group: Vec<_> = heads.iter().filter(|h| h.4 == g).collect();
                let made = of_group.iter().fold(0u16, |m, h| {
                    m | 1u16.checked_shl(u32::from(h.5)).unwrap_or(0)
                });
                prints.extend(of_group.iter().map(|h| (g, h.5, h.7)));
                groups.push(v39::Group {
                    threshold: of_group.first()?.6,
                    count: u8::try_from(of_group.len()).ok()?,
                    made,
                });
            }
            Some(SetMade::Slip39(v39::Slip39Facts {
                identifier: first.0,
                exponent: first.1,
                threshold: first.2,
                groups,
                prints: {
                    prints.sort_unstable();
                    prints.into_iter().map(|(_, _, p)| p).collect()
                },
            }))
        }
        _ => None,
    }
}

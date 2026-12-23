//! The split seeds among the Inbox's files: which SLIP-39 shares and codex32 strings are of one
//! set, which of them make its seed, and what is said of a set that makes none.
//!
//! What a person holds is a set of distinct shares, however each is written and however many
//! copies there are. A set is offered with exactly the shares its recovery takes, and only where
//! nothing held speaks against it: SLIP-39 shares by their digest, which also tells apart two
//! splits of one seed that kept one identifier; codex32 strings, which have no digest, by every
//! spare string of the set. Nothing here keeps a share past the call.

use faraday_bip::codex32::Codex32;
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::slip39::{self, Ems, Share};
use faraday_crypto::work::Compute;
use faraday_kernel::FileId;
use faraday_kernel::session::{FileKind, FileView};
use faraday_keys::identity::{Material, fingerprint, fingerprint_of_seed};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;

use crate::together::Together;

/// The most choices of shares tried for the SLIP-39 shares of one header, and the most choices of
/// whole groups: shares of one set are right at the first, and the shares of two splits mixed take
/// a few. Past it no more are looked for, what was found whole is offered, and the line says so.
const CHOICES_TRIED: usize = 1024;

/// The distinct shares of one set, each with the files that hold it: the first is the one used,
/// the others are copies.
struct Held<S> {
    shares: Vec<S>,
    files: Vec<Vec<FileId>>,
}

/// A set that makes its seed: the places of the shares its recovery takes, and of the others
/// that are of it.
struct Whole {
    fingerprint: Fingerprint,
    used: Vec<usize>,
    spare: Vec<usize>,
}

/// `share`, held in `file`, put with the shares of its own set, or as one more copy of a share
/// already there.
fn put<S>(
    sets: &mut Vec<Held<S>>,
    share: S,
    file: FileId,
    one_set: impl Fn(&S, &S) -> bool,
    same: impl Fn(&S, &S) -> bool,
) {
    let of = sets
        .iter_mut()
        .find(|set| set.shares.first().is_some_and(|s| one_set(s, &share)));
    match of {
        None => sets.push(Held {
            shares: vec![share],
            files: vec![vec![file]],
        }),
        Some(set) => match set.shares.iter().position(|s| same(s, &share)) {
            Some(at) => set.files[at].push(file),
            None => {
                set.shares.push(share);
                set.files.push(vec![file]);
            }
        },
    }
}

/// Whether two shares state one set: everything a header says of the set as a whole.
fn one_slip(a: &Share, b: &Share) -> bool {
    let header = |s: &Share| {
        (
            s.identifier(),
            s.is_extendable(),
            s.iteration_exponent(),
            s.group_threshold(),
            s.group_count(),
            s.secret_len(),
        )
    };
    header(a) == header(b)
}

/// Whether two strings state one set. A secret that was never split (threshold 0) is a whole seed
/// by itself, so another is another seed.
fn one_codex(a: &Codex32, b: &Codex32) -> bool {
    let header = |s: &Codex32| (s.identifier(), s.threshold(), s.encode().as_str().len());
    header(a) == header(b) && (a.threshold() > 0 || same_string(a, b))
}

fn same_string(a: &Codex32, b: &Codex32) -> bool {
    a.encode().as_str() == b.encode().as_str()
}

/// Costs a SLIP-39 stretch for each set of shares that is whole, and a master key for each codex32
/// set. The split seeds of the Inbox's files `files`: each whole set a way to its seed, with its
/// copies and spare shares beside it, and a line for shares that make none.
pub(crate) fn split_seeds(c: &Compute, files: &[(&FileView, &Bytes)], out: &mut Together) {
    let mut slip: Vec<Held<Share>> = Vec::new();
    let mut codex: Vec<Held<Codex32>> = Vec::new();
    for (view, bytes) in files.iter().filter(|(v, _)| v.kind == FileKind::SeedPart) {
        let Ok(text) = core::str::from_utf8(bytes.expose()) else {
            continue;
        };
        match faraday_intake::part_of(text) {
            Some(faraday_intake::Part::Slip39(s)) => {
                put(&mut slip, s, view.id, one_slip, |a, b| {
                    a.indices() == b.indices()
                })
            }
            Some(faraday_intake::Part::Codex32(p)) => {
                put(&mut codex, p, view.id, one_codex, same_string);
            }
            None => {}
        }
    }
    for set in &slip {
        let (whole, line) = slip_sets(c, &set.shares);
        list(out, set, whole, EN.inbox_slip_39_seed);
        out.waiting.extend(line);
    }
    for set in &mut codex {
        match codex_set(c, set) {
            Ok(whole) => list(out, set, vec![whole], EN.inbox_codex32_seed),
            Err(line) => out.waiting.push(line),
        }
    }
}

/// Each whole set of `held` is a way to its seed: the first file of each share it uses, and
/// beside it their copies and the files of its spare shares.
fn list<S>(out: &mut Together, held: &Held<S>, whole: Vec<Whole>, label: &str) {
    for set in whole {
        let copies = set.used.iter().flat_map(|i| held.files[*i].iter().skip(1));
        let spare = set.spare.iter().flat_map(|i| held.files[*i].iter());
        out.add(
            set.fingerprint,
            Text::of(label),
            set.used.iter().map(|i| held.files[*i][0]).collect(),
            copies.chain(spare).copied().collect(),
        );
    }
}

fn counted(line: &str, counts: &[usize]) -> Text {
    let counts: Vec<_> = counts.iter().map(|n| Text::num(*n as u64)).collect();
    let counts: Vec<&str> = counts.iter().map(|n| &**n).collect();
    Text::fill(line, &counts)
}

// ---- codex32 ----

/// Costs a recovery for each string past the threshold, and a master key. The one seed the strings
/// of a set make, once every string held gives the same. Else the line that says why not. Two
/// strings at one place are of two sets, and nothing tells which is right.
fn codex_set(c: &Compute, held: &mut Held<Codex32>) -> Result<Whole, Text> {
    let strings = held.shares.len();
    let need = held
        .shares
        .first()
        .map_or(0, |s| usize::from(s.threshold()));
    let mut places: Vec<u8> = held.shares.iter().map(Codex32::share_index).collect();
    places.sort_unstable();
    places.dedup();
    let secret = held.shares.iter().position(Codex32::is_secret);
    if secret.is_none() && places.len() < need {
        return Err(counted(
            EN.inbox_codex32_shares_inline,
            &[places.len(), need],
        ));
    }
    let apart = || counted(EN.inbox_codex32_apart, &[strings]);
    if places.len() < strings {
        return Err(apart());
    }
    // The shares first, then the secret where it is held.
    if let Some(at) = secret {
        held.shares[at..].rotate_left(1);
        held.files[at..].rotate_left(1);
    }
    let shares = strings - usize::from(secret.is_some());
    // As many shares as the set needs, or the secret with the few there are.
    let used = if shares < need.max(1) { strings } else { need };
    let read = |of: &[Codex32]| faraday_keys::codex32_seed(of).map_err(|_| apart());
    let seed = read(&held.shares[..used])?;
    for spare in used..strings {
        // In the place of one of the set's, a share of the set gives the same seed and any other
        // share another: the two sets of shares would agree at as many places as fix them.
        let same = if spare < shares {
            held.shares.swap(0, spare);
            let made = read(&held.shares[..used]);
            held.shares.swap(0, spare);
            made
        } else {
            read(&held.shares[spare..])
        };
        if *same? != *seed {
            return Err(apart());
        }
    }
    Ok(Whole {
        fingerprint: fingerprint_of_seed(c, &seed).ok_or_else(apart)?,
        used: (0..used).collect(),
        spare: (used..strings).collect(),
    })
}

// ---- SLIP-39 ----

/// As many shares of one group as it needs, whose digest holds, and the others of that split.
struct Group {
    index: u8,
    used: Vec<usize>,
    spare: Vec<usize>,
    /// Its shares have a digest: it needs more than one of them.
    told: bool,
}

impl Group {
    fn all(&self) -> impl Iterator<Item = usize> + '_ {
        self.used.iter().chain(&self.spare).copied()
    }
}

/// Copies of the shares at `at`, wiped as they drop.
fn taken(held: &[Share], at: &[usize]) -> Vec<Share> {
    at.iter().map(|i| held[*i].duplicate()).collect()
}

/// The encrypted seed the groups at `at` make, where their digests hold.
fn makes(held: &[Share], groups: &[Group], at: &[usize]) -> Option<Ems> {
    let used: Vec<usize> = at.iter().flat_map(|g| groups[*g].used.clone()).collect();
    slip39::recover_ems(&taken(held, &used)).ok()
}

fn same_ems(a: &Ems, b: &Ems) -> bool {
    a.ciphertext().expose().as_bytes() == b.ciphertext().expose().as_bytes()
}

/// The first `need` of `from`, in the order of their `place`, no two at one, that `holds` takes.
/// Each choice asked of `holds` is one of `tries`; `None` once they are spent. A choice is begun
/// only where enough places are left to end it, so the tries bound the whole search.
pub(crate) fn choose(
    from: &[usize],
    need: usize,
    place: &impl Fn(usize) -> u8,
    holds: &mut impl FnMut(&[usize]) -> bool,
    tries: &mut usize,
) -> Option<Vec<usize>> {
    fn more(
        chosen: &mut Vec<usize>,
        (from, need): (&[usize], usize),
        place: &impl Fn(usize) -> u8,
        holds: &mut impl FnMut(&[usize]) -> bool,
        tries: &mut usize,
    ) -> bool {
        if chosen.len() == need {
            let left = tries.checked_sub(1);
            *tries = left.unwrap_or(0);
            return left.is_some() && holds(chosen);
        }
        let taken = chosen.last().map(|c| place(*c));
        for (n, at) in from.iter().enumerate() {
            if Some(place(*at)) == taken {
                continue;
            }
            let mut places: Vec<u8> = from[n..].iter().map(|i| place(*i)).collect();
            places.dedup();
            if *tries == 0 || places.len() < need - chosen.len() {
                return false;
            }
            chosen.push(*at);
            if more(chosen, (&from[n + 1..], need), place, holds, tries) {
                return true;
            }
            chosen.pop();
        }
        false
    }
    let mut chosen = Vec::new();
    more(&mut chosen, (from, need), place, holds, tries).then_some(chosen)
}

/// Whether the shares at `at`, as many as their group needs, have a digest that holds. The one
/// share of a group that needs one has none; nor can a group that needs all sixteen be asked
/// before its set is, which reads it.
fn digest_holds(held: &[Share], at: &[usize]) -> bool {
    let shares = taken(held, at);
    let free = (0..slip39::MAX_COUNT as u8).find(|i| shares.iter().all(|s| s.member_index() != *i));
    shares.len() == 1 || free.is_none_or(|i| slip39::derive_member(&shares, i).is_ok())
}

/// Takes out of `left` each group its shares make whole. Two splits of one seed may state the same
/// group: each is a group of its own.
fn groups_of(held: &[Share], left: &mut Vec<usize>, tries: &mut usize) -> Vec<Group> {
    let kind = |i: usize| {
        let s = &held[i];
        (s.group_index(), s.member_threshold())
    };
    let mut kinds: Vec<(u8, u8)> = left.iter().map(|i| kind(*i)).collect();
    kinds.sort_unstable();
    kinds.dedup();
    let mut groups = Vec::new();
    for (index, need) in kinds {
        loop {
            let mut from: Vec<usize> = left
                .iter()
                .copied()
                .filter(|i| kind(*i) == (index, need))
                .collect();
            // By place, so that a wrong choice is left at its first wrong share.
            from.sort_by_key(|i| held[*i].member_index());
            let place = |i: usize| held[i].member_index();
            let mut holds = |at: &[usize]| digest_holds(held, at);
            let Some(used) = choose(&from, usize::from(need), &place, &mut holds, tries) else {
                break;
            };
            let quorum = taken(held, &used);
            let spare: Vec<usize> = from
                .into_iter()
                .filter(|i| !used.contains(i))
                .filter(|i| {
                    let s = &held[*i];
                    slip39::derive_member(&quorum, s.member_index())
                        .is_ok_and(|made| made.indices() == s.indices())
                })
                .collect();
            left.retain(|i| !used.contains(i) && !spare.contains(i));
            groups.push(Group {
                index,
                used,
                spare,
                told: need > 1,
            });
        }
    }
    groups
}

/// Costs a SLIP-39 stretch for each whole set. The sets the shares of one header make, and a line
/// for the shares left over that make none.
fn slip_sets(c: &Compute, held: &[Share]) -> (Vec<Whole>, Option<Text>) {
    let need = held.first().map_or(1, |s| usize::from(s.group_threshold()));
    let mut tries = CHOICES_TRIED;
    let mut left: Vec<usize> = (0..held.len()).collect();
    let mut groups = groups_of(held, &mut left, &mut tries);
    // Joining the groups found has tries of its own.
    let mut joins = CHOICES_TRIED;
    let mut sets: Vec<Whole> = Vec::new();
    // The shares that are each a whole set by itself, where another whole group says another seed.
    let mut alone: Vec<Group> = Vec::new();
    // The groups the sets found have a whole one of.
    let mut read: Vec<u8> = Vec::new();
    let mut seeds: Vec<(Ems, Fingerprint)> = Vec::new();
    loop {
        let all: Vec<usize> = (0..groups.len()).collect();
        let place = |g: usize| groups[g].index;
        let mut holds = |at: &[usize]| makes(held, &groups, at).is_some();
        let Some(chosen) = choose(&all, need, &place, &mut holds, &mut joins) else {
            break;
        };
        let Some(ems) = makes(held, &groups, &chosen) else {
            break;
        };
        // Another whole group is of this set if the set reads the same with it in the place of
        // one of the groups chosen. Where one group is a set, a digest of the same group again
        // is another split of the seed, whole by itself.
        let of_it = |g: usize| {
            let mut other = chosen.clone();
            let place = chosen
                .iter()
                .position(|i| groups[*i].index == groups[g].index);
            other[place.unwrap_or(0)] = g;
            (need > 1 || place.is_none() || !groups[g].told)
                && makes(held, &groups, &other).is_some_and(|e| same_ems(&e, &ems))
        };
        let set: Vec<usize> = all
            .iter()
            .copied()
            .filter(|g| chosen.contains(g) || of_it(*g))
            .collect();
        // A share that is a whole set by itself has no digest: it is a seed only while no other
        // whole group says another.
        let told = need > 1 || set.iter().any(|g| groups[*g].told);
        if !told && (set.len() < groups.len() || !sets.is_empty()) {
            // Nothing here tells which is right; those a digest speaks for are still found, and
            // say which of these are of their seed.
            let (told, untold) = groups.into_iter().partition(|g| g.told);
            groups = told;
            alone.extend::<Vec<Group>>(untold);
            continue;
        }
        let mut used: Vec<usize> = chosen
            .iter()
            .flat_map(|g| groups[*g].used.clone())
            .collect();
        used.sort_unstable();
        // Another split of the seed just read has its fingerprint: no second stretch.
        let known = seeds.iter().find(|(e, _)| same_ems(e, &ems));
        let made = known.map(|(_, fp)| *fp).or_else(|| {
            let shares = taken(held, &used);
            fingerprint(c, Material::Slip39(&shares), "", Network::Mainnet)
        });
        let Some(fingerprint) = made else {
            break;
        };
        seeds.push((ems, fingerprint));
        let spare = set
            .iter()
            .flat_map(|g| groups[*g].all())
            .filter(|i| !used.contains(i))
            .collect();
        read.extend(set.iter().map(|g| groups[*g].index));
        let mut at = 0;
        groups.retain(|_| {
            at += 1;
            !set.contains(&(at - 1))
        });
        sets.push(Whole {
            fingerprint,
            used,
            spare,
        });
    }
    // A group with too few shares to read, which the set found did without: nothing says it is of
    // another set.
    if let Some(first) = sets.first_mut() {
        let (other, unread) = left
            .into_iter()
            .partition(|i| read.contains(&held[*i].group_index()));
        left = other;
        first.spare.extend::<Vec<usize>>(unread);
    }
    // A share alone that gives the seed of a set found is another way to it.
    for group in alone {
        let ems = slip39::recover_ems(&taken(held, &group.used)).ok();
        let of = ems.and_then(|ems| seeds.iter().find(|(e, _)| same_ems(e, &ems)));
        match of {
            Some((_, fingerprint)) => sets.push(Whole {
                fingerprint: *fingerprint,
                used: group.used,
                spare: group.spare,
            }),
            None => left.extend(group.all()),
        }
    }
    left.extend(groups.iter().flat_map(Group::all));
    let line = (!left.is_empty()).then(|| {
        if tries == 0 || joins == 0 {
            counted(EN.inbox_slip_39_untried, &[left.len()])
        } else {
            short(held, &left, &groups, need)
        }
    });
    (sets, line)
}

/// What is said of the shares at `left`, which make no seed: how many of how many the group
/// nearest to whole has, or of a set that needs several groups how many it has; and where they are
/// enough by number, that they do not make one.
fn short(held: &[Share], left: &[usize], groups: &[Group], need: usize) -> Text {
    if need > 1 {
        let mut whole: Vec<u8> = groups.iter().map(|g| g.index).collect();
        whole.sort_unstable();
        whole.dedup();
        if whole.len() < need {
            return counted(EN.inbox_slip_39_groups, &[whole.len(), need]);
        }
    } else {
        let nearest = left
            .iter()
            .map(|i| {
                let of = &held[*i];
                let mut places: Vec<u8> = left
                    .iter()
                    .map(|i| &held[*i])
                    .filter(|s| {
                        (s.group_index(), s.member_threshold())
                            == (of.group_index(), of.member_threshold())
                    })
                    .map(Share::member_index)
                    .collect();
                places.sort_unstable();
                places.dedup();
                (places.len(), usize::from(of.member_threshold()))
            })
            .min_by_key(|(have, need)| need.saturating_sub(*have));
        if let Some((have, need)) = nearest.filter(|(have, need)| have < need) {
            return counted(EN.inbox_slip_39_shares, &[have, need]);
        }
    }
    counted(EN.inbox_slip_39_apart, &[left.len()])
}

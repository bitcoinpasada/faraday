//! The plan: where a key will be kept, as places, the vaults each keeps and the sticks they name.

use faraday_kernel::Public;
use faraday_plan::{At, Spot, stick_vault, sticks_at};
use faraday_text::{Text, text};

/// What a stick is for.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Target {
    /// The stick for all the vaults a place keeps: where a place keeps one vault, or where the
    /// person chose **One stick for both**.
    Place(usize),
    /// The stick of one vault of a place that keeps several, each on a stick of its own.
    PlaceVault(usize, usize),
    /// The stick of files (a wallet's seed files).
    Files,
    /// The stick of files a place keeps, named after step 2 and written at step 6 in its place's
    /// turn, as the stick of files is.
    PlaceFiles(usize),
    /// A further stick at place `p` like an earlier one there: another stick of vault `v`
    /// (`Some(v)`), or another stick of files (`None`), the `n`th of its kind there counting from 0
    /// (so `n` is at least 1; the first is [`Target::PlaceVault`] or [`Target::PlaceFiles`]).
    Another(usize, Option<usize>, usize),
    /// The stick of public files.
    Public,
}

impl Target {
    /// Its code in the kept state.
    pub(crate) fn code(self) -> Text {
        match self {
            Target::Place(p) => text!("p{p}"),
            Target::PlaceVault(p, v) => text!("q{p}.{v}"),
            Target::Files => Text::of("f"),
            Target::Public => Text::of("u"),
            Target::PlaceFiles(p) => text!("r{p}"),
            Target::Another(p, Some(v), n) => text!("a{p}.{v}.{n}"),
            Target::Another(p, None, n) => text!("a{p}.-.{n}"),
        }
    }

    /// The target a kept code names; a malformed code is none, and so is a further stick numbered
    /// 0 (the first of its kind is not "another").
    pub(crate) fn from_code(s: &str) -> Option<Target> {
        match s {
            "f" => Some(Target::Files),
            "u" => Some(Target::Public),
            _ => {
                if let Some(rest) = s.strip_prefix('a') {
                    let mut it = rest.split('.');
                    let (p, v, n) = (it.next()?, it.next()?, it.next()?);
                    if it.next().is_some() {
                        return None;
                    }
                    let v = match v {
                        "-" => None,
                        v => Some(v.parse().ok()?),
                    };
                    let n: usize = n.parse().ok()?;
                    return (n >= 1).then_some(Target::Another(p.parse().ok()?, v, n));
                }
                if let Some(rest) = s.strip_prefix('r') {
                    return rest.parse().ok().map(Target::PlaceFiles);
                }
                if let Some(rest) = s.strip_prefix('q') {
                    let (p, v) = rest.split_once('.')?;
                    return Some(Target::PlaceVault(p.parse().ok()?, v.parse().ok()?));
                }
                s.strip_prefix('p')?.parse().ok().map(Target::Place)
            }
        }
    }

    /// The place whose stick of files it is.
    pub fn files_place(self) -> Option<usize> {
        match self {
            Target::PlaceFiles(p) | Target::Another(p, None, _) => Some(p),
            _ => None,
        }
    }

    /// The place whose stick it is: a vault's stick there. A place's stick of files is
    /// [`Target::files_place`].
    pub fn place(self) -> Option<usize> {
        match self {
            Target::Place(p) | Target::PlaceVault(p, _) | Target::Another(p, Some(_), _) => Some(p),
            _ => None,
        }
    }

    /// Whether it is a stick that carries a vault at a place. The stick of files and the stick of
    /// public files never are.
    pub fn vault_stick(self) -> bool {
        self.place().is_some()
    }

    /// Sort key: places and their vaults in order, each vault's sticks there in order, the place's
    /// sticks of files after them, then the extras.
    pub(crate) fn key(self) -> (u8, usize, usize, usize) {
        match self {
            Target::Place(p) => (0, p, 0, 0),
            Target::PlaceVault(p, v) => (0, p, v.saturating_add(1), 0),
            Target::Another(p, Some(v), n) => (0, p, v.saturating_add(1), n),
            Target::PlaceFiles(p) => (0, p, usize::MAX, 0),
            Target::Another(p, None, n) => (0, p, usize::MAX, n),
            Target::Files => (1, 0, 0, 0),
            Target::Public => (2, 0, 0, 0),
        }
    }

    /// The stick after place `p` is taken out: the places after it move up; none for a stick of
    /// place `p` itself, which goes with it.
    pub(crate) fn after_removing(self, p: usize) -> Option<Target> {
        let up = |q: usize| q - usize::from(q > p);
        if self.place() == Some(p) || self.files_place() == Some(p) {
            return None;
        }
        Some(match self {
            Target::Place(q) => Target::Place(up(q)),
            Target::PlaceVault(q, v) => Target::PlaceVault(up(q), v),
            Target::PlaceFiles(q) => Target::PlaceFiles(up(q)),
            Target::Another(q, v, n) => Target::Another(up(q), v, n),
            t @ (Target::Files | Target::Public) => t,
        })
    }
}

/// A vault of the plan.
#[derive(Public, Default, PartialEq, Eq)]
pub struct VaultPlan {
    /// The plan gives it as a vault that exists already, not a new one.
    pub existing: bool,
    /// Its file in Files once chosen (existing) or made (new).
    pub file: Option<Text>,
    /// Its salt, once it has one: set when the vault has opened, to the identifier the vault
    /// owner reads of it (its root group's UUID).
    pub salt: Option<[u8; 32]>,
    /// Its length.
    pub len: usize,
    /// The place and the stick's file the existing vault was chosen from.
    pub from: Option<(usize, Text)>,
    /// A known vault's file in Files, named by the person and not proved yet.
    pub trying: Option<Text>,
}

impl VaultPlan {
    /// A file is chosen or the vault is known; "nothing chosen" is the other state.
    pub fn found(&self) -> bool {
        self.salt.is_some() || self.file.is_some()
    }
}

/// Which stick carries a plan's public files.
#[derive(Public, Copy, Default, PartialEq, Eq)]
pub enum PublicOn {
    /// The stick of the place `public_at` names.
    #[default]
    Place,
    /// The stick of files.
    Files,
    /// A stick of public files of its own.
    Own,
}

/// Where the key will be kept: the places, each with the vaults whose stick it keeps (none: no
/// stick there), and the vaults.
#[derive(Public, Default, PartialEq, Eq)]
pub struct Plan {
    /// Each place's vaults, by index into `vaults`.
    pub places: Vec<Vec<usize>>,
    /// The vaults.
    pub vaults: Vec<VaultPlan>,
    /// The places that keep several vaults on one stick (**One stick for both**). A place not
    /// listed keeps each vault on a stick of its own.
    pub together: Vec<usize>,
    /// Vaults a stick carries beside its first vault, as `(place, stick, vault)`, the stick being
    /// its place of `places[place]`. `places` lists the stick's first vault only.
    pub joined: Vec<(usize, usize, usize)>,
    /// The place whose stick carries the key's public files.
    pub public_at: usize,
    /// The plan names a stick of files: a wallet's seed files, or the wallet kept as files.
    pub files: bool,
    /// The plan names a stick of public files of its own.
    pub public: bool,
    /// The places that keep a stick of files of their own.
    pub place_files: Vec<usize>,
    /// Which stick carries the public files.
    pub public_on: PublicOn,
    /// The stick of place `public_at` that carries the public files, where the plan names one: a
    /// wallet's stick there that keeps no secret file. None: the place's first stick.
    pub public_stick: Option<Target>,
}

/// What [`Plan::tidy`] did, for what refers to a vault by its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tidied {
    /// The vaults dropped, by their old number.
    pub dropped: Vec<usize>,
    /// The vaults kept, by their old number, in their new order.
    pub kept: Vec<usize>,
}

impl Tidied {
    /// Vault `v`'s new number; none for a vault dropped (or one the plan never had).
    pub fn renumbered(&self, v: usize) -> Option<usize> {
        self.kept.iter().position(|&u| u == v)
    }
}

impl Plan {
    /// The default of a key that cannot be made again: one new vault at two places.
    pub fn key_default() -> Plan {
        Plan {
            places: vec![vec![0], vec![0]],
            vaults: vec![VaultPlan::default()],
            ..Plan::default()
        }
    }

    /// The sticks the plan names besides its places', in order.
    pub fn extra_targets(&self) -> Vec<Target> {
        // A place named twice keeps two sticks of files.
        let mut out: Vec<Target> = Vec::new();
        for (k, &p) in self.place_files.iter().enumerate() {
            if p >= self.places.len() {
                continue;
            }
            let n = self.place_files.iter().take(k).filter(|&&q| q == p).count();
            out.push(if n == 0 {
                Target::PlaceFiles(p)
            } else {
                Target::Another(p, None, n)
            });
        }
        if self.files {
            out.push(Target::Files);
        }
        if self.public {
            out.push(Target::Public);
        }
        out
    }

    /// Whether the place keeps everything on one stick: it keeps one vault, or the person chose one
    /// stick for both.
    pub fn one_stick(&self, p: usize) -> bool {
        self.places.get(p).is_some_and(|vs| vs.len() <= 1) || self.together.contains(&p)
    }

    /// The sticks the plan names for its places, in order.
    pub fn place_targets(&self) -> Vec<Target> {
        let mut out = Vec::new();
        for p in self.stick_places() {
            if self.one_stick(p) {
                out.push(Target::Place(p));
            } else if let Some(vs) = self.places.get(p) {
                // A vault named twice at a place is kept there on two sticks.
                for (k, &v) in vs.iter().enumerate() {
                    let n = vs.iter().take(k).filter(|&&u| u == v).count();
                    out.push(if n == 0 {
                        Target::PlaceVault(p, v)
                    } else {
                        Target::Another(p, Some(v), n)
                    });
                }
            }
        }
        out
    }

    /// The places that keep a stick.
    pub fn stick_places(&self) -> Vec<usize> {
        self.places
            .iter()
            .enumerate()
            .filter(|(_, vs)| !vs.is_empty())
            .map(|(p, _)| p)
            .collect()
    }

    /// The places that keep vault `v`.
    pub fn places_of(&self, v: usize) -> Vec<usize> {
        (0..self.places.len())
            .filter(|&p| {
                self.places.get(p).is_some_and(|vs| vs.contains(&v))
                    || self.joined.iter().any(|&(q, _, u)| q == p && u == v)
            })
            .collect()
    }

    /// The vaults some place keeps, in order. A place naming a vault the plan does not have names
    /// nothing.
    pub fn used_vaults(&self) -> Vec<usize> {
        (0..self.vaults.len())
            .filter(|&v| {
                self.places.iter().any(|p| p.contains(&v)) || self.joined.iter().any(|j| j.2 == v)
            })
            .collect()
    }

    /// Drops the vaults no place keeps and renumbers the rest. A place naming a vault the plan does
    /// not have is sent to the first vault, as `main` does.
    pub(crate) fn tidy(&mut self) -> Tidied {
        let used = self.used_vaults();
        let dropped: Vec<usize> = (0..self.vaults.len())
            .filter(|v| !used.contains(v))
            .collect();
        let done = Tidied {
            dropped,
            kept: used,
        };
        if done.dropped.is_empty() {
            return done;
        }
        for p in &mut self.places {
            *p = p.iter().map(|&v| done.renumbered(v).unwrap_or(0)).collect();
        }
        self.joined = self
            .joined
            .iter()
            .map(|&(p, s, v)| (p, s, done.renumbered(v).unwrap_or(0)))
            .collect();
        self.vaults = done
            .kept
            .iter()
            .filter_map(|&u| self.vaults.get(u).cloned())
            .collect();
        done
    }

    /// The vaults the `k`th vault stick of place `p` (the `k`th of `places[p]`) carries, in order:
    /// its first vault, then the vaults joined to it.
    pub fn stick_vaults(&self, p: usize, k: usize) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .places
            .get(p)
            .and_then(|vs| vs.get(k))
            .copied()
            .into_iter()
            .collect();
        out.extend(
            self.joined
                .iter()
                .filter(|&&(q, s, _)| q == p && s == k)
                .map(|&(_, _, v)| v),
        );
        out
    }

    /// The vaults of the `n`th (from 0) vault stick of place `p` whose first vault is `v`; `v`
    /// alone where the plan has no such stick.
    pub fn nth_stick_vaults(&self, p: usize, v: usize, n: usize) -> Vec<usize> {
        let vs = self.places.get(p).map_or(&[][..], Vec::as_slice);
        let k = vs.iter().enumerate().filter(|&(_, &u)| u == v).nth(n);
        k.map_or_else(|| vec![v], |(k, _)| self.stick_vaults(p, k))
    }

    /// Place `p` drops the sticks whose first vault is `v`, or keeps one more; false where it
    /// would keep none, and for a place the plan does not have. The vaults joined to a stick that
    /// stays go with it.
    pub(crate) fn toggle_place_vault(&mut self, p: usize, v: usize) -> bool {
        let Some(old) = self.places.get(p) else {
            return false;
        };
        let mut now = old.clone();
        if now.contains(&v) {
            if now.len() < 2 {
                return false;
            }
            now.retain(|&x| x != v);
        } else {
            now.push(v);
        }
        let old = old.clone();
        let mut used = vec![false; now.len()];
        // Each old stick is matched to the first unmatched new stick with its first vault; the
        // ones left over are gone.
        let moved: Vec<Option<usize>> = old
            .iter()
            .map(|&v| {
                let k = (0..now.len()).find(|&k| !used[k] && now[k] == v)?;
                used[k] = true;
                Some(k)
            })
            .collect();
        self.joined = std::mem::take(&mut self.joined)
            .into_iter()
            .filter_map(|(q, s, v)| {
                if q != p {
                    return Some((q, s, v));
                }
                moved.get(s).copied().flatten().map(|k| (q, k, v))
            })
            .collect();
        if let Some(slot) = self.places.get_mut(p) {
            *slot = now;
        }
        true
    }

    /// The plan with place `p` taken out: the places after it move up. False, and nothing
    /// changed, for a place the plan does not have.
    pub(crate) fn remove_place(&mut self, p: usize) -> bool {
        if p >= self.places.len() {
            return false;
        }
        self.places.remove(p);
        self.together.retain(|&q| q != p);
        self.joined.retain(|j| j.0 != p);
        self.place_files.retain(|&q| q != p);
        let up = |q: &mut usize| *q -= usize::from(*q > p);
        self.together.iter_mut().for_each(up);
        self.place_files.iter_mut().for_each(up);
        self.joined.iter_mut().for_each(|j| up(&mut j.0));
        true
    }
}

/// The flow's stick for stick `s` at place `p` of a wallet's map `sticks`: the place's only stick
/// with a vault, [`Target::Place`]; else its vault's first stick there, [`Target::PlaceVault`], and
/// a later one [`Target::Another`]; a stick with no vault, the place's first stick of files
/// [`Target::PlaceFiles`] and a later one [`Target::Another`]. None for a stick index past the
/// place's sticks.
pub fn stick_target(sticks: &[Spot], p: usize, s: usize) -> Option<Target> {
    let n = sticks_at(sticks, p);
    if s >= n {
        return None;
    }
    let vault = stick_vault(sticks, p, s);
    let before = (0..s)
        .filter(|&k| stick_vault(sticks, p, k) == vault)
        .count();
    // A place whose one vault stick carries several vaults is still the place's one stick.
    Some(match vault {
        Some(v) => {
            let vault_sticks = (0..n)
                .filter(|&k| stick_vault(sticks, p, k).is_some())
                .count();
            if vault_sticks <= 1 {
                Target::Place(p)
            } else if before == 0 {
                Target::PlaceVault(p, v)
            } else {
                Target::Another(p, Some(v), before)
            }
        }
        None if before == 0 => Target::PlaceFiles(p),
        None => Target::Another(p, None, before),
    })
}

/// The stick of a wallet's map `sticks` that the flow's stick `t` is ([`stick_target`] read back);
/// none for a stick no place keeps.
pub fn target_stick(sticks: &[Spot], t: Target) -> Option<At> {
    let p = match t {
        Target::Place(p) | Target::PlaceVault(p, _) | Target::PlaceFiles(p) => p,
        Target::Another(p, _, _) => p,
        Target::Files | Target::Public => return None,
    };
    (0..sticks_at(sticks, p))
        .find(|&s| stick_target(sticks, p, s) == Some(t))
        .map(|s| At::Stick(p, s))
}

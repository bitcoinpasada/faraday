//! Whether a vault holds everything the plan puts in it now (`docs/BACKUP-FLOW.md` §10.2, §15.6,
//! §15.8): the one rule asked where Back up's item for the vault reads done, where Lock and write
//! is accepted, and where the vault is sealed. What the plan puts there is told by the names of
//! `held.rs`, public facts, so the rule needs no key loaded and is asked after the lock too; what
//! is known of a record's secret is asked beside its name, and "not known" is never "the plan's".

use faraday_plan::text::plan_digest;
use faraday_plan::{Answers, Mapped, Shape};
use faraday_text::Text;

use super::held::{Known, KnownRecord, Name, SetName, Unread, string_name};
use crate::message::Public;

/// One thing the plan puts in a vault, by its number in the plan.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Part {
    /// This seed, with its passphrase where that is kept with it.
    Seed(usize),
    /// This seed's passphrase, alone.
    Passphrase(usize),
    /// This seed's codex32 string of this share index.
    String(usize, usize), // public text: a string named by its seed and its letter
    /// The string of this share index of a set of this seed that was rotated away.
    OldString(usize, usize),
    /// This share of the wallet's description.
    Share(usize),
    /// The wallet's description.
    Wallet,
    /// The plan.
    Plan,
}

/// One thing the plan puts in a vault, and the records that are it.
#[derive(Public, PartialEq, Eq)]
pub struct Need {
    /// What it is.
    pub part: Part,
    /// The name of the record that is it; `None` where it cannot be told, which no vault holds.
    pub is: Option<Name>,
    /// The name of a record that keeps more than was asked, and does: a seed with its passphrase
    /// where the plan asks for the words alone.
    pub more: Option<Name>,
}

impl Need {
    /// Whether a vault that holds `held` holds this: the plan's own secret, compared or proved.
    #[must_use]
    pub fn is_held(&self, held: &[KnownRecord]) -> bool {
        self.named(held).any(|h| h.known == Known::Plans)
    }

    /// Whether a vault that holds `held` holds this as far as can be told with no key loaded: a lone
    /// passphrase is named by its key's fingerprint, which is of that passphrase. A codex32 string
    /// of its name may be an older set's.
    #[must_use]
    pub fn is_there(&self, held: &[KnownRecord]) -> bool {
        let by_name = matches!(self.part, Part::Passphrase(_));
        self.is_held(held) || (by_name && self.unknown(held) == Some(Unread::NoKey))
    }

    /// The records of `held` called as this is, whatever is known of them.
    fn named<'a>(&'a self, held: &'a [KnownRecord]) -> impl Iterator<Item = &'a KnownRecord> {
        let names = |h: &&KnownRecord| {
            let mut names = [&self.is, &self.more].into_iter().flatten();
            names.any(|n| *n == h.name)
        };
        held.iter().filter(names)
    }

    /// Whether a vault that holds `held` holds another secret under this one's name.
    #[must_use]
    pub fn is_another(&self, held: &[KnownRecord]) -> bool {
        self.named(held).any(|h| h.known == Known::Another)
    }

    /// Why it is not known whether a vault that holds `held` holds this: a record of its name is
    /// there that was neither compared nor proved.
    #[must_use]
    pub fn unknown(&self, held: &[KnownRecord]) -> Option<Unread> {
        if self.is_held(held) {
            return None;
        }
        self.named(held).find_map(|h| match h.known {
            Known::Unknown(why) => Some(why),
            Known::Plans | Known::Another => None,
        })
    }

    /// What keeps this from being held by a vault that holds `held`; `None` where it is.
    fn gap(&self, held: &[KnownRecord]) -> Option<Gap> {
        if self.is_held(held) {
            return None;
        }
        Some(match self.unknown(held) {
            Some(why) => Gap::Unknown(self.part, why),
            None => Gap::Missing(self.part),
        })
    }
}

/// Why a vault does not hold one thing the plan puts there.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Gap {
    /// It is not there, or another secret is under its name.
    Missing(Part),
    /// What is there under its name may be it or another, and why that is not known.
    Unknown(Part, Unread),
}

impl Gap {
    /// The thing the plan puts there.
    #[must_use]
    pub fn part(self) -> Part {
        match self {
            Gap::Missing(part) | Gap::Unknown(part, _) => part,
        }
    }
}

/// The plan [`vault_needs`] reads.
pub struct Planned<'a> {
    /// What the plan is for; each seed is named by its fingerprint as text.
    pub shape: &'a Shape,
    /// The plan's answers.
    pub answers: &'a Answers,
    /// The answers mapped.
    pub map: &'a Mapped,
    /// Each seed's fingerprint without its passphrase, as text; its name where that is not known.
    pub base: &'a [Text],
    /// The wallet ([`super::held::wallet_same`]).
    pub same: &'a str,
    /// The digest of each share's text ([`super::held::share_digest`]), by its number; `None` for
    /// one not known.
    pub shares: &'a [Option<Text>],
}

/// Costs a SHA-256 of the answers where the vault keeps the plan. Everything the plan puts in its
/// vault `v`, in the order it is written.
#[must_use]
pub fn vault_needs(p: &Planned<'_>, v: usize) -> Vec<Need> {
    let name = |s: usize| p.shape.seeds.get(s).and_then(|x| x.name.get(..8));
    let one = |part, is| Need {
        part,
        is,
        more: None,
    };
    let with = p.map.vault_pass(v);
    let seeds = p.answers.vault_seeds(p.shape, v).into_iter().map(|s| {
        let has = p.shape.seeds.get(s).is_some_and(|x| x.passphrase);
        let electrum = p.shape.seeds.get(s).is_some_and(|x| x.electrum);
        let whole = name(s).map(|n| Name::key(n, true));
        if has && with.contains(&s) {
            return one(Part::Seed(s), whole);
        }
        // An Electrum seed without its extension is its master seed, the same key; another seed
        // with a passphrase whose words alone are not known cannot be told.
        let base = p.base.get(s).and_then(|b| b.get(..8)).or(name(s));
        let known = !has || electrum || base != name(s);
        Need {
            part: Part::Seed(s),
            is: base.filter(|_| known).map(|b| Name::key(b, false)),
            // Told whether or not a passphrase is known of here: a record of an Electrum seed with
            // its extension is the same key's, and the key may be loaded without it.
            more: whole,
        }
    });
    let alone = p.map.vault_passphrases(v).into_iter();
    let alone = alone.map(|s| one(Part::Passphrase(s), name(s).map(Name::passphrase)));
    let strings = p.map.vault_strings(p.answers, v).into_iter().map(|(s, j)| {
        let is = name(s).and_then(|fp| string_name(p.answers, fp, s, j));
        one(Part::String(s, j), is)
    });
    let shares = p.map.vault_shares(v).into_iter().map(|j| {
        let is = p.shares.get(j).cloned().flatten().and_then(|digest| {
            let n = u8::try_from(j + 1).ok()?;
            Some(Name::share(p.same, n, &digest))
        });
        one(Part::Share(j), is)
    });
    let wallet = p.answers.wallet_in_vault(v);
    let wallet = wallet.then(|| one(Part::Wallet, Some(Name::wallet(p.same))));
    let plan = p.answers.keeps_plan(v);
    let plan = plan.then(|| {
        let seeds: Vec<Text> = p.shape.seeds.iter().map(|x| x.name.clone()).collect();
        let digest = plan_digest(&p.answers.to_text(), &seeds);
        one(Part::Plan, Some(Name::plan(p.same, &digest)))
    });
    seeds
        .chain(alone)
        .chain(strings)
        .chain(shares)
        .chain(wallet)
        .chain(plan)
        .collect()
}

/// What keeps the first of `needs` it lacks from being held by a vault holding `held`
/// ([`super::held::vault_holds`]); `None` where it holds everything the plan puts in it.
#[must_use]
pub fn first_missing(needs: &[Need], held: &[KnownRecord]) -> Option<Gap> {
    needs.iter().find_map(|n| n.gap(held))
}

/// What the plan keeps out of one of its vaults (`main`'s `backup_vault_taken` and
/// `backup_vault_c32_strays`; `docs/BACKUP-FLOW.md` §10.2, `docs/CODEX32.md` §9.5).
#[derive(Public, Default, PartialEq, Eq)]
pub struct Bars {
    /// The wallet of the plan ([`super::held::wallet_same`]).
    pub same: Text,
    /// Each seed, and each passphrase kept alone, that only another vault of the plan is to hold,
    /// with the name of each record that is it: a vault that holds one is not this vault.
    pub others: Vec<(Part, Name)>,
    /// The name of each codex32 string only another vault is to hold: a save takes it out where it
    /// is held elsewhere too, and it stays, named, where it is not or where the plan of another
    /// wallet there keeps it.
    pub strings: Vec<(Part, Name)>,
    /// Each set the plan rotated away, by its seed ([`Bars::rotated_goes`]).
    pub rotated: Vec<(usize, SetName)>,
}

/// Costs what `vault_needs` costs, per vault of the plan. What the plan keeps out of its vault `v`.
#[must_use]
pub fn vault_bars(p: &Planned<'_>, v: usize) -> Bars {
    let own = vault_needs(p, v);
    let mut bars = Bars {
        same: Text::of(p.same),
        ..Bars::default()
    };
    let name = |s: usize| p.shape.seeds.get(s).and_then(|x| x.name.get(..8));
    let base = |s: usize| p.base.get(s).and_then(|b| b.get(..8));
    let made = p.answers.vaults_made(p.shape);
    for need in made
        .into_iter()
        .filter(|&w| w != v)
        .flat_map(|w| vault_needs(p, w))
    {
        if own.iter().any(|n| n.part == need.part) {
            continue;
        }
        match need.part {
            Part::Seed(s) => {
                let names = [
                    name(s).map(|n| Name::key(n, true)),
                    name(s).map(|n| Name::key(n, false)),
                    base(s).map(|b| Name::key(b, false)),
                ];
                let names = names.into_iter().flatten().map(|n| (need.part, n));
                bars.others.extend(names);
            }
            Part::Passphrase(_) => bars.others.extend(need.is.map(|t| (need.part, t))),
            Part::String(..) => bars.strings.extend(need.is.map(|t| (need.part, t))),
            Part::OldString(..) | Part::Share(_) | Part::Wallet | Part::Plan => {}
        }
    }
    // A set counts as rotated away only where the seed has a set of another identifier now.
    for (s, k, id) in &p.answers.rotated {
        let now = p.answers.c32(*s);
        if now.is_some_and(|f| !f.identifier.eq_ignore_ascii_case(id)) {
            let set = name(*s).map(|n| (*s, SetName::of(n, *k, *id)));
            bars.rotated.extend(set);
        }
    }
    bars
}

impl Bars {
    /// The first thing a vault holding `held` holds that only another vault of the plan is to
    /// hold, but for what this backup itself wrote there (`wrote`), which a save takes out. A
    /// passphrase told by its name alone counts: its key's fingerprint is of that passphrase.
    #[must_use]
    pub fn taken(&self, held: &[KnownRecord], wrote: &[Name]) -> Option<Part> {
        let theirs = |n: &Name| {
            let mut held = held.iter();
            !wrote.contains(n) && held.any(|h| h.name == *n && h.known != Known::Another)
        };
        self.others.iter().find(|(_, n)| theirs(n)).map(|x| x.0)
    }

    /// The string of a set the plan rotated away that `name` is; `None` for any other name.
    fn rotated(&self, name: &Name) -> Option<Part> {
        let Name::String(set, index) = name else {
            return None;
        };
        let (s, _) = self.rotated.iter().find(|(_, r)| r == set)?;
        let j = faraday_plan::codex32::index_of(*index)?;
        Some(Part::OldString(*s, j))
    }

    /// Whether a save takes out `h`, a string of a set the plan rotated away: once its key is
    /// loaded, from whichever set; while it is not, it stays, named, whatever was found of it before
    /// (F361).
    fn rotated_goes(h: &KnownRecord) -> bool {
        h.loaded
    }

    /// Whether `h` is a string only another vault of the plan is to hold; one known to be another
    /// than the plan's is the person's.
    fn stray(&self, h: &KnownRecord) -> Option<Part> {
        let of = self.strings.iter().find(|(_, n)| *n == h.name);
        of.filter(|_| h.known != Known::Another).map(|x| x.0)
    }
}

/// Whether `h` is what this backup put in the vault (`wrote`) and the plan no longer puts there: a
/// passphrase stored with words the plan now keeps alone, a seed moved to another vault. Never the
/// plan, which its own save sees to.
fn no_longer(needs: &[Need], wrote: &[Name], h: &KnownRecord) -> bool {
    let wanted = needs.iter().any(|n| n.is.as_ref() == Some(&h.name));
    let plan = matches!(h.name, Name::Plan(..));
    !wanted && !plan && h.known != Known::Another && wrote.contains(&h.name)
}

/// Whether a save into the vault that holds `h` takes it out: a string of a set rotated away once
/// its key is loaded; a string only another vault is to hold, and what this backup wrote (`wrote`)
/// and the plan no longer puts there, each only while its secret is held elsewhere too and no other
/// wallet there may need it.
#[must_use]
pub fn goes(needs: &[Need], bars: &Bars, wrote: &[Name], h: &KnownRecord) -> bool {
    if bars.rotated(&h.name).is_some() {
        return Bars::rotated_goes(h);
    }
    (bars.stray(h).is_some() || no_longer(needs, wrote, h)) && h.may_go(&bars.same)
}

/// Whether a vault that holds `held`, of which this backup wrote `wrote`, is as the plan has it
/// now: it holds everything the plan puts in it, and nothing a save would refuse or take out.
#[must_use]
pub fn is_as_planned(needs: &[Need], bars: &Bars, held: &[KnownRecord], wrote: &[Name]) -> bool {
    first_missing(needs, held).is_none() && first_barred(needs, bars, held, wrote).is_none()
}

/// What a vault holds that keeps it from being the plan's vault.
#[derive(Public, PartialEq, Eq)]
pub enum Barred {
    /// This, which another vault of the plan is to hold or which was rotated away.
    Part(Part),
    /// This record, which this backup wrote and the plan no longer puts there.
    Record(Name),
}

/// The first thing a vault that holds `held` holds that keeps it from being the plan's vault: one
/// another vault of the plan is to hold, or one a save would take out.
#[must_use]
pub fn first_barred(
    needs: &[Need],
    bars: &Bars,
    held: &[KnownRecord],
    wrote: &[Name],
) -> Option<Barred> {
    if let Some(part) = bars.taken(held, &[]) {
        return Some(Barred::Part(part));
    }
    let h = held.iter().find(|h| goes(needs, bars, wrote, h))?;
    let part = bars.rotated(&h.name).or_else(|| bars.stray(h));
    Some(part.map_or_else(|| Barred::Record(h.name.clone()), Barred::Part))
}

/// What a vault that holds `held` holds beside what the plan puts there, which no save takes out
/// and its item names: a passphrase stored with words the plan wants alone, a string of a set
/// rotated away whose key is not loaded, a string another vault is to hold that nothing else has,
/// and what this backup wrote that nothing else has now, or another wallet there needs.
#[must_use]
pub fn stays(needs: &[Need], bars: &Bars, held: &[KnownRecord], wrote: &[Name]) -> Vec<Stays> {
    let kept = held.iter().filter(|h| !goes(needs, bars, wrote, h));
    let mut out: Vec<Stays> = Vec::new();
    for h in kept {
        let with_words = needs.iter().find_map(|n| match n.part {
            Part::Seed(s) if n.more.as_ref() == Some(&h.name) => Some(Stays::WithWords(s)),
            _ => None,
        });
        let other = |n: &(Part, Name)| n.1 == h.name;
        let stay = if with_words.is_some() {
            with_words
        } else if let Some(part) = bars.rotated(&h.name).or_else(|| bars.stray(h)) {
            Some(Stays::Part(part))
        } else {
            let own = no_longer(needs, wrote, h) && !bars.others.iter().any(other);
            own.then(|| Stays::Record(h.name.clone()))
        };
        out.extend(stay.filter(|s| !out.contains(s)));
    }
    out
}

/// One thing a vault of the plan holds that the plan does not put there.
#[derive(Public, PartialEq, Eq)]
pub enum Stays {
    /// The passphrase of this seed, with its words.
    WithWords(usize),
    /// This, which another vault of the plan is to hold or which was rotated away.
    Part(Part),
    /// The record of this name, which this backup wrote.
    Record(Name),
}

//! Whether a vault holds everything the plan puts in it now (`docs/BACKUP-FLOW.md` §10.2, §15.6,
//! §15.8): the one rule asked where Back up's item for the vault reads done, where Lock and write
//! is accepted, and where the vault is sealed. What the plan puts there is told by the tokens of
//! `held.rs`, public facts, so the rule needs no key loaded and is asked after the lock too.

use faraday_plan::text::plan_digest;
use faraday_plan::{Answers, Mapped, Shape};
use faraday_text::Text;

use super::held::{
    beside_token, is_record, key_token, loaded_token, other_token, passphrase_token, plan_token,
    set_token, share_token, string_token, unread_token, wallet_token,
};
use crate::message::Public;

/// One thing the plan puts in a vault, by its number in the plan.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Part {
    /// This seed, with its passphrase where that is kept with it.
    Seed(usize),
    /// This seed's passphrase, alone.
    Passphrase(usize),
    /// This seed's codex32 string of this share index.
    String(usize, usize),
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
    /// The token of the record that is it; `None` where it cannot be told, which no vault holds.
    pub is: Option<Text>,
    /// The token of a record that keeps more than was asked, and does: a seed with its passphrase
    /// where the plan asks for the words alone.
    pub more: Option<Text>,
}

impl Need {
    /// Whether a vault that holds `held` holds this.
    #[must_use]
    pub fn is_held(&self, held: &[Text]) -> bool {
        [&self.is, &self.more]
            .into_iter()
            .flatten()
            .any(|t| held.contains(t))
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
        let whole = name(s).map(|n| key_token(n, true));
        if has && with.contains(&s) {
            return one(Part::Seed(s), whole);
        }
        // An Electrum seed without its extension is its master seed, the same key; another seed
        // with a passphrase whose words alone are not known cannot be told.
        let base = p.base.get(s).and_then(|b| b.get(..8)).or(name(s));
        let known = !has || electrum || base != name(s);
        Need {
            part: Part::Seed(s),
            is: base.filter(|_| known).map(|b| key_token(b, false)),
            more: whole.filter(|_| has),
        }
    });
    let alone = p.map.vault_passphrases(v).into_iter();
    let alone = alone.map(|s| one(Part::Passphrase(s), name(s).map(passphrase_token)));
    let strings = p.map.vault_strings(p.answers, v).into_iter().map(|(s, j)| {
        let token = p.answers.c32(s).and_then(|f| {
            let index = u8::try_from(faraday_plan::codex32::index_char(j)).ok()?;
            Some(string_token(name(s)?, f.k, f.identifier, index))
        });
        one(Part::String(s, j), token)
    });
    let shares = p.map.vault_shares(v).into_iter().map(|j| {
        let token = p.shares.get(j).cloned().flatten().and_then(|digest| {
            let n = u8::try_from(j + 1).ok()?;
            Some(share_token(p.same, n, &digest))
        });
        one(Part::Share(j), token)
    });
    let wallet = p.answers.wallet_in_vault(v);
    let wallet = wallet.then(|| one(Part::Wallet, Some(wallet_token(p.same))));
    let plan = p.answers.keeps_plan(v);
    let plan = plan.then(|| {
        let seeds: Vec<Text> = p.shape.seeds.iter().map(|x| x.name.clone()).collect();
        let digest = plan_digest(&p.answers.to_text(), &seeds);
        one(Part::Plan, Some(plan_token(p.same, &digest)))
    });
    seeds
        .chain(alone)
        .chain(strings)
        .chain(shares)
        .chain(wallet)
        .chain(plan)
        .collect()
}

/// The first of `needs` that a vault holding `held` ([`super::held::vault_tokens`]) lacks; `None`
/// where it holds everything the plan puts in it.
#[must_use]
pub fn first_missing(needs: &[Need], held: &[Text]) -> Option<Part> {
    needs.iter().find(|n| !n.is_held(held)).map(|n| n.part)
}

/// Those of `wrote`, what this backup itself put in the vault, that the plan no longer puts there:
/// a passphrase stored with words the plan now keeps alone, a seed moved to another vault.
#[must_use]
pub fn no_longer(needs: &[Need], wrote: &[Text]) -> Vec<Text> {
    let wanted = |t: &Text| needs.iter().any(|n| n.is.as_ref() == Some(t));
    wrote.iter().filter(|t| !wanted(t)).cloned().collect()
}

/// What the plan keeps out of one of its vaults (`main`'s `backup_vault_taken` and
/// `backup_vault_c32_strays`; `docs/BACKUP-FLOW.md` §10.2, `docs/CODEX32.md` §9.5).
#[derive(Public, Default, PartialEq, Eq)]
pub struct Bars {
    /// Each seed, and each passphrase kept alone, that only another vault of the plan is to hold,
    /// with a token of each record that is it: a vault that holds one is not this vault.
    pub others: Vec<(Part, Text)>,
    /// The token of each codex32 string only another vault is to hold: a save takes it out where
    /// it is held elsewhere too, and it stays, named, where it is not.
    pub strings: Vec<(Part, Text)>,
    /// How the tokens of the strings of each set the plan rotated away begin: a save takes them
    /// out where their key is loaded.
    pub rotated: Vec<Text>,
}

/// Costs what `vault_needs` costs, per vault of the plan. What the plan keeps out of its vault `v`.
#[must_use]
pub fn vault_bars(p: &Planned<'_>, v: usize) -> Bars {
    let own = vault_needs(p, v);
    let mut bars = Bars::default();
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
                let tokens = [
                    name(s).map(|n| key_token(n, true)),
                    name(s).map(|n| key_token(n, false)),
                    base(s).map(|b| key_token(b, false)),
                ];
                let tokens = tokens.into_iter().flatten().map(|t| (need.part, t));
                bars.others.extend(tokens);
            }
            Part::Passphrase(_) => bars.others.extend(need.is.map(|t| (need.part, t))),
            Part::String(..) => bars.strings.extend(need.is.map(|t| (need.part, t))),
            Part::Share(_) | Part::Wallet | Part::Plan => {}
        }
    }
    // A set counts as rotated away only where the seed has a set of another identifier now.
    for (s, k, id) in &p.answers.rotated {
        let now = p.answers.c32(*s);
        if now.is_some_and(|f| !f.identifier.eq_ignore_ascii_case(id)) {
            bars.rotated.extend(name(*s).map(|n| set_token(n, *k, *id)));
        }
    }
    bars
}

impl Bars {
    /// The first thing a vault holding `held` holds that only another vault of the plan is to
    /// hold, but for what this backup itself wrote there (`wrote`), which a save takes out. A
    /// passphrase told by its name alone counts: its key's fingerprint is of that passphrase.
    #[must_use]
    pub fn taken(&self, held: &[Text], wrote: &[Text]) -> Option<Part> {
        let theirs = |t: &Text| (held.contains(t) || is_unsure(t, held)) && !wrote.contains(t);
        self.others.iter().find(|(_, t)| theirs(t)).map(|x| x.0)
    }

    /// Whether `token` is a string's of a set the plan rotated away.
    #[must_use]
    pub fn is_rotated(&self, token: &str) -> bool {
        self.rotated.iter().any(|set| token.starts_with(&**set))
    }

    /// The tokens of the codex32 strings a vault holding `held` holds that a save takes out.
    #[must_use]
    pub fn strays(&self, held: &[Text]) -> Vec<Text> {
        let old = |t: &Text| self.is_rotated(t) && held.contains(&loaded_token(t));
        let moved =
            |t: &Text| self.strings.iter().any(|(_, x)| x == t) && held.contains(&beside_token(t));
        let mut out: Vec<Text> = held.iter().filter(|t| is_record(t)).cloned().collect();
        out.retain(|t| old(t) || moved(t));
        out
    }
}

/// Whether a vault that holds `held` holds a string or a passphrase named as `token` that was never
/// compared with the plan's, its key not loaded: it may be the one of that name or another.
fn is_unsure(token: &str, held: &[Text]) -> bool {
    held.contains(&unread_token(token)) && held.contains(&other_token(token))
}

/// What a save into a vault that holds `held` takes out of it, of what the plan does not put
/// there: what this backup wrote (`wrote`) and the strays, each only while its secret is held
/// elsewhere too; never the plan, which its own save sees to.
#[must_use]
pub fn takes_out(needs: &[Need], bars: &Bars, held: &[Text], wrote: &[Text]) -> Vec<Text> {
    let mut out = no_longer(needs, wrote);
    out.retain(|t| held.contains(&beside_token(t)));
    out.extend(bars.strays(held));
    out.dedup();
    out
}

/// Whether a vault that holds `held`, of which this backup wrote `wrote`, is as the plan has it
/// now: it holds everything the plan puts in it, and nothing a save would refuse or take out.
#[must_use]
pub fn is_as_planned(needs: &[Need], bars: &Bars, held: &[Text], wrote: &[Text]) -> bool {
    first_missing(needs, held).is_none() && first_barred(needs, bars, held, wrote).is_none()
}

/// The first thing a vault that holds `held` holds that keeps it from being the plan's vault: one
/// another vault of the plan is to hold, or one a save would take out.
#[must_use]
pub fn first_barred(
    needs: &[Need],
    bars: &Bars,
    held: &[Text],
    wrote: &[Text],
) -> Option<Option<Part>> {
    if let Some(part) = bars.taken(held, &[]) {
        return Some(Some(part));
    }
    let out = takes_out(needs, bars, held, wrote);
    let named = |t: &Text| bars.strings.iter().find(|(_, x)| x == t).map(|x| x.0);
    out.first().map(named)
}

/// What a vault that holds `held` holds beside what the plan puts there, which no save takes out
/// and its item names: a passphrase stored with words the plan wants alone, a string another vault
/// is to hold and nothing else has, or one of that name whose key is not loaded, and what this backup wrote and nothing else has now, or another
/// wallet there needs.
#[must_use]
pub fn stays(needs: &[Need], bars: &Bars, held: &[Text], wrote: &[Text]) -> Vec<Stays> {
    let out = takes_out(needs, bars, held, wrote);
    let kept = |t: &Text| held.contains(t) && !out.contains(t);
    let with_words = needs.iter().filter_map(|n| match (n.part, &n.more) {
        (Part::Seed(s), Some(more)) if kept(more) => Some(Stays::WithWords(s)),
        _ => None,
    });
    let strings = bars.strings.iter();
    let strings = strings.filter(|(_, t)| kept(t) || is_unsure(t, held));
    let strings = strings.map(|(part, _)| Stays::Part(*part));
    let more = |t: &Text| needs.iter().any(|n| n.more.as_ref() == Some(t));
    let barred = |t: &Text| bars.others.iter().chain(&bars.strings).any(|(_, x)| x == t);
    let own = no_longer(needs, wrote);
    let own = own
        .into_iter()
        .filter(|t| kept(t) && !more(t) && !barred(t) && !t.starts_with('b'))
        .map(Stays::Record);
    // A string of a set rotated away whose key is not loaded.
    let old = |t: &&Text| bars.is_rotated(t);
    let old = held
        .iter()
        .filter(old)
        .filter(|t| kept(t) && !wrote.contains(t));
    let old = old.map(|t| Stays::Record(t.clone()));
    with_words.chain(strings).chain(own).chain(old).collect()
}

/// One thing a vault of the plan holds that the plan does not put there.
#[derive(Public, PartialEq, Eq)]
pub enum Stays {
    /// The passphrase of this seed, with its words.
    WithWords(usize),
    /// This, which another vault of the plan is to hold.
    Part(Part),
    /// The record of this token, which this backup wrote.
    Record(Text),
}

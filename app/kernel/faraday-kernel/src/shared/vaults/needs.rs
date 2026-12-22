//! Whether a vault holds everything the plan puts in it now (`docs/BACKUP-FLOW.md` §10.2, §15.6,
//! §15.8): the one rule asked where Back up's item for the vault reads done, where Lock and write
//! is accepted, and where the vault is sealed. What the plan puts there is told by the tokens of
//! `held.rs`, public facts, so the rule needs no key loaded and is asked after the lock too.

use faraday_plan::text::plan_digest;
use faraday_plan::{Answers, Mapped, Shape};
use faraday_text::Text;

use super::held::{
    key_token, passphrase_token, plan_token, share_token, string_token, wallet_token,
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
pub fn no_longer(needs: &[&Need], wrote: &[Text]) -> Vec<Text> {
    let wanted = |t: &Text| needs.iter().any(|n| n.is.as_ref() == Some(t));
    wrote.iter().filter(|t| !wanted(t)).cloned().collect()
}

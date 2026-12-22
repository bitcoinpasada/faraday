//! What a plan puts where, read by the test itself from the plan's map: the pieces of each seed, the
//! description and the plan, for each vault and each stick.

use std::collections::BTreeMap;

use faraday_plan::{Answers, At, KeyForm, Mapped, Medium, What};

use crate::read::Kept;
use crate::truth::{Truth, wallet_text};

/// One thing a plan puts in a vault.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Want {
    /// A seed, with its passphrase or without.
    Seed(usize, bool),
    /// A seed's passphrase alone.
    Pass(usize),
    /// A string of a seed's set, by its share index.
    String(usize, char),
    /// A share of the description.
    Share(usize),
    /// The description.
    Wallet,
    /// The plan, as it is now.
    Plan,
}

/// A plan, read.
pub struct Plan {
    /// Its answers, without what the seals write beside them.
    pub text: String,
    /// What each vault is to hold.
    pub vaults: BTreeMap<usize, Vec<Want>>,
    /// The seeds a stick keeps a file of outside any vault.
    pub files: Vec<usize>,
}

/// `text`, a plan's answers, less the lines a seal writes (how often a vault was sealed and which
/// keys wait) and the rows with nothing ticked, which say what no row says.
pub fn bare(text: &str) -> String {
    let empty = |l: &str| {
        let mut parts = l.split(' ');
        matches!(parts.next(), Some("vault" | "sticks" | "pass"))
            && parts.nth(1).is_some_and(|ticks| !ticks.contains('1'))
    };
    text.lines()
        .filter(|l| !l.starts_with("seals") && !l.starts_with("held") && !empty(l))
        .collect::<Vec<_>>()
        .join("\n")
}

impl Plan {
    /// The plan `answers` of the wallet whose seeds come in `order`, each by its number in `truth`.
    pub fn of(truth: &Truth, answers: &Answers, order: &[usize]) -> Plan {
        let mut shape = truth.shape();
        shape.seeds = order.iter().map(|&i| shape.seeds[i].clone()).collect();
        let map = Mapped::of(faraday_app_test::test_compute(), &shape, answers).map;
        let mut vaults: BTreeMap<usize, Vec<Want>> = BTreeMap::new();
        let mut files = Vec::new();
        for spot in &map {
            match spot.at {
                At::Vault(v) => {
                    let wants = vaults.entry(v).or_default();
                    let whole: Vec<usize> = spot
                        .holds
                        .iter()
                        .filter_map(|(w, _)| match w {
                            What::SeedPassphrase(i) => Some(order[*i]),
                            _ => None,
                        })
                        .collect();
                    wants.extend(whole.iter().map(|&i| Want::Seed(i, true)));
                    wants.extend(spot.holds.iter().filter_map(|(w, _)| match *w {
                        What::Seed(i) if !whole.contains(&order[i]) => {
                            Some(Want::Seed(order[i], truth.seeds[order[i]].pass.is_empty()))
                        }
                        What::PassphraseSealed(i) => Some(Want::Pass(order[i])),
                        What::Share(j) => Some(Want::Share(j)),
                        What::Wallet => Some(Want::Wallet),
                        What::Written(c) if c.form == KeyForm::Codex32 => {
                            let (i, j) = c.part()?;
                            Some(Want::String(order[i], faraday_plan::codex32::index_char(j)))
                        }
                        _ => None,
                    }));
                    if answers.keeps_plan(v) {
                        wants.push(Want::Plan);
                    }
                    wants.sort_unstable();
                    wants.dedup();
                }
                At::Files | At::Stick(..) => {
                    files.extend(spot.holds.iter().filter_map(|(w, _)| match *w {
                        What::Written(c) if c.medium == Medium::File => Some(order[c.seed]),
                        What::PassphraseFile(i) => Some(order[i]),
                        _ => None,
                    }));
                }
                _ => {}
            }
        }
        Plan {
            text: bare(&answers.to_text()),
            vaults,
            files,
        }
    }

    /// Whether `holds` has `want`: the same secret, not one of the same name.
    pub fn has(&self, truth: &Truth, holds: &[Kept], want: &Want) -> bool {
        holds.iter().any(|k| match (want, k) {
            (Want::Seed(i, with), Kept::Key { pass, .. }) => {
                let own = &truth.seeds[*i].pass;
                truth.is_seed(*i, k)
                    && match pass {
                        Some(p) => p == own,
                        None => !with || own.is_empty(),
                    }
            }
            (Want::Pass(i), Kept::Pass(p)) => *p == truth.seeds[*i].pass,
            (Want::String(i, index), Kept::String(s)) => {
                truth.string(*i, *index) == Some(s.as_str())
            }
            (Want::Wallet, Kept::Wallet(w)) => wallet_text(w) == wallet_text(&truth.descriptor),
            (Want::Plan, Kept::Plan(p)) => bare(p) == self.text,
            // The text of a share is the app's own to make; that it is there is what is asked.
            (Want::Share(_), Kept::Share(_)) => true,
            _ => false,
        })
    }

    /// What vault `v` lacks of what the plan puts there.
    pub fn lacks(&self, truth: &Truth, v: usize, holds: &[Kept]) -> Vec<Want> {
        let wants = self.vaults.get(&v).map_or(&[][..], Vec::as_slice);
        wants
            .iter()
            .filter(|w| !self.has(truth, holds, w))
            .cloned()
            .collect()
    }

    /// What vault `v` holds that the plan keeps in another vault and not in this one.
    pub fn strays(&self, truth: &Truth, v: usize, holds: &[Kept]) -> Vec<String> {
        let here = self.vaults.get(&v).map_or(&[][..], Vec::as_slice);
        let elsewhere = |is: &dyn Fn(&Want) -> bool| {
            !here.iter().any(is) && self.vaults.iter().any(|(n, w)| *n != v && w.iter().any(is))
        };
        let mut out = Vec::new();
        for (i, seed) in truth.seeds.iter().enumerate() {
            for k in holds {
                if truth.is_seed(i, k) && elsewhere(&|w| matches!(w, Want::Seed(n, _) if *n == i)) {
                    out.push(format!("seed {i}"));
                }
                if let Kept::Key { pass: Some(p), .. } = k
                    && truth.is_seed(i, k)
                    && *p == seed.pass
                    && here.contains(&Want::Seed(i, false))
                {
                    out.push(format!("passphrase {i} beside its words"));
                }
                if matches!(k, Kept::Pass(p) if *p == seed.pass)
                    && elsewhere(&|w| *w == Want::Pass(i))
                {
                    out.push(format!("passphrase {i}"));
                }
                if let Kept::String(s) = k {
                    let index = s.chars().nth(8).unwrap_or('?');
                    let this = |w: &Want| matches!(w, Want::String(n, x) if *n == i && *x == index);
                    if seed.strings.contains(s) && elsewhere(&this) {
                        out.push(format!("string {i} {index}"));
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }
}

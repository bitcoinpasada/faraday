//! What a plan puts where, read by the test itself from the plan's map: the pieces of each seed, the
//! description and the plan, for each vault and each stick.

use std::collections::{BTreeMap, BTreeSet};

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
    /// The seeds whose words are in some place, whole or in enough strings.
    pub words: Vec<usize>,
    /// The seeds whose passphrase is in some place.
    pub passes: Vec<usize>,
    /// The seeds whose passphrase is on paper, each with those papers.
    pub on_paper: BTreeMap<usize, Vec<String>>,
    /// The seeds whose words are, whole.
    pub words_on_paper: BTreeMap<usize, Vec<String>>,
    /// The seeds with strings on paper, each with those papers, and each such string by its index.
    pub strings_on_paper: BTreeMap<usize, Vec<String>>,
    pub paper_strings: BTreeSet<(usize, char)>,
    /// The first seed's earlier set was rotated away.
    pub rotated: bool,
    /// The map, for a trace.
    pub map: String,
}

/// `text`, a plan's answers, less the lines a seal writes (how often a vault was sealed and which
/// keys wait) and the rows with nothing ticked, which say what no row says. Its lines, and the pieces
/// of each spot, in one order: a piece taken off and put back comes last there, and the plan is the same.
pub fn bare(text: &str) -> String {
    let empty = |l: &str| {
        let mut parts = l.split(' ');
        matches!(parts.next(), Some("vault" | "sticks" | "pass"))
            && parts.nth(1).is_some_and(|ticks| !ticks.contains('1'))
    };
    let in_order = |l: &str| {
        let mut parts: Vec<&str> = l.split(' ').collect();
        if parts.len() > 2 && parts[0] == "spot" {
            parts[2..].sort_unstable();
        }
        parts.join(" ")
    };
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| !l.starts_with("seals") && !l.starts_with("held") && !empty(l))
        .map(in_order)
        .collect();
    lines.sort_unstable();
    lines.join("\n")
}

impl Plan {
    /// The plan `answers` of the wallet whose seeds come in `order`, each by its number in `truth`.
    pub fn of(truth: &Truth, answers: &Answers, order: &[usize]) -> Plan {
        let mut shape = truth.shape();
        shape.seeds = order.iter().map(|&i| shape.seeds[i].clone()).collect();
        let map = Mapped::of(faraday_app_test::test_compute(), &shape, answers).map;
        let mut vaults: BTreeMap<usize, Vec<Want>> = BTreeMap::new();
        let mut files = Vec::new();
        let (mut words, mut passes) = (Vec::new(), Vec::new());
        let mut strings: Vec<(usize, usize)> = Vec::new();
        // Each paper by its place and what is written on it.
        let papers = |of: &dyn Fn(What) -> Option<usize>| {
            let mut all: BTreeMap<usize, Vec<String>> = BTreeMap::new();
            for spot in &map {
                let At::Place(p) = spot.at else { continue };
                for (w, _) in &spot.holds {
                    if let Some(i) = of(*w) {
                        let on = all.entry(order[i]).or_default();
                        on.push(format!("{p} {w:?}"));
                    }
                }
            }
            all
        };
        let words_on_paper = papers(&|w| match w {
            What::Written(c) if c.on_paper() && c.part().is_none() && c.member().is_none() => {
                Some(c.seed)
            }
            _ => None,
        });
        let on_paper = papers(&|w| match w {
            What::Passphrase(i) => Some(i),
            _ => None,
        });
        let string = |w: What| match w {
            What::Written(c) if c.form == KeyForm::Codex32 => c.part(),
            _ => None,
        };
        let strings_on_paper = papers(&|w| string(w).map(|(i, _)| i));
        let places = map.iter().filter(|s| matches!(s.at, At::Place(_)));
        let paper_strings = places
            .flat_map(|s| s.holds.iter().filter_map(|(w, _)| string(*w)))
            .map(|(i, j)| (order[i], faraday_plan::codex32::index_char(j)))
            .collect();
        for spot in &map {
            // What another device keeps is no copy of this backup's.
            if !matches!(spot.at, At::Away | At::Software) {
                for (w, _) in &spot.holds {
                    match *w {
                        What::Seed(i) => words.push(order[i]),
                        What::SeedPassphrase(i) => {
                            words.push(order[i]);
                            passes.push(order[i]);
                        }
                        What::Passphrase(i)
                        | What::PassphraseFile(i)
                        | What::PassphraseSealed(i) => passes.push(order[i]),
                        What::Written(c) => match (c.form, c.part()) {
                            (KeyForm::Codex32, Some((i, j))) => strings.push((order[i], j)),
                            (_, None) => words.push(order[c.seed]),
                            _ => {}
                        },
                        _ => {}
                    }
                }
            }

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
        strings.sort_unstable();
        strings.dedup();
        for i in 0..truth.seeds.len() {
            if strings.iter().filter(|s| s.0 == i).count() >= 2 {
                words.push(i);
            }
        }
        Plan {
            map: format!("{map:?}"),
            text: bare(&answers.to_text()),
            vaults,
            files,
            words,
            passes,
            on_paper,
            words_on_paper,
            strings_on_paper,
            paper_strings,
            rotated: answers
                .rotated
                .iter()
                .any(|r| order[r.0] == 0 && r.2 == crate::truth::GONE),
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

    /// The places in `holds` of each seed, passphrase, string and share that the plan does not put in
    /// vault `v`.
    pub fn beyond(&self, truth: &Truth, v: usize, holds: &[Kept]) -> Vec<usize> {
        let here = self.vaults.get(&v).map_or(&[][..], Vec::as_slice);
        let one = |k: &Kept| {
            let its = !matches!(k, Kept::Plan(_) | Kept::Wallet(_));
            its && !here
                .iter()
                .any(|w| self.has(truth, core::slice::from_ref(k), w))
        };
        (0..holds.len()).filter(|&n| one(&holds[n])).collect()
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
                    let gone = self.rotated && seed.gone.contains(s);
                    if gone {
                        out.push(format!("string {i} {index}, rotated away"));
                    } else if seed.strings.contains(s) && elsewhere(&this) {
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

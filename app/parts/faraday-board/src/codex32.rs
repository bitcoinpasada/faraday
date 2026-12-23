//! The board's codex32 parts: a seed kept as codex32 strings (its key's secret is a set that
//! exists) is a group in the list, its head the set and one chip per string by its index; each
//! string is placed as any chip is, in the forms its zone has; and the checks the strings add.
//! What is here reads the plan it is given.
//!
//! A codex32 set's threshold is 0 (the secret alone) or 2 to 9; 1 is refused by the parser
//! (`faraday-bip`'s codex32), so the board never has it: its head line names a threshold of 0 as
//! "secret alone", and its warnings (a place that keeps enough strings, losing a place, a vault
//! holding the whole seed) apply only where the threshold is 2 or more.

use faraday_forms::Form as KeyForm;
use faraday_plan::codex32::{C32, SECRET, index_char, strings_at};
use faraday_plan::{Alone, AloneKind, Answers, At, Mapped, Medium, Shape, Spot, What, Writing};
use faraday_strings::EN;
use faraday_text::Text;

use super::view::Entry;
use super::{Thing, Zone, forms_of};

/// A seed's codex32 group, as the list draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct C32Group {
    /// The seed, by its place among the wallet's.
    pub seed: usize,
    /// "9a6a2580 · codex32 w0za · 2 of 3".
    pub head: Text,
    /// The strings, a chip each.
    pub strings: Vec<Entry>,
}

/// A string's chip name: "C".
pub fn string_name(j: usize) -> Text {
    Text::from_char_uppercase(index_char(j))
}

/// A form's head line: "9a6a2580 · codex32 w0za · 2 of 3".
fn head(seed: &str, f: &C32) -> Text {
    let split = if f.k == 0 {
        Text::of(EN.c32_secret_alone)
    } else {
        Text::fill(
            EN.c32_k_of_n,
            &[
                Text::num(u64::from(f.k)).as_str(),
                Text::num(f.n() as u64).as_str(),
            ],
        )
    };
    Text::fill(
        EN.c32_board_head_id,
        &[seed, f.id_text().as_str(), split.as_str()],
    )
}

/// The codex32 groups of the list: each seed here that has a set, its strings a chip each. A
/// seed with no set has none: a key of words is not split into strings. `entry` makes a list
/// chip's entry.
pub fn groups(shape: &Shape, a: &Answers, entry: &dyn Fn(Thing) -> Entry) -> Vec<C32Group> {
    shape
        .here()
        .into_iter()
        .filter_map(|i| {
            let f = a.c32(i)?;
            Some(C32Group {
                seed: i,
                head: head(shape.seeds[i].name.as_str(), f),
                strings: f
                    .indices
                    .iter()
                    .map(|&j| Entry {
                        name: string_name(j),
                        ..entry(Thing::String(i, j))
                    })
                    .collect(),
            })
        })
        .collect()
}

/// The checks the codex32 strings add, each a line under the board: a string kept nowhere; a
/// place that keeps enough strings to be the seed; a vault that holds a seed and a string of it,
/// or a set's seed whole; a place whose loss leaves too few strings; a string as a file in the
/// clear. `place` names a place.
pub fn warnings(
    shape: &Shape,
    a: &Answers,
    m: &[Spot],
    place: &dyn Fn(usize) -> Text,
) -> Vec<Text> {
    let mut out: Vec<Text> = Vec::new();
    let places = faraday_plan::places_of(m).max(1);
    for f in &a.codex32 {
        let i = f.seed;
        let seed = shape.seeds.get(i).map_or("", |s| s.name.as_str());
        let set = f.id_text();
        let anywhere = strings_at(m, i, &|_| true);
        for &j in &f.indices {
            if !anywhere.contains(&j) {
                out.push(Text::fill(
                    EN.c32_warn_nowhere,
                    &[string_name(j).as_str(), seed],
                ));
            }
        }
        // What a place keeps, through the vaults whose sticks are there.
        let at_place = |p: usize| {
            let vaults: Vec<usize> = m
                .iter()
                .filter(|s| matches!(s.at, At::Place(q) | At::Stick(q, _) if q == p))
                .flat_map(|s| s.holds.iter())
                .filter_map(|(w, _)| match w {
                    What::VaultStick(v) => Some(*v),
                    _ => None,
                })
                .collect();
            strings_at(m, i, &|at| match at {
                At::Place(q) | At::Stick(q, _) => q == p,
                At::Vault(v) => vaults.contains(&v),
                At::Files | At::Software | At::Away => false,
            })
        };
        let need = f.need();
        for p in 0..places {
            let here = at_place(p);
            if (f.k >= 2
                || crate::brk("a_codex32_set_of_the_secret_alone_raises_no_count_warnings"))
                && here.len() >= need
            {
                out.push(Text::fill(
                    EN.c32_warn_place_seed,
                    &[
                        place(p).as_str(),
                        Text::num(here.len() as u64).as_str(),
                        set.as_str(),
                    ],
                ));
            }
        }
        if f.k >= 2 && anywhere.len() >= need {
            for p in 0..places {
                let rest = strings_at(
                    m,
                    i,
                    &|at| !matches!(at, At::Place(q) | At::Stick(q, _) if q == p),
                );
                if rest.len() < need {
                    out.push(Text::fill(
                        EN.c32_warn_lose_place,
                        &[
                            place(p).as_str(),
                            Text::num(need as u64).as_str(),
                            set.as_str(),
                        ],
                    ));
                    break;
                }
            }
        }
        for s in m.iter().filter(|s| matches!(s.at, At::Vault(_))) {
            let At::Vault(v) = s.at else {
                continue;
            };
            let seed_in = s
                .holds
                .iter()
                .any(|(w, _)| matches!(w, What::Seed(x) | What::SeedPassphrase(x) if *x == i));
            let string_in = s.holds.iter().any(|(w, _)| {
                matches!(w, What::Written(c)
                    if c.is(KeyForm::Codex32, Writing::Codex32String, Medium::Paper) && c.seed == i)
            });
            let vault = Text::num((v + 1) as u64);
            if seed_in && string_in {
                out.push(Text::fill(EN.c32_warn_vault_both, &[vault.as_str(), seed]));
            } else if seed_in && f.k >= 2 {
                out.push(Text::fill(EN.c32_warn_vault_whole, &[vault.as_str(), seed]));
            }
        }
        let file = m.iter().any(|s| {
            s.holds.iter().any(|(w, _)| {
                matches!(w, What::Written(c)
                    if c.form == KeyForm::Codex32 && c.medium == Medium::File && c.seed == i)
            })
        });
        if file {
            out.push(Text::fill(EN.c32_warn_file, &[set.as_str()]));
        }
    }
    out
}

/// The forms a placed chip of `t` offers in zone `z`: [`forms_of`], less a codex32 string's
/// Codex32QR where its strings are not 48 characters, the one length the Codex32QR profile has.
pub fn forms_shown(shape: &Shape, a: &Answers, z: Zone, t: Thing) -> Vec<What> {
    let qr = match t {
        Thing::String(i, _) => a.c32(i).is_none_or(|f| f.length == 48),
        _ => true,
    };
    forms_of(shape, z, t)
        .into_iter()
        .filter(|w| qr || !matches!(w, What::Written(c) if c.writing == Writing::Codex32Qr))
        .collect()
}

/// Place `p`'s lines of fact counting codex32 shares: for each seed kept as strings, the
/// distinct indices of its set across the place's zones (its paper, its sticks' files), "1 of 2
/// shares of 9A6A2580 · alone: nothing" while too few, "2 of 2 shares of 9A6A2580: the seed" once
/// enough; a string in a vault whose stick the place keeps counts with that vault's passphrase,
/// as a vault's seed does.
pub fn place_lines(shape: &Shape, a: &Answers, m: &Mapped, p: usize) -> Vec<(Text, AloneKind)> {
    if a.codex32.is_empty() {
        return Vec::new();
    }
    let vaults: Vec<usize> = m
        .map
        .iter()
        .filter(|s| matches!(s.at, At::Stick(q, _) if q == p))
        .flat_map(|s| s.holds.iter())
        .filter_map(|(w, _)| match *w {
            What::VaultStick(v) => Some(v),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    for f in &a.codex32 {
        let Some(seed) = shape.seeds.get(f.seed) else {
            continue;
        };
        let clear = strings_at(&m.map, f.seed, &|at| match at {
            At::Place(q) | At::Stick(q, _) => q == p,
            At::Vault(_) | At::Files | At::Software | At::Away => false,
        });
        let mut with = clear.clone();
        with.extend(strings_at(
            &m.map,
            f.seed,
            &|at| matches!(at, At::Vault(v) if vaults.contains(&v)),
        ));
        with.sort_unstable();
        with.dedup();
        if with.is_empty() {
            continue;
        }
        let need = f.need();
        let whole = |js: &[usize]| js.len() >= need || js.contains(&SECRET);
        let k = Text::num(need as u64);
        out.push(if whole(&clear) {
            (
                Text::fill(
                    EN.c32_place_seed,
                    &[
                        Text::num(clear.len() as u64).as_str(),
                        k.as_str(),
                        seed.name.as_str(),
                    ],
                ),
                AloneKind::SeesBalance,
            )
        } else if whole(&with) {
            (
                Text::fill(
                    EN.c32_place_vault,
                    &[
                        Text::num(with.len() as u64).as_str(),
                        k.as_str(),
                        seed.name.as_str(),
                    ],
                ),
                AloneKind::NeedsVault,
            )
        } else {
            (
                Text::fill(
                    EN.c32_place_nothing,
                    &[
                        Text::num(with.len() as u64).as_str(),
                        k.as_str(),
                        seed.name.as_str(),
                    ],
                ),
                AloneKind::Nothing,
            )
        });
    }
    out
}

/// Place `p`'s lines of fact: what it sees of the balance alone, how near it brings a spend, and
/// the codex32 shares it keeps ([`place_lines`]).
pub fn facts(
    shape: &Shape,
    a: &Answers,
    m: &Mapped,
    p: usize,
    alone: Alone,
) -> Vec<(Text, AloneKind)> {
    let (t, k) = alone.balance_tag();
    let mut v = vec![(Text::of(t), k)];
    v.extend(
        faraday_plan::reach_on(shape, m, p)
            .map(faraday_plan::Reach::tag)
            .map(|(line, kind)| (Text::of(&line), kind)),
    );
    v.extend(place_lines(shape, a, m, p));
    v
}

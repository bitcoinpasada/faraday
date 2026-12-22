//! The board's Seed XOR and SLIP-39 parts: a seed split into a set that exists is a group in the
//! list, its head the set and one chip per part made. A part is paper only: it goes on a place's
//! paper and nowhere else, and reads "Not checked" until its copy typed back here matched. What
//! is here reads the plan it is given.

use faraday_plan::{Answers, Shape};
use faraday_strings::EN;
use faraday_text::Text;

use super::Thing;
use super::codex32::C32Group;
use super::view::Entry;

/// What a part's line reads: where it is kept, and that it was not typed back here.
fn line(count: &Text) -> Text {
    if count.is_empty() {
        Text::of(EN.backups_not_checked)
    } else {
        Text::fill(
            EN.board_part_count,
            &[count.as_str(), EN.backups_not_checked],
        )
    }
}

/// The number of kept old part `fp` of seed `seed` among its old set's parts, from 1 (0 when no
/// old set has it): the one number a kept old part is given.
pub fn old_part_number(a: &Answers, seed: usize, fp: [u8; 4]) -> usize {
    a.old_set_with(seed, fp)
        .and_then(|s| s.parts.iter().position(|f| *f == fp))
        .map_or(0, |j| j + 1)
}

/// The Seed XOR and SLIP-39 groups of the list: each seed here whose key keeps such a set, a
/// chip per part (per share made). `entry` makes a list chip's entry.
pub fn groups(shape: &Shape, a: &Answers, entry: &dyn Fn(Thing) -> Entry) -> Vec<C32Group> {
    let part = |t: Thing, name: Text| {
        let e = entry(t);
        Entry {
            name,
            count: line(&e.count),
            ..e
        }
    };
    let n1 = |n: usize| Text::num((n + 1) as u64);
    let mut out = Vec::new();
    for i in shape.here() {
        let seed = shape.seeds[i].name.as_str();
        if let Some(x) = a.xor(i) {
            out.push(C32Group {
                seed: i,
                head: Text::fill(EN.board_xor_head, &[seed, Text::num(x.n() as u64).as_str()]),
                strings: (0..x.n())
                    .map(|j| {
                        part(
                            Thing::Part(i, j),
                            Text::fill(EN.board_xor_part, &[n1(j).as_str()]),
                        )
                    })
                    .collect(),
            });
        }
        // Each old set whose parts the plan keeps: a group of its own, a chip per part still on
        // the map.
        for x in a.old_sets(i) {
            let chips: Vec<Entry> = x
                .parts
                .iter()
                .map(|&fp| (fp, entry(Thing::Kept(i, fp))))
                .filter(|(_, e)| !e.count.is_empty())
                .map(|(fp, e)| Entry {
                    name: Text::fill(
                        EN.board_xor_old_chip,
                        &[Text::num(old_part_number(a, i, fp) as u64).as_str()],
                    ),
                    ..e
                })
                .collect();
            if !chips.is_empty() {
                out.push(C32Group {
                    seed: i,
                    head: Text::fill(EN.board_xor_old_head, &[seed]),
                    strings: chips,
                });
            }
        }
        if let Some(z) = a.slip39(i) {
            let mut chips = Vec::new();
            for (g, grp) in z.groups.iter().enumerate() {
                for &m in &grp.made {
                    let m = usize::from(m);
                    chips.push(part(
                        Thing::Slip(i, g, m),
                        Text::fill(EN.board_slip39_part, &[n1(g).as_str(), n1(m).as_str()]),
                    ));
                }
            }
            out.push(C32Group {
                seed: i,
                head: Text::fill(
                    EN.board_slip39_head,
                    &[
                        seed,
                        Text::num(u64::from(z.group_threshold)).as_str(),
                        Text::num(z.groups.len() as u64).as_str(),
                    ],
                ),
                strings: chips,
            });
        }
        // Each old SLIP-39 set whose shares the plan keeps: a group of its own, a chip per kept
        // share still on the map.
        for z in a.old_slip39_sets(i) {
            let mut chips = Vec::new();
            for (g, grp) in z.groups.iter().enumerate() {
                for &m in &grp.made {
                    let m = usize::from(m);
                    let e = entry(Thing::SlipKept(i, z.identifier, g, m));
                    if !e.count.is_empty() {
                        chips.push(Entry {
                            name: Text::fill(
                                EN.board_slip39_old_chip,
                                &[n1(g).as_str(), n1(m).as_str()],
                            ),
                            ..e
                        });
                    }
                }
            }
            if !chips.is_empty() {
                out.push(C32Group {
                    seed: i,
                    head: Text::fill(EN.board_slip39_old_head, &[seed]),
                    strings: chips,
                });
            }
        }
    }
    out
}

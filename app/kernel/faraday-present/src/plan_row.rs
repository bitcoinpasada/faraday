//! The backup row of a wallet's chart (`docs/BACKUP-FLOW.md` §18.3, `main`'s `glance`
//! `backup_nodes`): the places of a plan's map with what each keeps, as the wallet's card draws
//! them with their ages and presses, and as the quick paper backup's end card draws them with none.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_board::codex32::place_lines;
use faraday_board::parts::old_part_number;
use faraday_crypto::work::Compute;
use faraday_kernel::session::WalletView;
use faraday_organisms::chart::{ChartModel, Direction, LineLook, LineModel, NodeModel, Source};
use faraday_organisms::{Offered, Role, Shown};
use faraday_plan::{
    AloneKind, Answers, At, Follows, Mapped, Mark, Note, Shape, Tag, What, alone_on, follows_on,
    is_part,
};
use faraday_strings::{EN, Strings};
use faraday_text::{Text, text};

/// A thing a place of the plan keeps, with what the plan's notes say of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// What it is.
    pub what: What,
    /// Its mark: lost, exposed, or a SeedQR drawn in part (the plan's own).
    pub mark: Option<Mark>,
    /// Its last check as the notes keep it: `None` never, empty with no date.
    pub checked: Option<String>, // public text: a date the plan keeps
    /// The name of a kept old Seed XOR part or SLIP-39 share, with the number Back up and its
    /// board give it (`docs/BACKUP-FLOW.md` §17.26); `None` for anything else.
    old: Option<Text>,
}

impl Kept {
    /// What it is called on the chart.
    #[must_use]
    pub fn label(&self, shape: &Shape, medium_cap: &str) -> Text {
        match &self.old {
            Some(name) => name.clone(),
            None => self.what.label(shape, medium_cap),
        }
    }
}

/// A node of the backup row: one place, vault, the files, the software or a seed on its own
/// device, as the plan's map has it with each place's sticks folded into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    /// Where.
    pub at: At,
    /// The tag of what it keeps: the most secret thing's, a vault's sealed.
    pub tag: Tag,
    /// What it keeps.
    pub things: Vec<Kept>,
    /// What it gives whoever finds it alone; `None` for a seed on its own device.
    pub alone: Option<(Text, AloneKind)>,
}

/// A wallet's backup as an open vault's plan record keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    /// The shape the plan was read against: the names of its seeds.
    pub shape: Shape,
    /// The fingerprint of each seed of the plan, in its order.
    pub seeds: Vec<Fingerprint>,
    /// The places, vaults, files and software of the plan's map.
    pub spots: Vec<Spot>,
    /// The name the plan keeps for each place, by number; empty where none is kept.
    pub places: Vec<Text>,
    /// The name the plan's notes keep for each vault.
    pub vaults: Vec<(usize, Text)>,
    /// The date each key's holder last said its backup was checked; empty with no date.
    pub keys: Vec<([u8; 4], Text)>,
    /// What follows from all that is marked lost or exposed; `None` while nothing is.
    pub follows: Option<Follows>,
}

impl Backup {
    /// The name of place `p`: the one the plan keeps, else none.
    #[must_use]
    pub fn place_name(&self, p: usize) -> Option<&str> {
        self.places
            .get(p)
            .map(|n| n.trim())
            .filter(|n| !n.is_empty())
    }

    /// The node at `at`.
    #[must_use]
    pub fn spot(&self, at: At) -> Option<&Spot> {
        self.spots.iter().find(|s| s.at == at)
    }

    /// The last date the holder of key `fp` said its backup was checked.
    #[must_use]
    pub fn key_checked(&self, fp: [u8; 4]) -> Option<&Text> {
        self.keys
            .iter()
            .rev()
            .find(|(f, _)| *f == fp)
            .map(|(_, d)| d)
    }

    /// The name of vault `v`: the one the plan's notes keep, else none.
    #[must_use]
    pub fn vault_name(&self, v: usize) -> Option<&str> {
        self.vaults
            .iter()
            .rev()
            .find(|(u, n)| *u == v && !n.trim().is_empty())
            .map(|(_, n)| n.trim())
    }
}

/// The tag a place shows: its most secret thing's.
fn worst(holds: &[(What, Tag)]) -> Tag {
    let rank = |t: Tag| match t {
        Tag::Public | Tag::PublicText => 0,
        Tag::Sealed => 1,
        Tag::Secret => 2,
    };
    holds
        .iter()
        .map(|(_, t)| *t)
        .max_by_key(|t| rank(*t))
        .unwrap_or(Tag::Public)
}

/// The name of `what` where it is an old part or share the plan `a` still keeps: "Seed 1: Old
/// part 2 · still kept".
fn old_name(shape: &Shape, a: &Answers, what: What) -> Option<Text> {
    let (seed, chip) = match what {
        What::XorKept(i, fp) => {
            let n = Text::num(old_part_number(a, i, fp) as u64);
            (i, Text::fill(EN.board_xor_old_chip, &[n.as_str()]))
        }
        What::Slip39Kept(i, _, g, m) => {
            let (g, m) = (Text::num(g as u64 + 1), Text::num(m as u64 + 1));
            let chip = Text::fill(EN.board_slip39_old_chip, &[g.as_str(), m.as_str()]);
            (i, chip)
        }
        _ => return None,
    };
    let seed = shape.seeds.get(seed).map_or("?", |s| s.name.as_str());
    Some(Text::fill(EN.glance_xor_old_part, &[seed, chip.as_str()]))
}

/// What the node at `at` gives whoever finds it alone (`main`'s chart): a vault is sealed; a
/// place that gives nothing but keeps codex32 shares says how many.
fn found_alone(shape: &Shape, a: &Answers, m: &Mapped, at: At) -> Option<(Text, AloneKind)> {
    match at {
        At::Vault(_) => return Some((Text::of(EN.glance_sealed), AloneKind::Sealed)),
        At::Away => return None,
        At::Place(_) | At::Stick(..) | At::Files | At::Software => {}
    }
    let found = alone_on(shape, a, m, at);
    if let (At::Place(p), AloneKind::Nothing) = (at, found.kind())
        && let Some(shares) = place_lines(shape, a, m, p).into_iter().next()
    {
        return Some(shares);
    }
    Some((Text::of(found.text()), found.kind()))
}

/// Costs a map of the plan. The backup the plan's answers `a` and notes give, of shape `shape`.
#[must_use]
pub fn mapped(
    c: &Compute,
    (shape, seeds): (Shape, Vec<Fingerprint>),
    a: &Answers,
    places: Vec<Text>,
    notes: &[Note],
) -> Backup {
    let m = Mapped::of(c, &shape, a);
    let map = faraday_plan::with_parts(&m.places, a);
    let spots = map
        .iter()
        .map(|spot| {
            let things = spot
                .holds
                .iter()
                .map(|&(what, _)| {
                    // A SeedQR drawn in part is marked so by the plan itself.
                    let mark = if is_part(a, spot.at, what) {
                        Some(Mark::Part)
                    } else {
                        notes.iter().rev().find_map(|n| match n {
                            Note::Marked(at, w, m) if *at == spot.at && *w == what => Some(*m),
                            _ => None,
                        })
                    };
                    let checked = notes.iter().rev().find_map(|n| match n {
                        Note::Checked(at, w, d) if *at == spot.at && *w == what => {
                            Some(String::from(d.as_str())) // public text: a date the plan keeps
                        }
                        _ => None,
                    });
                    Kept {
                        what,
                        mark,
                        checked,
                        old: old_name(&shape, a, what),
                    }
                })
                .collect();
            Spot {
                at: spot.at,
                tag: if matches!(spot.at, At::Vault(_)) {
                    Tag::Sealed
                } else {
                    worst(&spot.holds)
                },
                things,
                alone: found_alone(&shape, a, &m, spot.at),
            }
        })
        .collect();
    let vaults = notes
        .iter()
        .filter_map(|n| match n {
            Note::VaultName(v, name) => Some((*v, name.clone())),
            _ => None,
        })
        .collect();
    let keys = notes
        .iter()
        .filter_map(|n| match n {
            Note::KeyChecked(fp, d) => Some((*fp, d.clone())),
            _ => None,
        })
        .collect();
    let marks: Vec<(At, What, Mark)> = notes
        .iter()
        .filter_map(|n| match n {
            Note::Marked(at, w, m) => Some((*at, *w, *m)),
            _ => None,
        })
        .collect();
    let follows = (!marks.is_empty()).then(|| follows_on(&shape, a, &m, &marks));
    Backup {
        shape,
        seeds,
        spots,
        places,
        vaults,
        keys,
        follows,
    }
}

/// The name a node of the backup row goes by: the place's or the vault's name the plan keeps,
/// else its number.
#[must_use]
pub fn spot_name(b: &Backup, at: At, medium_cap: &str, s: &Strings) -> Text {
    match at {
        At::Place(p) | At::Stick(p, _) => b.place_name(p).map_or_else(
            || Text::fill(s.glance_place, &[&text!("{}", p + 1)]),
            Text::of,
        ),
        At::Vault(v) => b.vault_name(v).map_or_else(
            || Text::fill(s.glance_vault, &[&text!("{}", v + 1)]),
            Text::of,
        ),
        At::Files => Text::fill(s.glance_of_files, &[medium_cap]),
        At::Software => Text::of(s.glance_watch_only_software),
        At::Away => Text::of(s.glance_on_its_own_device),
    }
}

/// The nodes of the backup row the chart draws: a seed on its own device is a cosigner's to keep,
/// with no node, once any key of the wallet is held here (`main`'s chart).
#[must_use]
pub fn drawn<'b>(b: &'b Backup, policy: &WalletPolicy, loaded: &[Fingerprint]) -> Vec<&'b Spot> {
    let any_here = policy
        .keys()
        .iter()
        .any(|k| k.fingerprint().is_some_and(|f| loaded.contains(&f)));
    b.spots
        .iter()
        .filter(|spot| !(spot.at == At::Away && any_here))
        .collect()
}

/// How what a node gives alone reads (`main`'s chart): spending in the clear is a warning, a
/// vault's seal the accent, nothing at all is good.
fn alone_role(kind: AloneKind) -> Role {
    match kind {
        AloneKind::CanSpend => Role::Warning,
        AloneKind::Nothing => Role::Ok,
        AloneKind::Sealed | AloneKind::NeedsVault => Role::Primary,
        AloneKind::SeesBalance => Role::OnSurfaceVariant,
    }
}

/// The nodes of `spots`, the row's drawn ones: under each name what `each` gives first (its age,
/// where the caller keeps one), then what the place keeps, a thing marked lost or exposed struck
/// through, then what it gives whoever finds it alone; the node's press is `each`'s too.
#[must_use]
pub fn nodes<'s, A>(
    b: &Backup,
    spots: &[&Spot],
    medium_cap: &str,
    s: &'s Strings,
    each: impl Fn(&Spot) -> (Option<LineModel<'s, A>>, Option<Offered<A>>),
) -> Vec<NodeModel<'s, A>> {
    spots
        .iter()
        .map(|spot| {
            let (first, press) = each(spot);
            let mut lines: Vec<_> = first.into_iter().collect();
            if spot.things.is_empty() {
                lines.push(LineModel::body(
                    Shown::plain(s.glance_nothing),
                    Role::OnSurfaceVariant,
                ));
            }
            for t in &spot.things {
                let mut line =
                    LineModel::body(Shown::made(t.label(&b.shape, medium_cap)), Role::OnSurface);
                if let Some(m) = t.mark {
                    line.mark = Some((Shown::plain(m.label()), Role::Warning.paint()));
                    line.struck = matches!(m, Mark::Lost | Mark::Exposed);
                }
                lines.push(line);
            }
            if let Some((text, kind)) = &spot.alone {
                lines.push(LineModel::label(
                    Shown::made(text.clone()),
                    alone_role(*kind),
                ));
            }
            NodeModel {
                title: Shown::made(spot_name(b, spot.at, medium_cap, s)),
                tag: Some((
                    Shown::plain(spot.tag.label()),
                    Role::OnSurfaceVariant.paint(),
                )),
                lines,
                button: None,
                press,
                tick: None,
            }
        })
        .collect()
}

/// Each key held here (`loaded`), in its own colour, to the nodes of `spots` that keep its seed.
#[must_use]
pub fn sources(
    b: &Backup,
    spots: &[&Spot],
    policy: &WalletPolicy,
    loaded: &[Fingerprint],
) -> Vec<Source> {
    let mut sources = Vec::new();
    let mut held = 0;
    for (k, key) in policy.keys().iter().enumerate() {
        let Some(fp) = key.fingerprint().filter(|f| loaded.contains(f)) else {
            continue;
        };
        let to: Vec<(usize, usize)> = spots
            .iter()
            .enumerate()
            .filter(|(_, spot)| {
                spot.things.iter().any(|t| {
                    t.what
                        .seed_index()
                        .and_then(|i| b.seeds.get(i))
                        .is_some_and(|f| *f == fp)
                })
            })
            .map(|(j, _)| (2, j))
            .collect();
        if !to.is_empty() {
            sources.push(Source {
                from: (1, k),
                to,
                look: LineLook::key(held, false, false),
            });
        }
        held += 1;
    }
    sources
}

/// The chart of a wallet just backed up, with no press on it: the wallet, its keys and the backup
/// `b` (`main`'s `draw_with` on the end card). The wallet's own page has the one that takes presses.
#[must_use]
pub fn chart<'s, A>(
    b: &Backup,
    w: &WalletView,
    loaded: &[Fingerprint],
    medium_cap: &str,
    s: &'s Strings,
) -> ChartModel<'s, A> {
    let node = |title: Text, lines| NodeModel {
        title: Shown::made(title),
        tag: None,
        lines,
        button: None,
        press: None,
        tick: None,
    };
    let wallet = node(
        w.name.clone(),
        vec![LineModel::body(
            Shown::made(Text::of(&format!("#{}", w.policy.checksum()))), // public text: a wallet policy's checksum
            Role::OnSurfaceVariant,
        )],
    );
    let policy_keys = w.policy.keys();
    let keys: Vec<_> = policy_keys
        .iter()
        .enumerate()
        .map(|(i, key)| {
            let fp = key.fingerprint();
            let here = fp.is_some_and(|f| loaded.contains(&f));
            let yours = if policy_keys.len() == 1 {
                s.mscheck_yours_single
            } else {
                s.mscheck_yours
            };
            let lines = here
                .then(|| LineModel::label(Shown::plain(yours), Role::Ok))
                .into_iter()
                .collect();
            let fp = fp.map_or_else(Text::new, |f| text!("{f}"));
            node(
                Text::fill(s.glance_key_fingerprint, &[&text!("{}", i + 1), &fp]),
                lines,
            )
        })
        .collect();
    let spots = drawn(b, &w.policy, loaded);
    let mut all = vec![Source {
        from: (0, 0),
        to: (0..keys.len()).map(|k| (1, k)).collect(),
        look: LineLook::WALLET,
    }];
    all.extend(sources(b, &spots, &w.policy, loaded));
    ChartModel {
        direction: Direction::WalletFirst,
        rows: [
            vec![wallet],
            keys,
            nodes(b, &spots, medium_cap, s, |_| (None, None)),
        ],
        sources: all,
    }
}

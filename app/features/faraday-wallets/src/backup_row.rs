//! The wallet chart's backup row as an open vault's plan keeps it (`docs/BACKUP-FLOW.md` §18.3,
//! `main`'s `glance` `backup_nodes`): each place of the plan's map with what it keeps, the marks
//! and the dates of the checks the plan's notes keep on each thing. Read as the wallet came, as
//! the keys held here changed and as the open vaults changed, never as the chart is drawn; the
//! ages are worked out from the dates as the chart is drawn, so a day passing moves them.
//!
//! The shape the plan is read against is the backup's (`faraday-backup`'s `shape_of`), made
//! here again: one feature does not name another.

use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_bip::policy::{Template, WalletPolicy};
use faraday_board::codex32::place_lines;
use faraday_board::parts::old_part_number;
use faraday_crypto::work::Compute;
use faraday_kernel::View;
use faraday_kernel::session::WaitingItem;
use faraday_plan::kept::{Described, answers_in_order, note_in_order, reads_for};
use faraday_plan::{
    AloneKind, Answers, At, Follows, Item, Mapped, Mark, Note, Seed, Shape, Tag, What, alone_on,
    checklist_on, follows_on, is_part,
};
use faraday_strings::EN;
use faraday_text::{Text, text};
use faraday_vault::records::{field, kind};

/// A thing a place of the plan keeps, with what the plan's notes say of it.
pub(crate) struct Kept {
    /// What it is.
    pub(crate) what: What,
    /// Its mark: lost, exposed, or a SeedQR drawn in part (the plan's own).
    pub(crate) mark: Option<Mark>,
    /// Its last check as the notes keep it: `None` never, empty with no date.
    pub(crate) checked: Option<String>, // public text: a date the plan keeps
    /// The name of a kept old Seed XOR part or SLIP-39 share, with the number Back up and its
    /// board give it (`docs/BACKUP-FLOW.md` §17.26); `None` for anything else.
    old: Option<Text>,
}

impl Kept {
    /// What it is called on the chart.
    pub(crate) fn label(&self, shape: &Shape, medium_cap: &str) -> Text {
        match &self.old {
            Some(name) => name.clone(),
            None => self.what.label(shape, medium_cap),
        }
    }
}

/// A node of the backup row: one place, vault, the files, the software or a seed on its own
/// device, as the plan's map has it with each place's sticks folded into it.
pub(crate) struct Spot {
    /// Where.
    pub(crate) at: At,
    /// The tag of what it keeps: the most secret thing's, a vault's sealed.
    pub(crate) tag: Tag,
    /// What it keeps.
    pub(crate) things: Vec<Kept>,
    /// What it gives whoever finds it alone; `None` for a seed on its own device.
    pub(crate) alone: Option<(Text, AloneKind)>,
}

/// A wallet's backup as an open vault's plan record keeps it.
pub(crate) struct Backup {
    /// The shape the plan was read against: the names of its seeds.
    pub(crate) shape: Shape,
    /// The fingerprint of each seed of the plan, in its order.
    pub(crate) seeds: Vec<Fingerprint>,
    /// The places, vaults, files and software of the plan's map.
    pub(crate) spots: Vec<Spot>,
    /// The name the plan keeps for each place, by number; empty where none is kept.
    pub(crate) places: Vec<Text>,
    /// The name the plan's notes keep for each vault.
    pub(crate) vaults: Vec<(usize, Text)>,
    /// The date each key's holder last said its backup was checked; empty with no date.
    pub(crate) keys: Vec<([u8; 4], Text)>,
    /// What follows from all that is marked lost or exposed; `None` while nothing is.
    pub(crate) follows: Option<Follows>,
    /// What the plan's checklist asks for: a way to an item is offered only where it is on it.
    pub(crate) items: Vec<Item>,
}

impl Backup {
    /// The place among the plan's seeds of the key with this fingerprint, where the key is here.
    pub(crate) fn seed_here(&self, fp: [u8; 4]) -> Option<usize> {
        let i = self.seeds.iter().position(|f| f.0 == fp)?;
        self.shape.seeds.get(i)?.here.then_some(i)
    }

    /// The name of place `p`: the one the plan keeps, else none.
    pub(crate) fn place_name(&self, p: usize) -> Option<&str> {
        self.places
            .get(p)
            .map(|n| n.trim())
            .filter(|n| !n.is_empty())
    }

    /// The node at `at`.
    pub(crate) fn spot(&self, at: At) -> Option<&Spot> {
        self.spots.iter().find(|s| s.at == at)
    }

    /// The last date the holder of key `fp` said its backup was checked.
    pub(crate) fn key_checked(&self, fp: [u8; 4]) -> Option<&Text> {
        self.keys
            .iter()
            .rev()
            .find(|(f, _)| *f == fp)
            .map(|(_, d)| d)
    }

    /// The name of vault `v`: the one the plan's notes keep, else none.
    pub(crate) fn vault_name(&self, v: usize) -> Option<&str> {
        self.vaults
            .iter()
            .rev()
            .find(|(u, n)| *u == v && !n.trim().is_empty())
            .map(|(_, n)| n.trim())
    }
}

/// The wallet's seeds, one for each distinct fingerprint of its keys, in the order the keys come.
fn seed_fingerprints(policy: &WalletPolicy) -> Vec<Fingerprint> {
    let mut fps: Vec<Fingerprint> = Vec::new();
    for fp in policy.keys().iter().filter_map(|k| k.fingerprint()) {
        if !fps.contains(&fp) {
            fps.push(fp);
        }
    }
    fps
}

/// Whether the session holds a key of seed `fp` the backup can place: one with words (BIP-39's or
/// Electrum's), or whose seed is a codex32, Seed XOR or SLIP-39 set it knows.
fn kept_key<'a>(view: &'a View<'_>, fp: Fingerprint) -> Option<&'a faraday_keys::KeyInfo> {
    view.session.keys().find(fp).filter(|k| {
        k.has_words()
            || k.electrum.is_some()
            || k.codex32.is_some()
            || k.xor.is_some()
            || k.slip39.is_some()
    })
}

/// Whether the session holds the key of seed `fp` for its backup.
fn held_for_backup(view: &View<'_>, fp: Fingerprint) -> bool {
    view.session.waiting().iter().any(|w| {
        matches!(w, WaitingItem::Held(id)
            if view.session.key(*id).is_some_and(|k| k.held && k.fingerprint == fp))
    })
}

/// Whether the wallet's seed alone gives it back: one plain Native SegWit key at account 0.
fn seed_alone_gives(policy: &WalletPolicy, network: Network) -> bool {
    if policy.silent().is_some() {
        return false;
    }
    let Template::Single { script } = policy.template() else {
        return false;
    };
    let [key] = policy.keys() else {
        return false;
    };
    let Some(path) = key.path() else {
        return false;
    };
    let path = Text::replaced(&text!("{path}"), "h", "'");
    let standard = match network {
        Network::Mainnet => "84'/0'/0'",
        Network::Testnet | Network::Signet | Network::Regtest => "84'/1'/0'",
    };
    script == ScriptType::NativeSegwit && path.trim_start_matches("m/") == standard
}

/// What wallet `policy`'s plan is for, as the backup reads it: its quorum, its seeds and whether
/// its description splits.
pub(crate) fn shape_of(view: &View<'_>, policy: &WalletPolicy) -> (Shape, Vec<Fingerprint>) {
    let fps = seed_fingerprints(policy);
    let keys = view.session.keys();
    let seeds: Vec<Seed> = fps
        .iter()
        .map(|&fp| {
            let key = kept_key(view, fp);
            // An Electrum key's extension is its passphrase line (`docs/KEY-FORMS.md` §8.4).
            let extension = keys.position(fp).is_some_and(|i| keys.has_extension(i));
            Seed {
                name: Text::from_utf8_lossy(&fp.to_hex()),
                here: key.is_some(),
                shares: key.is_none() && keys.find(fp).is_some(),
                passphrase: key.is_some_and(|k| k.has_passphrase) || extension,
                electrum: key.is_some_and(|k| k.electrum.is_some()),
            }
        })
        .collect();
    let (m, paths) = faraday_kernel::session::spend_ways(policy, &fps);
    let distinct = fps.len();
    let shape = Shape {
        paths,
        m: m.clamp(1, seeds.len().max(1)),
        keys: policy.keys().len().max(1),
        seeds,
        splits: matches!(policy.template(), Template::Multi { sorted: true, .. })
            && distinct == policy.keys().len(),
        vaults: 0,
        seed_alone_fails: !seed_alone_gives(policy, view.mode.network),
        text_files: policy
            .silent()
            .is_some_and(|r| held_for_backup(view, r.fingerprint)),
        silent: policy.silent().is_some(),
        said: false,
    };
    (shape, fps)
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

/// The backup the plan's answers `a` and notes give, of shape `shape`.
fn mapped(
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
    let items = checklist_on(&shape, a, &m);
    Backup {
        items,
        shape,
        seeds,
        spots,
        places,
        vaults,
        keys,
        follows,
    }
}

/// Costs a parse of each plan record of each open vault and a map of the plan read. The backup
/// the first plan record of an open vault that reads for `policy` keeps; `None` where no open
/// vault keeps one, or where none reads against the keys held here.
pub(crate) fn read(view: &View<'_>, c: &Compute, policy: &WalletPolicy) -> Option<Backup> {
    // A silent payments wallet's chart has no backup row (`main`'s chart).
    if policy.silent().is_some() {
        return None;
    }
    let store = view.vaults.open();
    let mut shape = None;
    for vault in store.ids() {
        for (_, r) in store.records(vault).of(kind::PLAN) {
            let Some(d) = r
                .public_text(field::PLAN_WALLET)
                .and_then(|t| Described::read(c, t))
            else {
                continue;
            };
            if !d.is_of(policy) {
                continue;
            }
            let answers = r.public_text(field::PLAN_ANSWERS);
            if !reads_for(&d, answers, policy) {
                continue;
            }
            let (s, fps) = &*shape.get_or_insert_with(|| shape_of(view, policy));
            let Some(a) = answers
                .and_then(|t| answers_in_order(&d, t, policy))
                .and_then(|t| Answers::from_text(s, &t))
            else {
                continue;
            };
            let places = r
                .public_all(field::PLAN_PLACE)
                .map(Text::from_utf8_lossy)
                .collect();
            let notes: Vec<Note> = r
                .public_all(field::PLAN_NOTE)
                .filter_map(|line| {
                    note_in_order(&d, &Text::from_utf8_lossy(line), policy, s.seeds.len())
                })
                .collect();
            return Some(mapped(c, (s.clone(), fps.clone()), &a, places, &notes));
        }
    }
    None
}

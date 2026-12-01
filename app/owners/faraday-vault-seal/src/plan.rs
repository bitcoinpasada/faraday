//! A backup plan kept in an open vault (`docs/WALLETS.md` §5): the record that holds a wallet's
//! plan, built from the answers, written over the one the wallet had, and taken out. The store is
//! the vault composite's, so these are plain functions that take it, as `lock` is; the caller
//! counts a vault changed where a function says it wrote. What is read of a record that came
//! from a stick (its wallet, its answers, its notes) is `faraday_plan::kept`, which refuses
//! rather than panics; `main`'s `vault/plan_store.rs` (`plan_refused`, `plan_record`,
//! `plan_extras_of`, `plan_forget`, `plan_take`, `plan_restore`).

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_keys::fp_text;
use faraday_keys::vault::{OpenVaults, Room, Staged, VaultId};
use faraday_plan::kept::{Described, answers_in_order, reads_for};
use faraday_plan::{Answers, Note, Shape, place_map, text::with_seals};
use faraday_strings::{EN, fill};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

/// What a plan is written from.
pub struct PlanSource<'a> {
    /// The wallet the plan is for, as the vault keeps it (`PLAN_WALLET`).
    pub wallet_text: &'a str,
    /// The wallet's policy.
    pub policy: &'a WalletPolicy,
    /// The fingerprints of the keys made here with their backup pending.
    pub held: Vec<faraday_bip::keys::Fingerprint>,
    /// The plan's shape for the wallet.
    pub shape: Shape,
    /// The medium files move on, as the map names it ("USB sticks of files").
    pub medium: &'a str,
    /// The answers.
    pub answers: &'a Answers,
    /// The places' names.
    pub names: &'a [String],
    /// Work a later plan dropped, kept on the map as what it is.
    pub extras: &'a [String],
    /// The notes on the map, or those the record kept.
    pub notes: Option<&'a [Note]>,
}

/// The plan records of the wallet `policy` that open vault `id` holds, read: each place, its
/// record and the wallet it was kept for. A record whose wallet does not read is not one.
fn kept<'a>(
    store: &'a OpenVaults,
    c: &Compute,
    id: VaultId,
) -> Vec<(usize, faraday_keys::vault::RecordView<'a>, Described)> {
    store
        .records(id)
        .of(kind::PLAN)
        .filter_map(|(i, r)| {
            let d = Described::read(c, r.public_text(field::PLAN_WALLET)?)?;
            Some((i, r, d))
        })
        .collect()
}

/// Costs a parse per plan record. The places of the plan records open vault `id` keeps for the
/// wallet `w` (in whichever way its description was written).
pub fn ours(store: &OpenVaults, c: &Compute, id: VaultId, w: &WalletPolicy) -> Vec<usize> {
    kept(store, c, id)
        .into_iter()
        .filter(|(_, _, d)| d.is_of(w))
        .map(|(i, _, _)| i)
        .collect()
}

/// Costs a parse per plan record. Whether open vault `id` keeps a plan record of `w` for the
/// other key order that `w` does not read (its shares hold the other order's keys): nothing is
/// written over it.
pub fn refused(store: &OpenVaults, c: &Compute, id: VaultId, w: &WalletPolicy) -> bool {
    kept(store, c, id).iter().any(|(_, r, d)| {
        d.is_of(w) && !d.same_keys(w) && !reads_for(d, r.public_text(field::PLAN_ANSWERS), w)
    })
}

/// A plan record built for an open vault, with where the one it replaces stands.
pub struct Built {
    /// The record to write.
    pub record: Record,
    /// The places of the plan records the wallet already has there.
    pub ours: Vec<usize>,
    /// A record among `ours` is kept for the other key order and does not read for the wallet:
    /// nothing is written over it.
    pub refused: bool,
}

/// Costs what `place_map` costs and a parse per plan record. The plan record for `src` in open
/// vault `id`; `None` where the vault is not open or the record it kept is the same.
pub fn build(store: &OpenVaults, c: &Compute, id: VaultId, src: &PlanSource<'_>) -> Option<Built> {
    store.facts(id)?;
    let (answers, shape, w) = (src.answers, &src.shape, src.policy);
    let mut text = answers.to_text();
    for fp in &src.held {
        text.push_str(&format!("held {}\n", &*fp_text(*fp)));
    }
    let all = kept(store, c, id);
    let refused = all.iter().any(|(_, r, d)| {
        d.is_of(w) && !d.same_keys(w) && !reads_for(d, r.public_text(field::PLAN_ANSWERS), w)
    });
    let ours: Vec<usize> = all
        .iter()
        .filter(|(_, _, d)| d.is_of(w))
        .map(|(i, _, _)| *i)
        .collect();
    let seals = ours
        .iter()
        .filter_map(|i| store.records(id).get(*i))
        .filter_map(|r| {
            r.public_text(field::PLAN_ANSWERS)
                .map(faraday_plan::text::seals_in)
        })
        .next()
        .unwrap_or_default();
    let text = with_seals(&text, &seals);
    let mut record = Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, src.wallet_text.as_bytes())
        .with(field::PLAN_ANSWERS, text.as_bytes());
    for p in 0..answers.places {
        let name = src.names.get(p).map_or("", |n| n.trim());
        record.push(field::PLAN_PLACE, name.as_bytes());
    }
    for spot in place_map(c, shape, answers) {
        let at = match spot.at {
            // The map's field names a place by number only; the name itself lives in field 3.
            faraday_plan::At::Place(p) | faraday_plan::At::Stick(p, _) => {
                fill(EN.plan_store_place, &[&(p + 1).to_string()])
            }
            faraday_plan::At::Vault(v) => String::from(&*answers.vault_name(shape, v)),
            faraday_plan::At::Files => fill(EN.plan_store_of_files, &[src.medium]),
            faraday_plan::At::Software => EN.plan_store_watch_only.to_string(),
            faraday_plan::At::Away => EN.plan_store_on_its_own.to_string(),
        };
        let holds: Vec<String> = spot
            .holds
            .iter()
            .map(|(h, _)| String::from(&*h.label(shape, src.medium)))
            .collect();
        record.push(
            field::PLAN_HOLDS,
            format!("{at}: {}", holds.join(", ")).as_bytes(),
        );
    }
    for line in src.extras {
        record.push(field::PLAN_HOLDS, line.as_bytes());
    }
    // The notes on the map: those given, else those the record kept, in this wallet's seed
    // numbers whatever order the key was in when they were kept.
    let notes: Vec<Text> = match src.notes {
        Some(n) => n.iter().map(Note::to_text).collect(),
        None => all
            .iter()
            .filter(|(i, _, _)| ours.contains(i))
            .flat_map(|(_, r, d)| {
                r.public_all(field::PLAN_NOTE)
                    .filter_map(|b| {
                        let line = Text::from_utf8_lossy(b);
                        if d.same_keys(w) {
                            return Some(line);
                        }
                        faraday_plan::kept::note_in_order(d, &line, w, usize::MAX)
                            .map(|n| n.to_text())
                    })
                    .collect::<Vec<_>>()
            })
            .collect(),
    };
    for n in &notes {
        record.push(field::PLAN_NOTE, n.as_bytes());
    }
    let unchanged = store
        .records(id)
        .iter()
        .any(|(i, r)| ours.contains(&i) && r.same_fields(&record));
    if unchanged {
        return None;
    }
    Some(Built {
        record,
        ours,
        refused,
    })
}

/// Why a plan was not written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSaved {
    /// The vault is not open, is read-only or is sealing.
    Locked,
    /// A record it keeps is for the other key order and does not read for the wallet: nothing is
    /// written over it.
    OtherOrder,
    /// The new record does not fit: the one it kept stays.
    NoRoom,
    /// The vault keeps no plan of the wallet for a note to be added to.
    NoPlan,
}

/// What a save did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    /// The vault already keeps this record.
    Kept,
    /// The record was written (the vault changed).
    Written,
}

/// Costs what `build` costs, and the room check. Writes the plan for `src` into open vault `id`
/// over the one the wallet kept there: the old record is taken out first and put back when the
/// new one does not fit. A vault that changed is counted by the caller.
pub fn save(
    store: &mut OpenVaults,
    c: &Compute,
    id: VaultId,
    src: &PlanSource<'_>,
) -> Result<Saved, NotSaved> {
    if store.facts(id).is_none() || store.is_locked(id) || store.read_only(id).is_some() {
        return Err(NotSaved::Locked);
    }
    let Some(built) = build(store, c, id, src) else {
        return Ok(Saved::Kept);
    };
    if built.refused {
        return Err(NotSaved::OtherOrder);
    }
    let staged = Staged::Made(built.record);
    if store.fit(c, id, &built.ours, &[&staged]) != Room::Fits {
        return Err(NotSaved::NoRoom);
    }
    take(store, id, &built.ours);
    store.insert(id, staged).ok_or(NotSaved::Locked)?;
    Ok(Saved::Written)
}

/// Costs a parse per plan record. Open vault `id` no longer keeps a plan for `w`, which the
/// person left it out of: the records it kept for the wallet go, unless they are for the other
/// key order `w` does not read. Whether any went.
pub fn forget(store: &mut OpenVaults, c: &Compute, id: VaultId, w: &WalletPolicy) -> bool {
    if store.facts(id).is_none()
        || store.is_locked(id)
        || store.read_only(id).is_some()
        || refused(store, c, id, w)
    {
        return false;
    }
    let ours = ours(store, c, id, w);
    !ours.is_empty() && take(store, id, &ours) > 0
}

/// Takes the plan records at `ours` out of vault `id`; how many went.
fn take(store: &mut OpenVaults, id: VaultId, ours: &[usize]) -> usize {
    if ours.is_empty() {
        return 0;
    }
    // `remove_where` asks each record once, in order: the count is the record's place before
    // any went (its own place shifts).
    let mut seen = 0;
    store.remove_where(id, |_| {
        seen += 1;
        ours.contains(&(seen - 1))
    })
}

/// Costs what `place_map` costs and a parse per plan record. The lines open vault `id`'s plan
/// record of `w` holds besides its places' own: work a later plan dropped
/// ([`PlanSource::extras`]), the record having been made from `answers`.
pub fn extras_of(
    store: &OpenVaults,
    c: &Compute,
    id: VaultId,
    w: &WalletPolicy,
    shape: &Shape,
    answers: &Answers,
) -> Vec<Text> {
    kept(store, c, id)
        .into_iter()
        .find(|(_, r, d)| d.is_of(w) && reads_for(d, r.public_text(field::PLAN_ANSWERS), w))
        .map(|(_, r, d)| {
            // The spots the record itself was made with, else the given plan's.
            let own = r
                .public_text(field::PLAN_ANSWERS)
                .and_then(|t| answers_in_order(&d, t, w))
                .and_then(|t| Answers::from_text(shape, &t));
            let spots = place_map(c, shape, own.as_ref().unwrap_or(answers)).len();
            r.public_all(field::PLAN_HOLDS)
                .skip(spots)
                .map(Text::from_utf8_lossy)
                .collect()
        })
        .unwrap_or_default()
}

/// Costs a parse per plan record and a fit check. The chart's change to the notes of the plan
/// open vault `id` keeps for `w`: the record is written again with the notes after it, nothing
/// else of it touched. A plan for the other key order is not edited; the vault changed where it
/// says `Written`.
pub fn edit_notes(
    store: &mut OpenVaults,
    c: &Compute,
    id: VaultId,
    w: &WalletPolicy,
    edit: &faraday_kernel::vaults::NoteEdit,
) -> Result<Saved, NotSaved> {
    use faraday_kernel::vaults::NoteEdit;
    if store.facts(id).is_none() || store.is_locked(id) || store.read_only(id).is_some() {
        return Err(NotSaved::Locked);
    }
    let all = kept(store, c, id);
    let ours: Vec<usize> = all
        .iter()
        .filter(|(_, _, d)| d.is_of(w))
        .map(|(i, _, _)| *i)
        .collect();
    let Some((_, base, d)) = all.iter().find(|(_, _, d)| d.is_of(w)) else {
        return Err(NotSaved::NoPlan);
    };
    if !d.same_keys(w) {
        return Err(NotSaved::OtherOrder);
    }
    let mut record = Record::new(kind::PLAN);
    let mut notes: Vec<(Text, Option<Note>)> = Vec::new();
    for (number, bytes) in base.public_fields() {
        if number == field::PLAN_NOTE {
            let line = Text::from_utf8_lossy(bytes);
            let note = Note::from_text(&line, usize::MAX);
            notes.push((line, note));
        } else {
            record.push(number, bytes);
        }
    }
    let mut add: Vec<Note> = Vec::new();
    match edit {
        NoteEdit::Check { things, date } => {
            for &(at, what) in things {
                notes.retain(
                    |(_, n)| !matches!(n, Some(Note::Checked(a, x, _)) if *a == at && *x == what),
                );
                add.push(Note::Checked(at, what, date.duplicate()));
            }
        }
        NoteEdit::Holder(fp, name) => {
            notes.retain(|(_, n)| !matches!(n, Some(Note::Holder(f, _)) if f == fp));
            if !name.is_empty() {
                add.push(Note::Holder(*fp, name.duplicate()));
            }
        }
        NoteEdit::VaultName(v, name) => {
            notes.retain(|(_, n)| !matches!(n, Some(Note::VaultName(u, _)) if u == v));
            if !name.is_empty() {
                add.push(Note::VaultName(*v, name.duplicate()));
            }
        }
    }
    for (line, _) in &notes {
        record.push(field::PLAN_NOTE, line.as_bytes());
    }
    for n in &add {
        record.push(field::PLAN_NOTE, n.to_text().as_bytes());
    }
    let same = ours
        .iter()
        .filter_map(|i| store.records(id).get(*i))
        .any(|r| r.same_fields(&record));
    if same {
        return Ok(Saved::Kept);
    }
    let staged = Staged::Made(record);
    if store.fit(c, id, &ours, &[&staged]) != Room::Fits {
        return Err(NotSaved::NoRoom);
    }
    take(store, id, &ours);
    store.insert(id, staged).ok_or(NotSaved::Locked)?;
    Ok(Saved::Written)
}

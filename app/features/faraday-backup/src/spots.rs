//! The backup an open vault keeps of a wallet, place by place, for the Backups page (`main`'s
//! `backup_spots`, `plan_load_of` and `plan_notes`): what each place of its plan holds, the seeds
//! whose copies are there and the names of the files. Public facts only: fingerprints and names.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_forms::Form;
use faraday_kernel::session::WalletView;
use faraday_kernel::{Ctx, View};
use faraday_keys::fp_text;
use faraday_plan::kept::{Described, note_in_order, reads_for};
use faraday_plan::{Answers, At, Item, Medium, Note, Shape, Tag, What, Writing, form};
use faraday_present::wallet_files::{
    Built, Order, file_stem, inputs_of, parts, parts_made, seed_stick_name,
};
use faraday_text::{Text, text};
use faraday_vault::records::{field, kind};

use crate::plan::{kept, medium_cap, with_passphrases};
use crate::shape::{seed_fingerprints, shape_of_policy};

/// One place of a kept plan's map.
pub struct KeptSpot {
    /// The place.
    pub at: At,
    /// What it holds, as the map names it.
    pub holds: Vec<Text>,
    /// The most exposed of its things.
    pub tag: Tag,
    /// The seeds whose copy by hand it keeps, by fingerprint; for a vault, the seeds sealed in it.
    /// Each is here whether the session holds it or not.
    pub copies: Vec<[u8; 4]>,
    /// The plan seals something in this vault that no seed's id tells: a passphrase alone, a
    /// share, a codex32 string, or a seed whose passphrase is kept elsewhere, which the vault's
    /// record makes another key of.
    pub untold: bool,
    /// The public files it holds, by name.
    pub files: Vec<Text>,
    /// The start of the names of the seed files it holds.
    pub secret: Vec<Text>,
}

/// The backup of a wallet as the open vaults keep it.
pub struct KeptBackup {
    /// The places of its plan.
    pub spots: Vec<KeptSpot>,
    /// The places' names, by number; empty where none is kept.
    pub names: Vec<Text>,
    /// What the plan notes: the checks' dates among it.
    pub notes: Vec<Note>,
}

/// Costs a parse of each plan record of each open vault, a map of the plan read and, for a loaded
/// wallet whose plan makes public files, their text. The backup the open vaults keep of `policy`,
/// `None` where none keeps a plan that reads for it. `loaded` is the session's wallet, where it
/// is one: only a loaded wallet's public files are named, as they are made.
pub fn kept_backup(
    cx: &Ctx<'_>,
    policy: &WalletPolicy,
    name: &str,
    loaded: Option<&WalletView>,
) -> Option<KeptBackup> {
    let view = &cx.view;
    let mut shape = shape_of_policy(view, policy);
    let plan = kept(cx.compute, view, policy, &shape);
    let answers = plan.answers?;
    with_passphrases(&mut shape, &plan.pass);
    // What the answers say is written reads as the text file.
    shape.said = answers.written_text();
    let public = loaded.map_or_else(Vec::new, |w| public_names(cx, w, &answers, &shape));
    let fps = seed_fingerprints(policy);
    let map = faraday_plan::place_map(cx.compute, &shape, &answers);
    let spots = faraday_plan::with_parts(&map, &answers)
        .iter()
        .map(|spot| {
            spot_of(
                view,
                (&shape, &answers),
                &fps,
                &file_stem(name),
                &public,
                spot,
            )
        })
        .collect();
    Some(KeptBackup {
        spots,
        names: plan.names.iter().map(|n| Text::of(n)).collect(),
        notes: notes_of(cx, policy, shape.seeds.len()),
    })
}

/// The names the plan's public files are made under for loaded wallet `w`: as Public files makes
/// them for the checklist.
fn public_names(cx: &Ctx<'_>, w: &WalletView, a: &Answers, shape: &Shape) -> Vec<Text> {
    let inputs = inputs_of(w, Some(a.omit), cx);
    let order = Order {
        wallet: w.id,
        item: Item::PublicFiles,
        split: a.split && shape.splits,
        software: a.software,
        form: a.form_in(shape),
        omit: a.omit,
    };
    let made = parts_made(
        cx.compute,
        &inputs,
        &Built::of(&inputs),
        parts(&inputs, &order),
    );
    made.names().iter().map(|n| Text::of(n)).collect()
}

/// The more exposed of two tags.
fn worse(a: Tag, b: Tag) -> Tag {
    let rank = |t: Tag| match t {
        Tag::Public | Tag::PublicText => 0,
        Tag::Sealed => 1,
        Tag::Secret => 2,
    };
    if rank(b) > rank(a) { b } else { a }
}

/// One place of the map with the seeds and the files it keeps.
fn spot_of(
    view: &View<'_>,
    (shape, answers): (&Shape, &Answers),
    fps: &[Fingerprint],
    stem: &str,
    public: &[Text],
    spot: &faraday_plan::Spot,
) -> KeptSpot {
    // A seed is named whether the session holds it or not: one left out would let the rest of its
    // place, or a vault that holds the wallet alone, stand for it.
    let seed = |i: usize| fps.get(i).copied();
    let vault = matches!(spot.at, At::Vault(_));
    let bare = |i: usize| shape.seeds.get(i).is_none_or(|s| s.passphrase);
    let mut out = KeptSpot {
        at: spot.at,
        holds: spot
            .holds
            .iter()
            .map(|(h, _)| h.label(shape, medium_cap(view.facts.medium)))
            .collect(),
        tag: spot.holds.iter().map(|(_, t)| *t).fold(Tag::Public, worse),
        copies: Vec::new(),
        untold: spot.holds.iter().any(|(what, _)| match *what {
            What::Seed(i) => vault && bare(i),
            What::SeedPassphrase(_) | What::Wallet => false,
            _ => vault,
        }),
        files: Vec::new(),
        secret: Vec::new(),
    };
    for (what, _) in &spot.holds {
        let copy = match *what {
            What::Written(c) if c.form == Form::Words && c.on_paper() => Some(seed(c.seed)),
            What::Seed(i) | What::SeedPassphrase(i) => Some(seed(i)),
            _ => None,
        };
        if let Some(fp) = copy.filter(|_| !matches!(spot.at, At::Away)) {
            if let Some(fp) = fp.filter(|fp| !out.copies.contains(&fp.0)) {
                out.copies.push(fp.0);
            }
            continue;
        }
        match *what {
            What::Sheet => out.files.push(text!("{stem}-backup.pdf")),
            What::Share(j) => out
                .files
                .push(text!("{stem}-share-{}-of-{}.pdf", j + 1, shape.keys)),
            // The stick of files of a plan saved before keeps the checklist's seed files; a stick
            // at a place its own (`docs/BACKUP-FLOW.md` §17.12 item 6).
            What::Written(c)
                if c.is(Form::Words, Writing::Words, Medium::File) && spot.at == At::Files =>
            {
                out.secret.extend(
                    seed(c.seed).map(|fp| text!("{stem}-{}-", &*Text::lowercase(&fp_text(fp)))),
                );
            }
            w if w.seed_stick_file_seed().is_some() => out.secret.extend(
                w.seed_stick_file_seed()
                    .and_then(seed)
                    .and_then(|fp| seed_stick_name(w, &fp_text(fp))),
            ),
            // A codex32 string's file is a share of a seed: a secret, as a seed's words are.
            What::Written(c) if c.form == Form::Codex32 && c.medium == Medium::File => out
                .secret
                .extend(crate::codex32::rules::stick_names(shape, answers, *what)),
            What::Wallet if spot.at == At::Files => out.files.extend_from_slice(public),
            What::Wallet if spot.at == At::Software && answers.form_in(shape)[form::TEXT] => {
                out.files.extend_from_slice(public);
            }
            // A Krux code's files are named when it is made, which no plan keeps.
            _ => {}
        }
    }
    out
}

/// Costs a parse of each plan record. What the plan of `policy` notes in the first open vault
/// that keeps one, for a wallet of `seeds` seeds.
fn notes_of(cx: &Ctx<'_>, policy: &WalletPolicy, seeds: usize) -> Vec<Note> {
    let store = cx.view.vaults.open();
    for vault in store.ids() {
        let of_it: Vec<_> = store
            .records(vault)
            .of(kind::PLAN)
            .filter_map(|(_, r)| {
                let d = Described::read(cx.compute, r.public_text(field::PLAN_WALLET)?)?;
                d.is_of(policy).then_some((r, d))
            })
            .collect();
        if of_it.is_empty() {
            continue;
        }
        return of_it
            .iter()
            .filter(|(r, d)| reads_for(d, r.public_text(field::PLAN_ANSWERS), policy))
            .flat_map(|(r, d)| {
                r.public_all(field::PLAN_NOTE)
                    .filter_map(|b| note_in_order(d, &Text::from_utf8_lossy(b), policy, seeds))
            })
            .collect();
    }
    Vec::new()
}

impl crate::BackUp {
    /// The names the backup of `wallet` under way gives its places, by number: what is typed there
    /// goes before what a vault keeps. `None` with no backup of it under way.
    pub fn place_names(&self, wallet: faraday_kernel::WalletId) -> Option<Vec<Text>> {
        let mine = self.wallet() == Some(wallet);
        mine.then(|| self.names().iter().map(|n| Text::of(n)).collect())
    }

    /// The item that makes what place `at` of `wallet`'s backup keeps, on the checklist under way
    /// (`main`'s `checklist_item`): the first of its paper copies for a place, its vault's item,
    /// the seeds' or the files' sticks, the software's files or descriptor. `None` with no
    /// checklist of it made, and for seeds on their own devices.
    pub fn item_at(&self, wallet: faraday_kernel::WalletId, at: At) -> Option<Item> {
        if self.wallet() != Some(wallet) || self.stage() != crate::state::Stage::Checklist {
            return None;
        }
        let first = |f: fn(&Item) -> bool| self.rows().iter().map(|r| r.item).find(f);
        match at {
            At::Place(_) => {
                first(|i| matches!(i, Item::Copy(_) | Item::Codex32(_) | Item::Parts(_)))
                    .or_else(|| first(|i| matches!(i, Item::Passphrase(_) | Item::Sheets)))
            }
            At::Vault(v) => {
                let mut items = self.rows().iter().map(|r| r.item);
                items.find(|i| *i == Item::Vault(v))
            }
            At::Files | At::Stick(..) => first(|i| matches!(i, Item::SeedFiles | Item::Sticks)),
            At::Software => first(|i| matches!(i, Item::PublicFiles | Item::ShowDescriptor)),
            At::Away => None,
        }
    }
}

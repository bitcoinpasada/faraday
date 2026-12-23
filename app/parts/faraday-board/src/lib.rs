//! The backup board (`docs/BACKUP-FLOW.md` §17): a wallet's backup plan, Back up's or the backup
//! flow's own past its lock, as a card for each place, each divided into where a thing can be there
//! (a stick, the vault on a stick, paper), and beside the cards a list of everything the backup can
//! keep. A thing is tapped and placed, or taken from one zone to another; each press is an edit of
//! the plan's map (`plan::Edit`), so the checks and every card's line of fact follow at once.
//!
//! What is here: what a chip and a zone are, which zone takes which chip and in what form, and
//! what each press does to the map. The press itself and its refusals are `act`, over whose plan
//! it is (`Host`), the menus `menu`, the board as one frame draws it `view`; its model for the kit
//! is `faraday_present::board`. The board holds no secret: a chip names a seed by its place among
//! the wallet's, a part by its public master fingerprint.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

#[allow(missing_docs)]
pub(crate) fn brk(t: &str) -> bool {
    std::env::args().any(|a| a.ends_with(t))
        || std::thread::current()
            .name()
            .is_some_and(|n| n.ends_with(t))
}

pub mod act;
pub mod codex32;
pub mod lines;
pub mod menu;
pub mod parts;
pub mod plans;
pub mod ready;
pub mod view;

use faraday_forms::Form as KeyForm;
use faraday_plan::{At, Edit, Shape, Spot, What, form};

pub use act::{FilesAfterLock, Host};
pub use menu::{Menu, MenuRow, Verb};
pub use ready::Ready;
pub use view::BoardView;

use faraday_plan::{Answers, Written};

/// A thing the board can keep, as the list offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    /// Seed `i` of the wallet.
    Seed(usize),
    /// Seed `i`'s passphrase.
    Pass(usize),
    /// The whole wallet description.
    Whole,
    /// Share `j` of the description (a partial description).
    Share(usize),
    /// Vault `v` of the plan: its stick, at a place.
    Vault(usize),
    /// The watch-only software: a place of its own.
    Software,
    /// Codex32 string `j` (its share index's bech32 value) of seed `i`.
    String(usize, usize),
    /// Seed XOR part `j` of seed `i`, paper only.
    Part(usize, usize),
    /// A kept old Seed XOR part of seed `i`, by its master fingerprint, paper only.
    Kept(usize, [u8; 4]),
    /// SLIP-39 share `m` of group `g` of seed `i`, paper only.
    Slip(usize, usize, usize),
    /// A kept old SLIP-39 share of seed `.0`, by its old set's identifier `.1`, group `.2` and
    /// member `.3`, paper only.
    SlipKept(usize, u16, usize, usize),
    /// Seed `i`'s Krux encrypted code: a chip the list does not show, made by a seed chip's menu.
    Kef(usize),
}

/// Where on the board a chip can be dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// Place `p`'s paper.
    Paper(usize),
    /// The files part of stick `s` at place `p`; a vault's chip there is the vault on that stick.
    Files(usize, usize),
    /// Vault `v`, on stick `s` at place `p`: one vault wherever its sticks are, so what it holds
    /// is the same at each.
    Vault(usize, usize, usize),
    /// Place `p`'s **+ stick** row: a new stick for what is placed.
    NewStick(usize),
    /// Empty stick `k` at place `p`, added by a press on **+ stick**: the board's, not the
    /// plan's. A drop on it is a drop on **+ stick**.
    Empty(usize, usize),
    /// Place `p`'s card as a whole: where a vault's stick goes.
    Card(usize),
    /// The software place's **Scanned in**.
    Scanned,
    /// The software place's stick: the stick of public files that goes to the online computer
    /// (`At::Files`).
    SoftStick,
    /// The list: a placed chip put here is taken off.
    List,
}

/// A chip: in the list, or placed in a zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    /// In the list: placing it keeps a copy.
    List(Thing),
    /// Placed in a zone, with its forms there.
    Placed(Zone, Thing),
}

impl Chip {
    /// What the chip stands for.
    pub fn thing(self) -> Thing {
        match self {
            Chip::List(t) | Chip::Placed(_, t) => t,
        }
    }
}

/// A press on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardPress {
    /// A chip pressed: selected, or let go when it was.
    Chip(Chip),
    /// A zone pressed: the chip held placed there.
    Zone(Zone),
    /// The × on a placed chip: taken off.
    Off(Zone, Thing),
    /// A form's toggle on a placed chip turned on or off, by its place among the zone's forms.
    Form(Zone, Thing, u8),
    /// The chip held is let go.
    LetGo,
    /// The **+** card: a place more.
    AddPlace,
    /// The × on place `p`'s card: taken off when it holds nothing, else asked.
    RemovePlace(usize),
    /// **Take off** under a place that holds something.
    RemovePlaceSure(usize),
    /// **+ vault**.
    AddVault,
    /// The × on vault `v`'s list chip: taken off when it holds nothing, else asked.
    RemoveVault(usize),
    /// **Take off** under a vault that holds something.
    RemoveVaultSure(usize),
    /// The checkbox on a vault of the list: vault `v` keeps a copy of the backup plan, or is
    /// left out.
    VaultKeeps(usize),
    /// The × on the software place's card.
    RemoveSoftware,
    /// The × on a stick box's head: stick `s` at place `p` taken off with all it carries.
    RemoveStick(usize, usize),
    /// The × on an empty stick at place `p`: one of its empty sticks taken off.
    RemoveEmpty(usize),
    /// **Add**, at the top of the narrow column: the list as a sheet.
    OpenList,
    /// The list's sheet closed.
    CloseList,
    /// A ready plan chosen on the read-only board: the placement becomes that plan's, still
    /// read-only.
    Plan(Ready),
    /// **Customize backup**: the board, read-only until now, opened for changes.
    Customize,
    /// **Add watch-only software** on the read-only board, or **Take off watch-only software**
    /// while it is there. The board stays read-only.
    Software,
    /// **Keep it**, on the sheet over a drop that let a place see the balance: the drop stands.
    SeesKeep,
    /// **Take it off**, on that sheet: the drop undone.
    SeesUndo,
    /// **Add partial descriptions to this backup**, or **Remove partial descriptions** while
    /// they are on.
    Partials,
    /// **Take it off every place**, on the sheet after adding them.
    PartialsWholeOff,
    /// **Keep it**, on that sheet.
    PartialsKeep,
    /// The dots on a chip: its menu opened.
    Menu(Chip),
    /// **Move to…**, **Copy to…** or **Krux code…** in a chip's menu: the boxes it can go to.
    MenuVerb(Verb),
    /// A box chosen in the menu: the item placed, moved or copied there.
    MenuTo(Zone),
    /// The menu closed with nothing chosen.
    MenuClose,
}

/// What the board holds between presses: the chip held and how.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardState {
    /// The chip selected by a tap.
    pub held: Option<Chip>,
    /// The vault whose × asked first, it holding something.
    pub removing: Option<usize>,
    /// The place whose × asked first, it holding something.
    pub removing_place: Option<usize>,
    /// The empty sticks each place has, by place, added by a press on **+ stick**: never on the
    /// map, and gone when the board is left.
    pub empty: Vec<usize>,
    /// The drop that let a place see the balance, asked about on a sheet.
    pub sees: Option<Sees>,
    /// The sheet after partial descriptions are added: its line, and whether **Take it off
    /// every place** is offered.
    pub partials: Option<(faraday_text::Text, bool)>,
    /// The chip's menu that is open.
    pub menu: Option<Menu>,
    /// The Add list is open as a sheet (the narrow column).
    pub list_open: bool,
}

impl BoardState {
    /// One empty stick fewer at place `p`, as far as it has any.
    pub fn one_empty_fewer(&mut self, p: usize) {
        if let Some(n) = self.empty.get_mut(p) {
            *n = n.saturating_sub(1);
        }
    }

    /// What is held, and what is asked, let go.
    pub fn let_go(&mut self) {
        self.held = None;
        self.removing = None;
        self.removing_place = None;
    }

    /// The board is left: its empty sticks, its menu and its list go; they hold nothing.
    pub fn tidy(&mut self) {
        self.empty.clear();
        self.menu = None;
        self.list_open = false;
    }
}

/// A drop that let a place see the balance it could not before, or brought it nearer a spend:
/// the plan as it was, and the sheet's title and line, worked out at the drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sees {
    /// The plan before the drop, for **Take it off**: plan answers, fingerprints and set
    /// identifiers, no seed material.
    pub before: Answers,
    /// "Place 2 can see the wallet's balance".
    pub title: faraday_text::Text,
    /// What there makes the description, or the seeds it keeps.
    pub line: faraday_text::Text,
    /// The drop brought the place nearer a spend, not to the balance: the sheet carries the
    /// warning mark.
    pub spend: bool,
}

/// What kind of zone a zone is: what it keeps, and in what forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// On paper, by hand.
    Paper,
    /// Files on a stick.
    Files,
    /// Records in a vault.
    Vault,
    /// Scanned into the software.
    Scanned,
    /// The stick of public files.
    Public,
}

/// The kind of place a zone is, where it is one.
pub fn kind(z: Zone) -> Option<Kind> {
    match z {
        Zone::Paper(_) => Some(Kind::Paper),
        Zone::Files(..) | Zone::NewStick(_) | Zone::Empty(..) => Some(Kind::Files),
        Zone::Vault(..) => Some(Kind::Vault),
        Zone::Scanned => Some(Kind::Scanned),
        Zone::SoftStick => Some(Kind::Public),
        Zone::Card(_) | Zone::List => None,
    }
}

/// Whether a zone is paper or files: what stays as made once the flow is past its lock.
pub fn stays_after_lock(z: Zone, t: Thing) -> bool {
    matches!(kind(z), Some(Kind::Paper | Kind::Files | Kind::Public))
        && !matches!(t, Thing::Vault(_))
}

/// The forms `t` takes in a zone of kind `k`, the first the one a drop places. A seed's forms are
/// its kind's: every place the board offers a seed a form (a drop, a move, a form's toggle, what
/// a chip is drawn holding) reads them here. An Electrum seed's one copy is its words on paper
/// (`ew`), never a SeedQR or a file of them, and a vault keeps it as its master seed
/// (`docs/KEY-FORMS.md` §8.3, §8.4).
pub fn forms_in(shape: &Shape, k: Kind, t: Thing) -> Vec<What> {
    match (k, t) {
        (Kind::Paper, Thing::Seed(i)) if shape.is_electrum(i) => vec![What::electrum_words(i)],
        (Kind::Files | Kind::Public, Thing::Seed(i)) if shape.is_electrum(i) => Vec::new(),
        (Kind::Paper, Thing::Seed(i)) => vec![What::words(i), What::seed_qr(i)],
        (Kind::Paper, Thing::Pass(i)) => vec![What::Passphrase(i)],
        (Kind::Paper, Thing::Whole) => vec![What::Sheet],
        (Kind::Paper, Thing::Share(j)) => vec![What::Share(j)],
        (Kind::Paper, Thing::String(i, j)) => {
            vec![What::codex32_share(i, j), What::codex32_qr_paper(i, j)]
        }
        (Kind::Files, Thing::String(i, j)) => {
            vec![What::codex32_share_file(i, j), What::codex32_qr_file(i, j)]
        }
        (Kind::Vault, Thing::String(i, j)) => vec![What::codex32_share(i, j)],
        // A part or a share is paper only: never a file, a stick or a vault.
        (Kind::Paper, Thing::Part(i, j)) => vec![What::xor_part(i, j)],
        (Kind::Paper, Thing::Kept(i, fp)) => vec![What::XorKept(i, fp)],
        (Kind::Paper, Thing::Slip(i, g, m)) => vec![What::slip39_share(i, g, m)],
        (Kind::Paper, Thing::SlipKept(i, id, g, m)) => vec![What::Slip39Kept(i, id, g, m)],
        (Kind::Files, Thing::Seed(i)) => vec![What::seed_file(i), What::seed_qr_file(i)],
        (Kind::Files, Thing::Pass(i)) => vec![What::PassphraseFile(i)],
        (Kind::Files, Thing::Whole) => vec![
            What::WalletFile(form::TEXT),
            What::WalletFile(form::QR),
            What::SoftwareFile,
        ],
        (Kind::Files, Thing::Share(j)) => {
            vec![What::ShareFile(j, form::TEXT), What::ShareFile(j, form::QR)]
        }
        (Kind::Files, Thing::Vault(v)) => vec![What::VaultStick(v)],
        (Kind::Vault, Thing::Seed(i)) => vec![What::Seed(i)],
        (Kind::Vault, Thing::Pass(i)) => vec![What::PassphraseSealed(i)],
        (Kind::Vault, Thing::Whole) => vec![What::Wallet],
        (Kind::Vault, Thing::Share(j)) => vec![What::Share(j)],
        (Kind::Scanned | Kind::Public, Thing::Whole) => vec![What::Wallet],
        (Kind::Public, Thing::Seed(i)) => vec![What::seed_file(i)],
        (Kind::Paper, Thing::Kef(i)) => vec![What::kef_code_paper(i)],
        (Kind::Files, Thing::Kef(i)) => vec![What::kef_code(i)],
        _ => Vec::new(),
    }
}

/// The forms a placed chip has in its zone.
pub fn forms_of(shape: &Shape, z: Zone, t: Thing) -> Vec<What> {
    kind(z).map_or_else(Vec::new, |k| forms_in(shape, k, t))
}

/// The chip a copy of a form is drawn as.
fn written_things(c: Written) -> Vec<Thing> {
    let i = c.seed;
    match (c.form, c.piece) {
        (KeyForm::Words | KeyForm::Electrum, _) => vec![Thing::Seed(i)],
        (KeyForm::Krux, _) => vec![Thing::Kef(i)],
        (KeyForm::Codex32, faraday_plan::Piece::Part(j)) => vec![Thing::String(i, j)],
        (KeyForm::Xor, faraday_plan::Piece::Part(j)) => vec![Thing::Part(i, j)],
        (KeyForm::Slip39, faraday_plan::Piece::Member(g, m)) => vec![Thing::Slip(i, g, m)],
        (
            KeyForm::Codex32 | KeyForm::Xor | KeyForm::Slip39 | KeyForm::Xprv | KeyForm::HexSeed,
            _,
        ) => Vec::new(),
    }
}

/// What a held `w` is on the board: the chip it is drawn as. A seed kept in a vault with its
/// passphrase is two chips there, the seed's and the passphrase's.
pub fn things_of(w: What) -> Vec<Thing> {
    match w {
        What::Written(c) => written_things(c),
        What::Seed(i) => vec![Thing::Seed(i)],
        What::Passphrase(i) | What::PassphraseFile(i) | What::PassphraseSealed(i) => {
            vec![Thing::Pass(i)]
        }
        What::SeedPassphrase(i) => vec![Thing::Seed(i), Thing::Pass(i)],
        What::Sheet | What::Wallet | What::WalletFile(_) | What::SoftwareFile => {
            vec![Thing::Whole]
        }
        What::Share(j) | What::ShareFile(j, _) => vec![Thing::Share(j)],
        What::VaultStick(v) => vec![Thing::Vault(v)],
        What::XorKept(i, fp) => vec![Thing::Kept(i, fp)],
        What::Slip39Kept(i, id, g, m) => vec![Thing::SlipKept(i, id, g, m)],
    }
}

/// The forms of `t` that `held` (what a spot holds) keeps, as the zone's forms: a seed kept in a
/// vault with its passphrase is the seed there, and the passphrase.
pub fn held_forms(shape: &Shape, held: &[What], k: Kind, t: Thing) -> Vec<What> {
    let mut out: Vec<What> = forms_in(shape, k, t)
        .into_iter()
        .filter(|w| held.contains(w))
        .collect();
    if k == Kind::Vault
        && let Thing::Seed(i) | Thing::Pass(i) = t
        && held.contains(&What::SeedPassphrase(i))
        && let Some(&first) = forms_in(shape, k, t).first()
    {
        out = vec![first];
    }
    out
}

/// The spot on the map `m` that zone `z` keeps things in. A new stick is the one after the
/// place's last.
pub fn at_of(m: &[Spot], z: Zone) -> Option<At> {
    Some(match z {
        Zone::Paper(p) | Zone::Card(p) => At::Place(p),
        Zone::Files(p, s) => At::Stick(p, s),
        Zone::Vault(_, _, v) => At::Vault(v),
        Zone::NewStick(p) | Zone::Empty(p, _) => At::Stick(p, faraday_plan::sticks_at(m, p)),
        Zone::Scanned => At::Software,
        Zone::SoftStick => At::Files,
        Zone::List => return None,
    })
}

/// The place a zone is at.
fn place_of(z: Zone) -> Option<usize> {
    match z {
        Zone::Paper(p)
        | Zone::Files(p, _)
        | Zone::Vault(p, _, _)
        | Zone::NewStick(p)
        | Zone::Empty(p, _)
        | Zone::Card(p) => Some(p),
        Zone::Scanned | Zone::SoftStick | Zone::List => None,
    }
}

/// Where `t` placed on `z` goes: a vault's chip anywhere on a place's card goes to the card (its
/// first stick with no vault, or a new one), except on **+ stick** or an empty stick, which makes
/// a stick for it.
pub fn target(z: Zone, t: Thing) -> Zone {
    match (t, z) {
        (Thing::Vault(_), Zone::NewStick(_) | Zone::Empty(..) | Zone::Files(..)) => z,
        (Thing::Vault(_), z) => place_of(z).map_or(z, Zone::Card),
        _ => z,
    }
}

/// Whether zone `z` takes `t`: a seed of a key here, its passphrase, the description and its
/// shares where the zone has a form for them; a vault's stick on a place. After the lock
/// (`locked`) paper and files take nothing, and a vault and its sticks change as the lock
/// allows.
pub fn takes(shape: &Shape, z: Zone, t: Thing, locked: bool) -> bool {
    let here = |i: usize| {
        shape
            .seeds
            .get(i)
            .is_some_and(|s| s.here || crate::brk("a_seed_whose_key_is_not_here_is_not_picked_up"))
    };
    // A key kept as shares has no words to write: only a vault takes it.
    let shares = |i: usize| shape.seeds.get(i).is_some_and(|s| s.shares);
    let thing_ok = match t {
        Thing::Seed(i) => here(i) || (shares(i) && matches!(z, Zone::Vault(..))),
        Thing::String(i, _)
        | Thing::Part(i, _)
        | Thing::Kept(i, _)
        | Thing::Slip(i, ..)
        | Thing::SlipKept(i, ..)
        | Thing::Kef(i) => here(i),
        Thing::Pass(i) => shape.seeds.get(i).is_some_and(|s| s.here && s.passphrase),
        Thing::Share(j) => shape.splits && j < shape.keys,
        Thing::Whole | Thing::Vault(_) | Thing::Software => true,
    };
    if !thing_ok {
        return false;
    }
    match (z, t) {
        (Zone::List, _) => false,
        (_, Thing::Software) => !locked,
        (
            Zone::Card(_) | Zone::Files(..) | Zone::NewStick(_) | Zone::Empty(..),
            Thing::Vault(_),
        ) => true,
        (_, Thing::Vault(_)) | (Zone::Card(_), _) => false,
        // A code is no vault record: it goes on paper or a stick's files.
        (
            Zone::Vault(..),
            Thing::Kef(_)
            | Thing::Part(..)
            | Thing::Kept(..)
            | Thing::Slip(..)
            | Thing::SlipKept(..),
        ) => crate::brk("a_vault_takes_a_seed_but_no_code_or_part_of_it"),
        (Zone::Vault(..), _) => true,
        _ if locked => false,
        (Zone::Scanned, _) => false,
        (Zone::SoftStick, t) => t == Thing::Whole,
        (z, t) => !forms_of(shape, z, t).is_empty(),
    }
}

/// The map `m` with `t` from the list kept at `z`: its first form there, or a vault's stick on
/// the place. A thing kept there already stays as it is.
pub fn added(shape: &Shape, m: Vec<Spot>, z: Zone, t: Thing) -> Vec<Spot> {
    match (t, z) {
        (Thing::Vault(v), Zone::NewStick(p) | Zone::Empty(p, _)) => {
            let m = faraday_plan::with_vault(m, v);
            let at = At::Stick(p, faraday_plan::sticks_at(&m, p));
            faraday_plan::with_added(&m, at, What::VaultStick(v))
        }
        (Thing::Vault(v), Zone::Files(p, s)) => {
            let m = faraday_plan::with_vault(m, v);
            faraday_plan::with_added(&m, At::Stick(p, s), What::VaultStick(v))
        }
        (Thing::Vault(v), z) => match place_of(z) {
            Some(p) => faraday_plan::with_vault_stick(&faraday_plan::with_vault(m, v), p, v),
            None => m,
        },
        (t, z) => {
            let (Some(at), Some(w)) = (at_of(&m, z), forms_of(shape, z, t).first().copied()) else {
                return m;
            };
            faraday_plan::edited(&m, Edit::Add(at, w), &[])
        }
    }
}

/// The map `m` with the chip of `t` at `z` taken off, every form of it there. In a vault, a seed
/// kept with its passphrase leaves the passphrase kept alone, and the passphrase taken leaves the
/// seed.
pub fn taken(shape: &Shape, m: Vec<Spot>, z: Zone, t: Thing) -> Vec<Spot> {
    let Some(at) = at_of(&m, z) else {
        return m;
    };
    let held = faraday_plan::holds_at(&m, at);
    if let (Zone::Vault(..), Thing::Seed(i) | Thing::Pass(i)) = (z, t)
        && held.contains(&What::SeedPassphrase(i))
    {
        let rest = match t {
            Thing::Seed(_) => What::PassphraseSealed(i),
            _ => What::Seed(i),
        };
        let m = faraday_plan::without(&m, at, What::SeedPassphrase(i));
        return faraday_plan::with_added(&m, at, rest);
    }
    let Some(k) = kind(z) else {
        return m;
    };
    held_forms(shape, &held, k, t)
        .into_iter()
        .fold(m, |m, w| faraday_plan::edited(&m, Edit::Drop(at, w), &[]))
}

/// The map `m` with the chip of `t` moved from `from` to `to`: each form it had becomes the form
/// in the same place among `to`'s (words to a words file, a SeedQR to a SeedQR picture), or
/// `to`'s first. A vault's stick goes to the place `to` is at.
pub fn moved(shape: &Shape, m: Vec<Spot>, from: Zone, t: Thing, to: Zone) -> Vec<Spot> {
    if from == to {
        return m;
    }
    if to == Zone::List {
        return taken(shape, m, from, t);
    }
    if let Thing::Vault(v) = t {
        let Some(at) = at_of(&m, from) else {
            return m;
        };
        let m = faraday_plan::without(&m, at, What::VaultStick(v));
        return added(shape, m, to, t);
    }
    let (Some(fk), Some(tk)) = (kind(from), kind(to)) else {
        return m;
    };
    let had: Vec<usize> = {
        let held = at_of(&m, from).map_or_else(Vec::new, |at| faraday_plan::holds_at(&m, at));
        let mine = held_forms(shape, &held, fk, t);
        forms_in(shape, fk, t)
            .iter()
            .enumerate()
            .filter(|(_, w)| mine.contains(w))
            .map(|(k, _)| k)
            .collect()
    };
    let to_forms = forms_in(shape, tk, t);
    let m = taken(shape, m, from, t);
    let Some(at) = at_of(&m, to) else {
        return m;
    };
    let mut put: Vec<What> = Vec::new();
    for k in had {
        if let Some(&w) = to_forms.get(k).or(to_forms.first())
            && !put.contains(&w)
        {
            put.push(w);
        }
    }
    if put.is_empty()
        && let Some(&w) = to_forms.first()
    {
        put.push(w);
    }
    put.into_iter()
        .fold(m, |m, w| faraday_plan::with_added(&m, at, w))
}

/// The map `m` with form `k` of the chip of `t` at `z` turned on or off; the last form on stays
/// on.
pub fn form_toggled(shape: &Shape, m: Vec<Spot>, z: Zone, t: Thing, k: usize) -> Vec<Spot> {
    let (Some(at), Some(kd)) = (at_of(&m, z), kind(z)) else {
        return m;
    };
    let Some(&w) = forms_in(shape, kd, t).get(k) else {
        return m;
    };
    let held = held_forms(shape, &faraday_plan::holds_at(&m, at), kd, t);
    if held.contains(&w) {
        if held.len() > 1 || crate::brk("the_last_form_of_a_chip_stays_on") {
            faraday_plan::without(&m, at, w)
        } else {
            m
        }
    } else {
        faraday_plan::with_added(&m, at, w)
    }
}

/// Writes the map out: `a`'s map with `f` made to it, as the plan. The description counts as
/// split while any share of it is kept, so the checklist makes the shares.
pub fn map_edit(a: &mut Answers, shape: &Shape, f: impl FnOnce(Vec<Spot>) -> Vec<Spot>) {
    a.ensure_map(shape);
    let m = f(faraday_plan::stored_map(shape, a));
    a.split = shape.splits
        && m.iter().any(|s| {
            s.holds
                .iter()
                .any(|(w, _)| matches!(w, What::Share(_) | What::ShareFile(..)))
        });
    a.set_map(m);
}

/// What place `p` keeps, on paper or on a stick there, read through the vaults whose sticks it
/// keeps: the things, each once.
pub fn things_at(m: &[Spot], p: usize) -> Vec<Thing> {
    let mut out: Vec<Thing> = Vec::new();
    let push = |t: Thing, out: &mut Vec<Thing>| {
        if !out.contains(&t) {
            out.push(t);
        }
    };
    for s in m {
        if !matches!(s.at, At::Place(q) | At::Stick(q, _) if q == p) {
            continue;
        }
        for (w, _) in &s.holds {
            for t in things_of(*w) {
                push(t, &mut out);
            }
            if let What::VaultStick(v) = w {
                for x in faraday_plan::holds_at(m, At::Vault(*v)) {
                    for t in things_of(x) {
                        push(t, &mut out);
                    }
                }
            }
        }
    }
    out
}

/// Whether `c` can be picked up: not a cosigner's seed, not what an existing vault held before.
/// Read-only until Customize backup; after the lock, paper and files stay as made.
pub fn movable(shape: &Shape, a: &Answers, locked: bool, c: Chip) -> bool {
    if !a.custom {
        return false;
    }
    if matches!(c, Chip::Placed(Zone::List, _)) {
        return false;
    }
    if locked
        && let Chip::Placed(z, t) = c
        && stays_after_lock(z, t)
    {
        return false;
    }
    match c.thing() {
        Thing::Seed(i) => shape.seeds.get(i).is_some_and(|s| {
            s.here || s.shares || crate::brk("a_seed_whose_key_is_not_here_is_not_picked_up")
        }),
        Thing::String(i, _)
        | Thing::Part(i, _)
        | Thing::Kept(i, _)
        | Thing::Slip(i, ..)
        | Thing::SlipKept(i, ..)
        | Thing::Kef(i) => shape.seeds.get(i).is_some_and(|s| s.here),
        Thing::Pass(_) | Thing::Whole | Thing::Share(_) | Thing::Vault(_) | Thing::Software => true,
    }
}

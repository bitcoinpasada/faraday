//! What the board draws: the places, their sticks and vaults, the software place, the list, the
//! checks under the board, as one frame shows them (`docs/BACKUP-FLOW.md` §17 on `main`). The
//! plan is worked out once, when the answers, the keys or the board's state change, and drawing
//! reads it.
//!
//! A vault's contents from before this backup, and the names a person typed for the places, come
//! with the vaults' port: until then a place is "Place 2" and a vault is "Vault 1", made in the
//! checklist.

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::medium::Words;
use faraday_plan::{
    Alone, AloneKind, Answers, At, Check, Found, Lost, Mapped, Shape, Spot, What, form,
};
use faraday_port::values::Medium as Removable;
use faraday_strings::EN;
use faraday_text::Text;

use super::codex32::{self, C32Group};
use super::lines::{
    count_text, description_line, form_label, partials, sees_line, software_name, stick_numbers,
    written_as,
};
use super::parts;
use super::ready::Ready;
use super::{
    BoardPress, BoardState, Chip, Kind, Thing, Zone, at_of, held_forms, kind, things_at, things_of,
};

/// One stick at a place.
#[derive(Debug, Clone, PartialEq)]
pub struct StickView {
    /// "Stick 1".
    pub label: Text,
    /// What its × does: the stick taken off, or an empty stick.
    pub remove: BoardPress,
    /// The vaults on it, in vault order, each in a box of its own.
    pub vaults: Vec<VaultView>,
    /// Its files.
    pub files: ZoneView,
}

/// One vault on a stick.
#[derive(Debug, Clone, PartialEq)]
pub struct VaultView {
    /// Its chip, the stick's head for it.
    pub head: ChipView,
    /// The vault's own zone.
    pub inside: ZoneView,
    /// The vault's header band, "Vault 1 · sealed", or "Vault 1 · sealed · made in the
    /// checklist" while it is not made yet.
    pub sealed: Text,
    /// The band where `sealed` does not fit: the same, or "Vault 1 · new".
    pub sealed_short: Text,
}

/// One thing a place, the software place or a vault keeps, as its chip is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct ChipView {
    /// The chip, as a press names it.
    pub chip: Chip,
    /// Its name: a fingerprint for a seed or a passphrase.
    pub name: Text,
    /// Its forms there, joined ("Words · SeedQR"); empty where it has one form only, or where
    /// the forms are toggles.
    pub marks: Text,
    /// Each of its forms there, with whether it is on: the toggles on the chip while the board
    /// takes changes; empty when read-only or where it has one form only.
    pub forms: Vec<(Text, bool)>,
    /// The line under the toggles, or under the name where the chip has no form, where the item
    /// was written as the text file in the picture's place; else empty.
    pub written: Text,
    /// A check names it.
    pub warn: bool,
    /// Drawn at every place that keeps its vault's stick.
    pub link: bool,
    /// Its × is drawn: it can be taken off here.
    pub off: bool,
    /// Its dots are drawn: it can be placed, moved or copied by its menu.
    pub menu: bool,
}

/// A zone, as it is drawn: what it is and its chips.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneView {
    /// The zone.
    pub zone: Zone,
    /// Its chips.
    pub chips: Vec<ChipView>,
}

/// One place's card.
#[derive(Debug, Clone, PartialEq)]
pub struct CardView {
    /// The place, by number from 0.
    pub p: usize,
    /// Its name.
    pub name: Text,
    /// Its sticks, in order.
    pub sticks: Vec<StickView>,
    /// Its paper.
    pub paper: ZoneView,
    /// Its header's tags, each with how it reads: whether it sees the balance, then how near it
    /// brings a spend, where it keeps a seed.
    pub facts: Vec<(Text, AloneKind)>,
    /// What it holds, as the ask under its header says it, while its × has asked first.
    pub holds: Option<Text>,
}

/// The software place's card.
#[derive(Debug, Clone, PartialEq)]
pub struct SoftView {
    /// The software chosen, or "Watch-only software".
    pub title: Text,
    /// What is scanned in.
    pub scanned: ZoneView,
    /// Its stick's label, "Stick 1".
    pub stick_label: Text,
    /// Its stick of public files, when it has one.
    pub stick: Option<ZoneView>,
}

/// One entry of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The chip.
    pub chip: Chip,
    /// What it reads.
    pub name: Text,
    /// The line at its right: how many places keep it, or "Not here".
    pub count: Text,
    /// It cannot be moved: a cosigner's seed.
    pub dim: bool,
    /// Drawn dim but moved as any other: a vault kept at no place.
    pub faint: bool,
    /// For a vault: what it holds, said before it is taken off.
    pub holds: Option<Text>,
    /// Its dots are drawn: once the board takes changes, on what can move.
    pub menu: bool,
}

/// The board as one frame draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardView {
    /// The wallet's shape: which zones take the chip held.
    pub shape: Shape,
    /// The plan's three checks, under the board.
    pub check: Check,
    /// The places, in order.
    pub places: Vec<CardView>,
    /// The software place, when the board has one.
    pub software: Option<SoftView>,
    /// The seeds.
    pub seeds: Vec<Entry>,
    /// The passphrases.
    pub passes: Vec<Entry>,
    /// The whole description.
    pub description: Vec<Entry>,
    /// `Some(None)`: the description splits into shares, **Add partial descriptions** (or
    /// **Remove…**) under it; `Some(Some(line))`: a multisig whose description does not split,
    /// the line saying why.
    pub splits: Option<Option<&'static str>>,
    /// Partial descriptions are on.
    pub partials: bool,
    /// Another place may be added: fewer than one per key.
    pub room: bool,
    /// The vaults.
    pub vaults: Vec<Entry>,
    /// For each vault of the list, by number, whether it keeps a copy of the backup plan.
    pub vault_keeps: Vec<(usize, bool)>,
    /// Another vault may be added: the plan holds fewer than the most.
    pub vault_room: bool,
    /// Each seed's codex32 group.
    pub c32: Vec<C32Group>,
    /// Each seed's Seed XOR and SLIP-39 groups.
    pub parts: Vec<C32Group>,
    /// The software's entry, while the board has no software place.
    pub software_entry: Option<Entry>,
    /// The ready plans offered while the board is read-only, each with whether the board is it
    /// now.
    pub ready: Vec<(Ready, bool)>,
    /// Each check that stands, a line under the board.
    pub warnings: Vec<Text>,
    /// After the lock: paper and files take nothing.
    pub locked: bool,
    /// Open for changes by **Customize backup**: until then the board is the placement
    /// read-only, the list a button.
    pub custom: bool,
}

impl BoardView {
    /// The placed chips the plan's checks name, each by its zone: the chips drawn with the
    /// warning mark.
    pub fn marks(&self) -> Vec<(Zone, Thing)> {
        let mut zones: Vec<&ZoneView> = Vec::new();
        for c in &self.places {
            zones.push(&c.paper);
            for s in &c.sticks {
                zones.push(&s.files);
                zones.extend(s.vaults.iter().map(|v| &v.inside));
            }
        }
        zones
            .into_iter()
            .flat_map(|z| z.chips.iter())
            .filter(|c| c.warn)
            .filter_map(|c| match c.chip {
                Chip::Placed(z, t) => Some((z, t)),
                Chip::List(_) => None,
            })
            .collect()
    }
}

/// What a view is worked out from.
pub struct Input<'a> {
    /// What the plan is for, said (`flow_shape_said`'s reading is the shape's `said`).
    pub shape: &'a Shape,
    /// The plan.
    pub answers: &'a Answers,
    /// The plan mapped.
    pub mapped: &'a Mapped,
    /// For the check's search.
    pub compute: &'a Compute,
    /// What the board holds between presses.
    pub state: &'a BoardState,
    /// The wallet's flow is past its lock: paper and files stay as made.
    pub locked: bool,
    /// What the removable medium is.
    pub medium: Removable,
    /// The wallet's policy, for the partial descriptions' line.
    pub policy: Option<&'a WalletPolicy>,
}

/// Place `p`'s name: "Place 1".
pub fn place_name(p: usize) -> Text {
    Text::fill(EN.place_name_place, &[Text::num((p + 1) as u64).as_str()])
}

/// Vault `v`'s title: "Vault 1".
pub fn vault_title(v: usize) -> Text {
    Text::fill(EN.plan_vault, &[Text::num((v + 1) as u64).as_str()])
}

/// A seed's name: its fingerprint.
fn seed_name(shape: &Shape, i: usize) -> Text {
    shape
        .seeds
        .get(i)
        .map_or_else(Text::new, |s| Text::of(s.name.as_str()))
}

/// What the chip of `t` reads: a seed's or a passphrase's fingerprint, "Whole", "Share 1", the
/// vault's title.
pub fn thing_name(shape: &Shape, a: &Answers, t: Thing) -> Text {
    let n1 = |n: usize| Text::num((n + 1) as u64);
    match t {
        Thing::Seed(i) | Thing::Pass(i) | Thing::Kef(i) => seed_name(shape, i),
        Thing::Whole => Text::of(EN.board_whole),
        Thing::Share(j) => Text::fill(EN.board_share, &[n1(j).as_str()]),
        Thing::Vault(v) => vault_title(v),
        Thing::Software => Text::of(EN.board_watch_only),
        Thing::Part(i, j) => Text::fill(
            EN.board_xor_chip,
            &[seed_name(shape, i).as_str(), n1(j).as_str()],
        ),
        Thing::Kept(i, fp) => Text::formatted(format_args!(
            "{} · {}",
            seed_name(shape, i).as_str(),
            Text::fill(
                EN.board_xor_old_chip,
                &[Text::num(parts::old_part_number(a, i, fp) as u64).as_str()]
            )
            .as_str()
        )),
        Thing::SlipKept(i, _, g, m) => Text::formatted(format_args!(
            "{} · {}",
            seed_name(shape, i).as_str(),
            Text::fill(EN.board_slip39_old_chip, &[n1(g).as_str(), n1(m).as_str()]).as_str()
        )),
        Thing::Slip(i, g, m) => Text::fill(
            EN.board_slip39_chip,
            &[seed_name(shape, i).as_str(), n1(g).as_str(), n1(m).as_str()],
        ),
        Thing::String(i, j) => Text::fill(
            EN.c32_board_chip,
            &[
                seed_name(shape, i).as_str(),
                codex32::string_name(j).as_str(),
            ],
        ),
    }
}

fn warn(line: Text, w: &mut Vec<Text>) {
    if !w.contains(&line) {
        w.push(line);
    }
}

/// The checks (`docs/BACKUP-FLOW.md` §17.5 on `main`): each a line, and the chips each names
/// marked as (place, thing). Each added once.
fn checks(i: &Input<'_>, m: &[Spot], things: &[Vec<Thing>]) -> (Vec<Text>, Vec<(usize, Thing)>) {
    let (shape, a, mapped) = (i.shape, i.answers, i.mapped);
    let places = things.len();
    let mut warnings: Vec<Text> = Vec::new();
    let mut marked: Vec<(usize, Thing)> = Vec::new();
    for s in shape.here() {
        if let Some(line) = faraday_plan::kept_nowhere_on(shape, mapped, &[s]) {
            warn(line, &mut warnings);
        }
    }
    let lost_no = mapped.check(i.compute, shape, a).lost == Lost::No;
    for (p, here) in things.iter().enumerate() {
        for s in shape.here() {
            // A passphrase beside its seed's words, on paper or a stick there.
            let words = faraday_plan::holds_at(m, At::Place(p))
                .into_iter()
                .chain(
                    m.iter()
                        .filter(|x| matches!(x.at, At::Stick(q, _) if q == p))
                        .flat_map(|x| x.holds.iter().map(|(w, _)| *w)),
                )
                .collect::<Vec<What>>();
            let has_words = words.iter().any(|w| w.words_form_seed() == Some(s));
            let has_pass = words
                .iter()
                .any(|w| matches!(w, What::Passphrase(j) | What::PassphraseFile(j) if *j == s));
            if has_words && has_pass {
                warn(
                    Text::fill(
                        EN.board_pass_with_words,
                        &[place_name(p).as_str(), seed_name(shape, s).as_str()],
                    ),
                    &mut warnings,
                );
                marked.push((p, Thing::Seed(s)));
                marked.push((p, Thing::Pass(s)));
            }
        }
        // A seed whose every copy is at this one place, where losing the place loses the wallet.
        if lost_no {
            for s in shape.vaultable() {
                let at: Vec<usize> = (0..places)
                    .filter(|&q| things[q].contains(&Thing::Seed(s)))
                    .collect();
                if at == [p] && here.contains(&Thing::Seed(s)) {
                    marked.push((p, Thing::Seed(s)));
                }
            }
        }
    }
    if let Some(line) = faraday_plan::lost_why_on(
        shape,
        a,
        mapped,
        &|p| place_name(p),
        Words::of(&EN, i.medium).noun(),
    ) {
        warn(line, &mut warnings);
    }
    // A single key's one place is no warning.
    if let Some(p) = faraday_plan::all_at_one_place_on(shape, mapped)
        .filter(|_| faraday_plan::codex32::max_places_of(shape, a) > 1)
    {
        warn(
            Text::fill(EN.plan_all_at_one_place, &[place_name(p).as_str()]),
            &mut warnings,
        );
    }
    for p in 0..places {
        if places > 1 && faraday_plan::alone_on(shape, a, mapped, At::Place(p)).spend == Found::Yes
        {
            warn(
                Text::fill(EN.board_alone_spends, &[place_name(p).as_str()]),
                &mut warnings,
            );
        }
    }
    // The description and the places: what cannot put it back together, a place that sees the
    // balance from its share and seeds, a place with no seed.
    if !faraday_plan::description_kept_on(shape, a, mapped) {
        warn(description_line(shape, mapped), &mut warnings);
    }
    for (p, here) in things.iter().enumerate() {
        let alone = faraday_plan::alone_on(shape, a, mapped, At::Place(p));
        let share = here.iter().any(|t| matches!(t, Thing::Share(_)));
        if share
            && !here.contains(&Thing::Whole)
            && alone.balance == Found::Yes
            && alone.spend != Found::Yes
        {
            let held = faraday_plan::holds_at(&mapped.places, At::Place(p));
            warn(
                Text::fill(
                    EN.board_sees_warn,
                    &[place_name(p).as_str(), sees_line(&held).as_str()],
                ),
                &mut warnings,
            );
        }
        if !shape.here().is_empty()
            && !here
                .iter()
                .any(|t| matches!(t, Thing::Seed(_) | Thing::String(..)))
        {
            warn(
                Text::fill(EN.board_no_seed, &[place_name(p).as_str()]),
                &mut warnings,
            );
        }
    }
    for line in codex32::warnings(shape, a, m, &|p| place_name(p)) {
        warn(line, &mut warnings);
    }
    if let Some(v) = a.stickless(shape) {
        warn(
            Text::fill(
                EN.plan_vault_s_needs,
                &[
                    Text::num((v + 1) as u64).as_str(),
                    Words::of(&EN, i.medium).noun(),
                ],
            ),
            &mut warnings,
        );
    }
    if let Some(v) = a.empty_vault() {
        warn(
            Text::fill(
                EN.backup_flow_vault_holds_nothing,
                &[Text::num((v + 1) as u64).as_str()],
            ),
            &mut warnings,
        );
    }
    (warnings, marked)
}

/// Works out the board: the plan's map, its checks and each place's line of fact. Costs what
/// `Mapped::check` costs the first time.
pub fn build(i: &Input<'_>) -> BoardView {
    let (shape, a, mapped, state) = (i.shape, i.answers, i.mapped, i.state);
    let locked = i.locked;
    let m = faraday_plan::stored_map(shape, a);
    let kept = faraday_plan::kept_vaults(&m);
    let custom = a.custom;
    let places = faraday_plan::places_of(&m).max(1);
    let software_title = software_name(a);
    let name_of = |t: Thing| -> Text { thing_name(shape, a, t) };
    let things: Vec<Vec<Thing>> = (0..places).map(|p| things_at(&m, p)).collect();
    let (warnings, marked) = checks(i, &m, &things);
    let vault_places = |v: usize| -> usize {
        (0..places)
            .filter(|&p| {
                m.iter().any(|s| {
                    matches!(s.at, At::Stick(q, _) if q == p)
                        && s.holds.iter().any(|(w, _)| *w == What::VaultStick(v))
                })
            })
            .count()
    };
    // A placed chip of `t` in zone `z`, with the forms of it `held` keeps there.
    let chip = |z: Zone, t: Thing, held: &[What], p: Option<usize>| -> ChipView {
        let all = codex32::forms_shown(shape, a, z, t);
        let k = kind(z);
        let mut on = k.map_or_else(Vec::new, |k| held_forms(shape, held, k, t));
        // A SeedQR drawn in part is the answers' alone, not the map's: its toggle reads on, and
        // turns it off by destroying it. The chip's line says it is drawn in part.
        let part = match (z, t) {
            (Zone::Paper(p), Thing::Seed(s))
                if faraday_plan::is_part(a, At::Place(p), What::seed_qr(s)) =>
            {
                Some(What::seed_qr(s))
            }
            _ => None,
        };
        if let Some(qr) = part
            && !on.contains(&qr)
        {
            on.push(qr);
        }
        let labels: Vec<Option<Text>> = all
            .iter()
            .map(|w| form_label(*w, software_title.as_str()))
            .collect();
        // A held silent wallet's description is made as the text file, so the read-only mark
        // says that; the toggles edit the stored answer and stay as they are. So does a stick
        // whose picture the plan says was written as the text file.
        let zone_at = match z {
            Zone::Paper(p) => Some(At::Place(p)),
            Zone::Files(p, s) => Some(At::Stick(p, s)),
            _ => None,
        };
        let text_here = shape.text_files || zone_at.is_some_and(|at| a.written_on(at));
        let mut marks: Vec<Text> = all
            .iter()
            .zip(&labels)
            .filter(|(w, _)| on.contains(w))
            .filter_map(|(w, l)| match w {
                What::WalletFile(f) if text_here && *f != form::TEXT => {
                    Some(Text::of(EN.board_text_file))
                }
                w if part == Some(*w) => Some(Text::of(EN.board_seedqr_drawn_in_part)),
                _ => l.clone(),
            })
            .collect();
        marks.dedup();
        // While the board takes changes its forms are toggles on the chip; read-only, they read
        // as text. After the lock paper and files stay as made.
        let toggles =
            custom && all.len() > 1 && !(locked && matches!(k, Some(Kind::Paper | Kind::Files)));
        let off = custom && !(locked && super::stays_after_lock(z, t));
        let forms = if toggles {
            all.iter()
                .zip(labels)
                .map(|(w, l)| (l.unwrap_or_default(), on.contains(w)))
                .collect()
        } else {
            Vec::new()
        };
        // The toggles show the chosen form, and the software's chips have no mark: what was
        // written is said under the chip's name. A chip whose marks read as text has said it.
        let written = match part {
            // The toggles say SeedQR alone: the line under them says it is drawn in part.
            Some(_) if toggles => Text::of(EN.board_seedqr_drawn_in_part),
            _ => at_of(&m, z)
                .filter(|_| custom && t == Thing::Whole && (toggles || marks.is_empty()))
                .map_or_else(Text::new, |at| written_as(a, at)),
        };
        ChipView {
            chip: Chip::Placed(z, t),
            name: name_of(t),
            marks: if toggles {
                Text::new()
            } else {
                Text::joined(&marks, " · ")
            },
            forms,
            written,
            warn: p.is_some_and(|p| marked.contains(&(p, t))),
            link: matches!(t, Thing::Vault(v) if vault_places(v) > 1),
            off,
            menu: off,
        }
    };
    let zone = |z: Zone, at: At, p: Option<usize>, skip_vaults: bool| -> ZoneView {
        let held = faraday_plan::holds_at(&m, at);
        let mut ts: Vec<Thing> = Vec::new();
        for w in &held {
            for t in things_of(*w) {
                if (skip_vaults && matches!(t, Thing::Vault(_))) || ts.contains(&t) {
                    continue;
                }
                ts.push(t);
            }
        }
        ZoneView {
            zone: z,
            chips: ts.into_iter().map(|t| chip(z, t, &held, p)).collect(),
        }
    };
    let word = Words::of(&EN, i.medium).numbered();
    let nums = stick_numbers(&m);
    let stick_label = |n: usize| Text::fill(word, &[Text::num(n as u64).as_str()]);
    let cards: Vec<CardView> = (0..places)
        .map(|p| {
            let mut sticks: Vec<StickView> = (0..faraday_plan::sticks_at(&m, p))
                .map(|s| {
                    let vaults = faraday_plan::stick_vaults(&m, p, s)
                        .into_iter()
                        .map(|v| {
                            let held = faraday_plan::holds_at(&m, At::Stick(p, s));
                            let head = chip(Zone::Files(p, s), Thing::Vault(v), &held, Some(p));
                            let inside = zone(Zone::Vault(p, s, v), At::Vault(v), Some(p), false);
                            // A vault not made yet is made in the checklist: one is made only
                            // where it was set up before the keys.
                            let (sealed, sealed_short) = if v < shape.vaults {
                                // Where the file's name makes the band too long, the vault's
                                // number alone.
                                (
                                    Text::fill(EN.board_sealed, &[head.name.as_str()]),
                                    Text::fill(EN.board_sealed, &[vault_title(v).as_str()]),
                                )
                            } else {
                                (
                                    Text::fill(EN.board_sealed_made, &[head.name.as_str()]),
                                    Text::fill(EN.board_sealed_new, &[head.name.as_str()]),
                                )
                            };
                            VaultView {
                                head,
                                inside,
                                sealed,
                                sealed_short,
                            }
                        })
                        .collect();
                    StickView {
                        label: stick_label(nums.of(p, s)),
                        remove: BoardPress::RemoveStick(p, s),
                        vaults,
                        files: zone(Zone::Files(p, s), At::Stick(p, s), Some(p), true),
                    }
                })
                .collect();
            // The board's empty sticks after the plan's, their numbers following on.
            for k in 0..state.empty.get(p).copied().unwrap_or(0) {
                sticks.push(StickView {
                    label: stick_label(nums.empty(&state.empty, p, k)),
                    remove: BoardPress::RemoveEmpty(p),
                    vaults: Vec::new(),
                    files: ZoneView {
                        zone: Zone::Empty(p, k),
                        chips: Vec::new(),
                    },
                });
            }
            let alone: Alone = faraday_plan::alone_on(shape, a, mapped, At::Place(p));
            CardView {
                p,
                name: place_name(p),
                sticks,
                paper: zone(Zone::Paper(p), At::Place(p), Some(p), true),
                facts: codex32::facts(shape, a, mapped, p, alone),
                holds: (state.removing_place == Some(p) && !things[p].is_empty()).then(|| {
                    let held: Vec<Text> = things[p].iter().map(|&t| name_of(t)).collect();
                    Text::fill(
                        EN.board_place_holds,
                        &[place_name(p).as_str(), Text::joined(&held, ", ").as_str()],
                    )
                }),
            }
        })
        .collect();
    let has_software = m.iter().any(|s| s.at == At::Software);
    let has_files = m.iter().any(|s| s.at == At::Files);
    let software = (has_software || has_files).then(|| SoftView {
        title: software_title.clone(),
        scanned: zone(Zone::Scanned, At::Software, None, false),
        stick_label: stick_label(nums.files),
        stick: has_files.then(|| zone(Zone::SoftStick, At::Files, None, false)),
    });
    // How many places keep each thing: the numbered places, and the software place for the
    // description.
    let count = |t: Thing| -> usize {
        let soft = (has_software || has_files)
            && [At::Software, At::Files].iter().any(|&at| {
                faraday_plan::holds_at(&m, at)
                    .into_iter()
                    .any(|w| things_of(w).contains(&t))
            });
        things.iter().filter(|h| h.contains(&t)).count() + usize::from(soft)
    };
    let entry = |t: Thing| Entry {
        chip: Chip::List(t),
        name: name_of(t),
        count: count_text(count(t)),
        dim: false,
        faint: false,
        holds: None,
        menu: custom,
    };
    let seeds = (0..shape.seeds.len())
        .map(|s| {
            if shape.seeds[s].here || shape.seeds[s].shares {
                entry(Thing::Seed(s))
            } else {
                Entry {
                    count: Text::of(EN.board_not_here),
                    dim: true,
                    menu: false,
                    ..entry(Thing::Seed(s))
                }
            }
        })
        .collect();
    let passes = shape
        .here()
        .into_iter()
        .filter(|&s| shape.seeds[s].passphrase)
        .map(|s| entry(Thing::Pass(s)))
        .collect();
    // The shares are not offered one by one: one button adds them to the whole backup.
    let description = vec![entry(Thing::Whole)];
    let shown_vaults: Vec<usize> = {
        let named: Vec<usize> = m
            .iter()
            .filter_map(|s| match s.at {
                At::Vault(v) => Some(v),
                _ => None,
            })
            .collect();
        let n = named
            .iter()
            .map(|v| v + 1)
            .max()
            .unwrap_or(0)
            .max(shape.vaults);
        (0..n)
            .filter(|v| named.contains(v) || *v < shape.vaults)
            .collect()
    };
    let vaults: Vec<Entry> = shown_vaults
        .into_iter()
        .map(|v| {
            let held: Vec<Text> = faraday_plan::holds_at(&m, At::Vault(v))
                .into_iter()
                .flat_map(things_of)
                .map(name_of)
                .fold(Vec::new(), |mut acc, n| {
                    if !acc.contains(&n) {
                        acc.push(n);
                    }
                    acc
                });
            Entry {
                count: count_text(vault_places(v)),
                faint: !kept.contains(&v),
                holds: (state.removing == Some(v) && !held.is_empty()).then(|| {
                    Text::fill(
                        EN.board_vault_holds,
                        &[
                            name_of(Thing::Vault(v)).as_str(),
                            Text::joined(&held, ", ").as_str(),
                        ],
                    )
                }),
                ..entry(Thing::Vault(v))
            }
        })
        .collect();
    BoardView {
        places: cards,
        software,
        seeds,
        passes,
        description,
        splits: partials(i.policy, shape.splits, locked),
        partials: a.partials_on(),
        room: places < faraday_plan::codex32::max_places_of(shape, a),
        c32: codex32::groups(shape, a, &entry),
        parts: parts::groups(shape, a, &entry),
        vault_keeps: vaults
            .iter()
            .filter_map(|e| match e.chip.thing() {
                Thing::Vault(v) => Some((v, a.keeps_plan(v))),
                _ => None,
            })
            .collect(),
        vaults,
        vault_room: a.vault_room(shape),
        software_entry: (!has_software && !locked).then(|| entry(Thing::Software)),
        ready: if custom && !crate::brk("the_ready_plans_are_offered_while_the_board_is_read_only")
            || locked
        {
            Vec::new()
        } else {
            Ready::offered(shape)
                .into_iter()
                .map(|r| (r, r.is(shape, a)))
                .collect()
        },
        warnings,
        locked,
        custom,
        check: mapped.check(i.compute, shape, a),
        shape: shape.clone(),
    }
}

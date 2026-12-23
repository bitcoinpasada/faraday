//! A chip's menu: a list chip's **Add to…**, a placed chip's **Move to…**, **Copy to…** and
//! **Take off**, and a seed's **Krux code…** (`docs/BACKUP-FLOW.md` §17.20 on `main`), worked
//! out on the press that opens it, as the plan is (a map read), and read by the drawing.

use faraday_kernel::medium::Words;
use faraday_plan::{Answers, At, Shape, Spot};
use faraday_port::values::Medium as Removable;
use faraday_strings::EN;
use faraday_text::Text;

use super::lines::{software_name, stick_numbers};
use super::view::{place_name, thing_name, vault_title};
use super::{BoardPress, Chip, Thing, Zone, at_of, takes, target, things_of};

/// What a chip's menu does with the box chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    /// **Add to…**: a list chip placed, as a drop from the list.
    Add,
    /// **Move to…**: a placed chip leaves its box for the one chosen.
    Move,
    /// **Copy to…**: a placed chip also kept in the box chosen, as a second drop from the list
    /// keeps it.
    Copy,
    /// **Krux code…** in a seed chip's menu: the boxes the seed's Krux code can go to.
    Kef,
}

/// One row of a chip's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuRow {
    /// A place's name, over the boxes there.
    Head(Text),
    /// A choice: what it reads, and the press it is.
    Item(Text, BoardPress),
    /// A divider between groups of choices.
    Divider,
    /// A choice not available: what it reads, and why under it.
    Off(Text, Text),
}

/// A chip's menu while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    /// The chip whose dots opened it.
    pub chip: Chip,
    /// What a box chosen does; `None` at a placed chip's first level (**Move to…**, **Copy
    /// to…**, **Take off**).
    pub verb: Option<Verb>,
    /// Its title: "Add to…", "Move to…", "Copy to…", or the chip's name.
    pub title: Text,
    /// Its rows, in order.
    pub rows: Vec<MenuRow>,
    /// Open from the narrow column's Add sheet, which closing it returns to.
    pub from_list: bool,
}

impl Menu {
    /// Its choices' presses, in order.
    pub fn presses(&self) -> Vec<BoardPress> {
        self.rows
            .iter()
            .filter_map(|r| match r {
                MenuRow::Item(_, p) => Some(*p),
                MenuRow::Head(_) | MenuRow::Divider | MenuRow::Off(..) => None,
            })
            .collect()
    }
}

/// What a menu is worked out from.
pub struct Input<'a> {
    /// The wallet's shape.
    pub shape: &'a Shape,
    /// What has been answered in the flow.
    pub answers: &'a Answers,
    /// The wallet's flow is past its lock.
    pub locked: bool,
    /// The empty sticks each place has on the board.
    pub empty: &'a [usize],
    /// The removable medium in use.
    pub medium: Removable,
    /// Whether a Krux code can be made of seed `i`: 12 or 24 words of the English list, held
    /// here.
    pub kef_offered: &'a dyn Fn(usize) -> bool,
}

/// The first level of a menu opened on `c`, its title and rows.
pub fn open(c: Chip, i: &Input<'_>, from_list: bool) -> Menu {
    let (verb, title, rows) = match c {
        Chip::List(_) => (Some(Verb::Add), Text::of(EN.board_menu_add), add_rows(c, i)),
        Chip::Placed(z, t) => (None, thing_name(i.shape, i.answers, t), top(z, t, i)),
    };
    Menu {
        chip: c,
        verb,
        title,
        rows,
        from_list,
    }
}

/// A list chip's first menu level: the boxes it can be added to, and for a seed, past a divider,
/// **Krux code…**, dimmed with the reason under it for a seed that cannot have one. Only before
/// the lock, once the board takes changes, and for a seed here.
fn add_rows(c: Chip, i: &Input<'_>) -> Vec<MenuRow> {
    let mut rows = boxes(c, i);
    let Chip::List(Thing::Seed(s)) = c else {
        return rows;
    };
    if !i.answers.custom || i.locked || !i.shape.seeds.get(s).is_some_and(|x| x.here) {
        return rows;
    }
    if !rows.is_empty() {
        rows.push(MenuRow::Divider);
    }
    rows.push(
        if (i.kef_offered)(s)
            || crate::brk(
                "the_krux_row_is_offered_only_for_a_12_or_24_word_english_seed_before_the_lock",
            )
        {
            MenuRow::Item(Text::of(EN.board_menu_kef), BoardPress::MenuVerb(Verb::Kef))
        } else {
            MenuRow::Off(Text::of(EN.board_menu_kef), Text::of(EN.kef_not_offered))
        },
    );
    rows
}

/// A placed chip's first menu level: **Move to…** and **Copy to…** where there is a box to go
/// to, and **Take off**. A share is handed out by Faraday and not copied by hand, so it has no
/// Copy to….
fn top(z: Zone, t: Thing, i: &Input<'_>) -> Vec<MenuRow> {
    let any_box = boxes(Chip::Placed(z, t), i)
        .iter()
        .any(|r| matches!(r, MenuRow::Item(..)));
    let mut rows = Vec::new();
    if any_box {
        rows.push(MenuRow::Item(
            Text::of(EN.board_menu_move),
            BoardPress::MenuVerb(Verb::Move),
        ));
        if !matches!(t, Thing::Share(_)) || crate::brk("a_share_is_moved_but_not_copied") {
            rows.push(MenuRow::Item(
                Text::of(EN.board_menu_copy),
                BoardPress::MenuVerb(Verb::Copy),
            ));
        }
    }
    rows.push(MenuRow::Item(
        Text::of(EN.board_take_off),
        BoardPress::Off(z, t),
    ));
    rows
}

/// Whether a box already keeps the item: a drop there changes nothing. For a vault's stick, a
/// place that keeps one.
fn keeps(m: &[Spot], t: Thing, z: Zone) -> bool {
    match (t, z) {
        (Thing::Vault(v), Zone::Card(p)) => (0..faraday_plan::sticks_at(m, p))
            .any(|s| faraday_plan::stick_vaults(m, p, s).contains(&v)),
        (_, Zone::NewStick(_) | Zone::Empty(..)) => false,
        _ => at_of(m, z).is_some_and(|at| {
            faraday_plan::holds_at(m, at)
                .into_iter()
                .any(|w| things_of(w).contains(&t))
        }),
    }
}

/// Every box chip `c`'s item can go to, from the plan's map: grouped under each place's name, its
/// paper, each stick's files, each stick's vault, its empty sticks and **New stick**; then the
/// software place. Only a box that takes the item in some form ([`takes`]), and not one that
/// keeps it already.
pub fn boxes(c: Chip, i: &Input<'_>) -> Vec<MenuRow> {
    let (shape, a, locked) = (i.shape, i.answers, i.locked);
    let m = faraday_plan::stored_map(shape, a);
    let t = c.thing();
    let item = |label: Text, z: Zone| MenuRow::Item(label, BoardPress::MenuTo(z));
    if t == Thing::Software {
        if locked {
            return Vec::new();
        }
        return vec![
            MenuRow::Head(software_name(a)),
            item(Text::of(EN.board_scanned_zone), Zone::Scanned),
        ];
    }
    let from = match c {
        Chip::Placed(z, _) => Some(z),
        Chip::List(_) => None,
    };
    let ok = |z: Zone| Some(z) != from && takes(shape, target(z, t), t, locked) && !keeps(&m, t, z);
    let word = Words::of(&faraday_strings::EN, i.medium).numbered();
    let nums = stick_numbers(&m);
    let stick = |n: usize| Text::fill(word, &[Text::num(n as u64).as_str()]);
    let files = |label: &Text| Text::fill(EN.board_menu_files, &[label.as_str()]);
    let mut rows = Vec::new();
    for p in 0..faraday_plan::places_of(&m).max(1) {
        let n = faraday_plan::sticks_at(&m, p);
        let k = i.empty.get(p).copied().unwrap_or(0);
        let mut zones: Vec<(Text, Zone)> = Vec::new();
        if let Thing::Vault(_) = t {
            // A vault's stick goes on any stick of the place, whether it carries a vault or
            // not, or on a new one.
            for s in 0..n {
                zones.push((stick(nums.of(p, s)), Zone::Files(p, s)));
            }
            for e in 0..k {
                zones.push((stick(nums.empty(i.empty, p, e)), Zone::Empty(p, e)));
            }
        } else {
            zones.push((Text::of(EN.board_paper), Zone::Paper(p)));
            for s in 0..n {
                let label = stick(nums.of(p, s));
                zones.push((files(&label), Zone::Files(p, s)));
                for v in faraday_plan::stick_vaults(&m, p, s) {
                    zones.push((
                        Text::fill(
                            EN.board_menu_vault,
                            &[label.as_str(), vault_title(v).as_str()],
                        ),
                        Zone::Vault(p, s, v),
                    ));
                }
            }
            for e in 0..k {
                zones.push((files(&stick(nums.empty(i.empty, p, e))), Zone::Empty(p, e)));
            }
        }
        zones.push((Text::of(EN.board_menu_new_stick), Zone::NewStick(p)));
        let zones: Vec<MenuRow> = zones
            .into_iter()
            .filter(|(_, z)| ok(*z))
            .map(|(l, z)| item(l, z))
            .collect();
        if !zones.is_empty() {
            rows.push(MenuRow::Head(place_name(p)));
            rows.extend(zones);
        }
    }
    // The software place, where the board has one.
    let has_software = m.iter().any(|s| s.at == At::Software);
    let has_files = m.iter().any(|s| s.at == At::Files);
    if has_software || has_files {
        let mut zones = vec![(Text::of(EN.board_scanned_zone), Zone::Scanned)];
        if has_files {
            zones.push((files(&stick(1)), Zone::SoftStick));
        }
        let zones: Vec<MenuRow> = zones
            .into_iter()
            .filter(|(_, z)| ok(*z))
            .map(|(l, z)| item(l, z))
            .collect();
        if !zones.is_empty() {
            rows.push(MenuRow::Head(software_name(a)));
            rows.extend(zones);
        }
    }
    rows
}

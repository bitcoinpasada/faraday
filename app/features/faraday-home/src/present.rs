use faraday_kernel::session::{FileKind, Jobs, WaitingItem};
use faraday_kernel::{Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::lead::LeadModel;
use faraday_organisms::nav::{FirstActionsModel, Raise, WaysModel};
use faraday_organisms::{ButtonModel, FabModel, Icon, Offered, Shown, Style};
use faraday_present::{Present, offer};
use faraday_templates::menu_page::{Body, Face, Mark, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use faraday_strings::Strings;
use faraday_text::Text;

use crate::lead::{Lead, jobs, make, phone, pick, small_panel};
use crate::{Home, Model, Msg, Place, Press, SCROLL, State, TILE_SCROLL};

/// The offered press: the one gate decides (04 V11).
fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    // A press of the session's rows (a job's) is gated by the session's own rule.
    if let Press::Session(p) = &press
        && let Some(why) = p.refuses(view)
    {
        return Offered::Refused(press, faraday_present::refused(&why));
    }
    offer::<Press, Home>(state, &Msg::Press(press.clone()), press, view)
}

impl Present for Home {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        present_with(state, view, show, &Jobs::default())
    }
}

/// Home as [`Present::present`] builds it, with the jobs the other owners hold (the frame hands
/// them in): the lead is the first of them (`docs/HOME.md` §2).
pub fn present_with<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
    held: &Jobs,
) -> Model<'s> {
    let s = show.strings();
    let by = faraday_present::window_by(view);
    let small = small_panel(&view.facts.display, by);
    let phone = phone(&view.facts.display, by);
    let (lead, sections) = if small {
        // The Pi's lead falls back to Make a new wallet, the last job; the places, then Lock
        // and Power off at the foot.
        let mut waiting = jobs(view, s, held, !loaded(view));
        waiting.push(make(s));
        (
            lead_model(state, view, held, waiting),
            vec![places(state, view, show, false), foot(state, view, s)],
        )
    } else if phone {
        // On the phone nothing leads but a job: Make a new wallet is the first of the first
        // actions, which stand while nothing is loaded.
        let mut sections = Vec::new();
        if !loaded(view) {
            sections.push(first_actions(state, view, s));
        }
        sections.push(places(state, view, show, true));
        (
            lead_model(state, view, held, jobs(view, s, held, !loaded(view))),
            sections,
        )
    } else {
        // The wide Home's menu pane holds the first actions alone, which the template stands
        // there: its jobs and wallets are the session pane's.
        (None, Vec::new())
    };
    let page = MenuPageModel::new(
        SCROLL,
        2,
        sections,
        Panes {
            left: Left::Session(Mode::Home),
            tile: Tile::Fill,
            narrow: Narrow::OneColumn,
            tile_scroll: TILE_SCROLL,
        },
    )
    .with_lead(lead);
    // The Pi's Home draws no search row (`docs/HOME.md` §1): its head, the box, the lead, the
    // places, one full-width row each, and the foot. The phone's row has its first actions
    // under it; the others' search is in the bar, with the three first actions beside it
    // where one column holds them, and the four are the menu pane's where the pair stands.
    // Scan floats on the Pi's and the phone's, where there is no rail to hold it
    // (`docs/LAYOUT.md` §15), and stands while the adapter lists a camera.
    let page = if small {
        page.with_floating(scan(state, view, s))
    } else if phone {
        page.with_floating(scan(state, view, s)).with_search(None)
    } else {
        page.with_first_actions(first_row(state, view, s))
            .with_search(Some(ways(state, view, s)))
    };
    Model { page }
}

/// The floating Scan: the camera's read goes where `docs/SCANNING.md` §4.2 sends it. Drawn only
/// while the adapter lists a camera, as the navigation's Scan stands.
fn scan<'s>(state: &State, view: &View<'s>, s: &'s Strings) -> FabModel<'s, Press> {
    FabModel {
        icon: Icon::Scan,
        label: Shown::plain(s.compact_scan),
        offered: if view.facts.cameras.is_empty() {
            Offered::No
        } else {
            gate(state, view, Press::Scan)
        },
    }
}

/// Whether anything is loaded: a key, a wallet or an open vault (`docs/HOME.md` §1).
fn loaded(view: &View<'_>) -> bool {
    !view.session.key_ids().is_empty()
        || !view.session.wallets().is_empty()
        || view.vaults.open().ids().next().is_some()
}

/// Home's first actions beside the search: New wallet, Restore and Spend from backup, tonal and
/// text only (F323), and the one Start button that stands for them where they do not fit.
fn ways<'s>(state: &State, view: &View<'s>, s: &'s Strings) -> WaysModel<'s, Press> {
    let button = |label: &'static str, press: Press, style: Style| {
        ButtonModel::new(Shown::plain(label), style, gate(state, view, press))
    };
    WaysModel {
        pills: vec![
            button(s.home_ways_new_short, Press::Make, Style::Tonal),
            button(s.home_ways_restore_short, Press::Restore, Style::Tonal),
            button(s.home_ways_spend_short, Press::SpendBackup, Style::Tonal),
        ],
        start: ButtonModel::new(
            Shown::plain(s.home_ways_start),
            Style::Filled,
            gate(state, view, Press::Start),
        ),
        pills_ok: true,
        raise: Some(Raise::Level),
    }
}

/// Home's four first actions, which the menu page template stands as a row of pills at the top of
/// the menu pane where the pair stands (F350 point 10): New wallet, Restore, Spend from a backup
/// and Tips, tonal and text only.
fn first_row<'s>(state: &State, view: &View<'s>, s: &'s Strings) -> FirstActionsModel<'s, Press> {
    let button = |label: &'static str, press: Press| {
        ButtonModel::new(Shown::plain(label), Style::Tonal, gate(state, view, press))
    };
    FirstActionsModel {
        pills: vec![
            button(s.home_ways_new_short, Press::Make),
            button(s.home_ways_restore_short, Press::Restore),
            button(s.home_ways_spend_short, Press::SpendBackup),
            button(s.home_ways_tips, Press::Tips),
        ],
        raise: Some(Raise::Level),
    }
}

/// The lead as the one row the template places: the job's icon and line, what the gate offers.
fn lead_model<'s>(
    state: &State,
    view: &View<'s>,
    held: &Jobs,
    jobs: Vec<Lead>,
) -> Option<LeadModel<'s, Press>> {
    // A flow whose row stands in the compact box is not the lead's too (`main`'s `lead_job`).
    let shown: Vec<_> = held.progress.iter().map(|f| f.going).collect();
    let lead = pick(jobs, &shown)?;
    Some(LeadModel {
        icon: lead.icon,
        line: Shown::made(lead.line),
        offered: gate(state, view, lead.press),
        why: Shown::plain(""),
    })
}

/// The phone's first actions while nothing is loaded: Make a new wallet, Restore an existing
/// wallet and Spend from a backup, each a face with its full heading and
/// no line, stacked as Wallets start's ways in are.
fn first_actions<'s>(state: &State, view: &View<'s>, s: &'s Strings) -> Section<'s, Press> {
    let way = |icon: Icon, name: &'static str, press: Press| Face {
        mark: Mark::Beside(icon.into()),
        name: Shown::plain(name),
        line: Shown::plain(""),
        warn: false,
        tags: Vec::new(),
        offered: gate(state, view, press),
    };
    let faces = vec![
        way(Icon::Flag, s.start_make_a_new_wallet, Press::Make),
        way(Icon::Wallet, s.start_restore_an_existing, Press::Restore),
        way(Icon::Sign, s.catalog_spend_backup, Press::SpendBackup),
    ];
    Section {
        label: None,
        body: Body::Tiles(faces),
    }
}

/// The Pi's foot: Lock while something is held (by the test the bar's rows use) and Power off, two
/// outlined buttons side by side, or Power off alone across the page.
fn foot<'s>(state: &State, view: &View<'s>, s: &'s Strings) -> Section<'s, Press> {
    let button = |label: &'static str, press: Press| {
        ButtonModel::new(
            Shown::plain(label),
            Style::Outlined,
            gate(state, view, press),
        )
    };
    let holds = view.facts.holds;
    let mut buttons = Vec::new();
    if holds.kept || holds.typed || holds.session {
        buttons.push(button(s.compact_lock, Press::Lock));
    }
    buttons.push(button(s.nav_power_off, Press::PowerOff));
    Section {
        label: None,
        body: Body::Block(Content(vec![Block::Buttons(buttons)])),
    }
}

/// Whether a wallet is known: loaded, in an open vault or remembered of a locked one. Backups lists
/// each (`main`'s `backup_counts`).
fn wallet_known(view: &View<'_>) -> bool {
    let vaults = view.vaults;
    let mut open = vaults.open().ids().filter_map(|id| vaults.contents_of(id));
    !view.session.wallets().is_empty()
        || open.any(|held| !held.wallets.is_empty())
        || vaults
            .remembered()
            .iter()
            .any(|r| !r.contents.wallets.is_empty())
}

/// The places Home lists as tiles, each with what it holds (`docs/HOME.md` §6.2): the Pi's in the
/// panel's order, Wallets, Check, Backups (while a wallet is known), Files, Vaults, Tools, Guide
/// and Settings; the phone's with Check first and no Guide.
fn places<'s>(state: &State, view: &View<'s>, show: &Show<'s>, phone: bool) -> Section<'s, Press> {
    let s = show.strings();
    let session = view.session;
    let count = |n: usize| match n {
        0 => Shown::plain(""),
        n => Shown::made(Text::of(&Text::num(n as u64))),
    };
    let tile = |icon: Icon, name: &'static str, line: Shown<'s>, press: Press| Face {
        mark: Mark::Beside(icon.into()),
        name: Shown::plain(name),
        line,
        warn: false,
        tags: Vec::new(),
        offered: gate(state, view, press),
    };
    let wallets = tile(
        Icon::Wallet,
        s.compact_wallets,
        count(session.wallets().len()),
        Press::Place(Place::Wallets),
    );
    let check = tile(
        Icon::Verified,
        s.compact_check,
        Shown::plain(""),
        Press::Place(Place::Check),
    );
    let unbacked = session
        .waiting()
        .iter()
        .filter(|item| matches!(item, WaitingItem::Held(_)))
        .count();
    let backups = wallet_known(view).then(|| {
        tile(
            Icon::Shield,
            s.compact_backups,
            if unbacked == 0 {
                Shown::plain("")
            } else {
                Shown::made(Text::fill(
                    s.home_ways_not_backed,
                    &[&faraday_text::text!("{}", unbacked)],
                ))
            },
            Press::Place(Place::Backups),
        )
    });
    let files = faraday_text::text!(
        "{} \u{b7} {}",
        session.inbox().len(),
        session.outbox().len()
    );
    let files = tile(
        Icon::File,
        s.compact_files,
        Shown::made(files),
        Press::Place(Place::Files),
    );
    let open = view.vaults.open().ids().count();
    let locked = session
        .inbox()
        .iter()
        .filter(|f| f.kind == FileKind::Vault)
        .count();
    let vaults = tile(
        Icon::Lock,
        s.compact_vaults,
        if open > 0 {
            Shown::made(Text::fill(
                s.compact_open,
                &[&faraday_text::text!("{}", open)],
            ))
        } else if locked > 0 {
            Shown::made(Text::fill(
                s.compact_locked,
                &[&faraday_text::text!("{}", locked)],
            ))
        } else {
            Shown::plain("")
        },
        Press::Place(Place::Vaults),
    );
    let tools = tile(
        Icon::Tools,
        s.compact_tools,
        Shown::plain(""),
        Press::Place(Place::Tools),
    );
    let guide = tile(Icon::Help, s.compact_guide, Shown::plain(""), Press::Guide);
    let settings = tile(
        Icon::Settings,
        s.compact_settings,
        Shown::plain(""),
        Press::Place(Place::Settings),
    );
    let tiles = if phone {
        vec![
            Some(check),
            Some(wallets),
            backups,
            Some(files),
            Some(vaults),
            Some(tools),
            Some(settings),
        ]
    } else {
        vec![
            Some(wallets),
            Some(check),
            backups,
            Some(files),
            Some(vaults),
            Some(tools),
            Some(guide),
            Some(settings),
        ]
    };
    Section {
        label: None,
        body: Body::Tiles(tiles.into_iter().flatten().collect()),
    }
}

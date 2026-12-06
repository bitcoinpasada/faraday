use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::WalletView;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::{Icon, Offered, Shown};
use faraday_present::{Present, offer};
use faraday_strings::Strings;
use faraday_templates::menu_page::{Body, Face, Mark, MenuPageModel, PairTile, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};
use faraday_text::Text;

use crate::{Model, Msg, Press, Refusal, SCROLL, State, TILE_SCROLL, Wallets, Ways};

/// The panes Wallets and a wallet's page declare: This session at the left, the page's tile at
/// the right (`docs/HUB-LAYOUT.md` §1).
fn panes() -> Panes {
    Panes {
        left: Left::Session(Mode::Wallets),
        tile: Tile::Card,
        stacks: false,
        narrow: Narrow::OneColumn,
        tile_scroll: TILE_SCROLL,
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::Gone => Line::Fixed(show.strings().wallets_no_wallet_loaded),
            Refusal::Checking => Line::Fixed(show.strings().wallets_checking_passphrase),
            Refusal::NotInWallet => Line::Fixed(show.strings().wallets_tick_not_in_wallet),
        }
    }
}

impl Refused for Refusal {}

/// The most wallets the page lists before "more" (two rows of two, `main`'s `wallet_rows`).
const LISTED: usize = 4;

/// How far a wallet stands from spending here (`main`'s `readiness`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Ready {
    /// None of its keys is loaded.
    Watch,
    /// Some of its keys are loaded, not enough to spend.
    Some,
    /// Enough keys are loaded to meet its quorum.
    Spend,
}

/// The seeds a wallet is made of, each once: the fingerprints of its keys, or of the one key a
/// silent payments wallet's two halves come from.
fn seeds_of(policy: &WalletPolicy) -> Vec<Fingerprint> {
    let mut fps: Vec<Fingerprint> = Vec::new();
    let all = policy
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .chain(policy.silent().map(|r| r.fingerprint));
    for f in all {
        if !fps.contains(&f) {
            fps.push(f);
        }
    }
    fps
}

/// `(seeds a spend needs, seeds or keys)` as `main`'s `quorum`: the script's own where it states
/// one; where it states none (MuSig2, miniscript, a tree) every seed, never one, as the ways to
/// spend are not worked out here.
pub(crate) fn needs(policy: &WalletPolicy) -> (usize, usize) {
    if let Some(stated) = policy.quorum() {
        return stated;
    }
    let n = seeds_of(policy).len().max(1);
    (n, n)
}

/// Where a wallet stands: the seeds it needs to spend against those here, a seed counted once
/// where the script states no quorum and a key slot each where it does.
pub(crate) fn ready_of(policy: &WalletPolicy, loaded: &[Fingerprint]) -> (Ready, usize, usize) {
    let (need, _) = needs(policy);
    let here = if policy.quorum().is_some() {
        policy
            .keys()
            .iter()
            .filter(|k| k.fingerprint().is_some_and(|f| loaded.contains(&f)))
            .count()
    } else {
        seeds_of(policy)
            .iter()
            .filter(|f| loaded.contains(f))
            .count()
    };
    let ready = if here >= need {
        Ready::Spend
    } else if here > 0 {
        Ready::Some
    } else {
        Ready::Watch
    };
    (ready, here, need)
}

/// A wallet's shape, as the card lists it: "2 of 3" or "single key" (a wallet of one seed and
/// one key).
pub(crate) fn shape(policy: &WalletPolicy, s: &Strings) -> Text {
    let (m, n) = needs(policy);
    if n > 1 || policy.keys().len() > 1 {
        Text::fill(s.sidebar_count, &[&m.to_string(), &n.to_string()])
    } else {
        Text::of(s.sidebar_single_key)
    }
}

/// A wallet's face: its name, its shape and whether the keys here spend for it.
fn face<'s>(
    state: &State,
    view: &View<'s>,
    w: &WalletView,
    loaded: &[Fingerprint],
    s: &Strings,
) -> Face<'s, Press> {
    let (ready, here, need) = ready_of(&w.policy, loaded);
    let (here, need) = (here.to_string(), need.to_string());
    let words = match ready {
        Ready::Spend => Text::fill(s.wallet_rows_can_spend, &[&here, &need]),
        Ready::Some => Text::fill(s.wallet_rows_of_here, &[&here, &need]),
        Ready::Watch => Text::of(s.wallet_rows_watch_only),
    };
    Face {
        mark: Mark::Beside(Icon::Wallet.into()),
        name: Shown::made(Text::of(w.name.as_str())),
        line: Shown::made(Text::of(&format!(
            "{} \u{b7} {}",
            shape(&w.policy, s).as_str(),
            words.as_str()
        ))),
        warn: false,
        tags: Vec::new(),
        offered: gate(state, view, Press::Open(w.id)),
    }
}

/// The wallets held, the ones that can spend first, two rows of two and then "more".
fn wallets<'s>(state: &State, view: &View<'s>, s: &Strings) -> Vec<Face<'s, Press>> {
    let loaded: Vec<Fingerprint> = view.session.keys().all().map(|k| k.fingerprint).collect();
    let held = view.session.wallets();
    let mut order: Vec<&WalletView> = held.iter().collect();
    order.sort_by_key(|w| core::cmp::Reverse(ready_of(&w.policy, &loaded).0));
    let mut faces: Vec<Face<'s, Press>> = order
        .iter()
        .take(LISTED)
        .map(|w| face(state, view, w, &loaded, s))
        .collect();
    if order.len() > LISTED {
        faces.push(Face {
            mark: Mark::None,
            name: Shown::made(Text::fill(
                s.wallet_rows_more,
                &[&(order.len() - LISTED).to_string()],
            )),
            line: Shown::plain(""),
            warn: false,
            tags: Vec::new(),
            offered: Offered::No,
        });
    }
    faces
}

/// The offered press: the one gate decides (04 V11).
fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, Wallets>(state, &Msg::Press(press.clone()), press, view)
}

/// The ways in, in Home's order: Make a new wallet, Restore an existing wallet, Spend from a
/// backup, Add a key and, where `new_key`, Make a new key (the four neutral ones without it, as
/// the pair's tile has them). A way in whose child is not built is not drawn.
fn ways<'s>(
    state: &State,
    built: Ways,
    view: &View<'s>,
    s: &'s Strings,
    new_key: bool,
) -> Vec<Face<'s, Press>> {
    let way = |icon: Icon, name: &'static str, line: &'static str, press: Press| Face {
        mark: Mark::Beside(icon.into()),
        name: Shown::plain(name),
        line: Shown::plain(line),
        warn: false,
        tags: Vec::new(),
        offered: gate(state, view, press),
    };
    let mut ways = Vec::new();
    if built.create {
        ways.push(way(
            Icon::Flag,
            s.start_make_a_new_wallet,
            s.start_create_line,
            Press::Make,
        ));
    }
    if built.restore {
        ways.push(way(
            Icon::Wallet,
            s.start_restore_an_existing,
            s.start_from_its_backups,
            Press::Restore,
        ));
    }
    if built.spend_backup {
        ways.push(way(
            Icon::Sign,
            s.start_spend_backup,
            s.start_a_stick_words,
            Press::SpendBackup,
        ));
    }
    if built.add_key {
        ways.push(way(
            Icon::Keys,
            s.start_add_a_key,
            s.start_keys_first_wallets,
            Press::AddKey,
        ));
    }
    if built.new_key && new_key {
        ways.push(way(
            Icon::Keys,
            s.catalog_make_a_new_key,
            s.catalog_make_key_start_line,
            Press::NewKey,
        ));
    }
    ways
}

impl Present for Wallets {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        page(
            state,
            crate::Page::WalletsStart,
            Ways::default(),
            view,
            show,
        )
    }
}

/// The model of one of the two pages: Wallets start lists the wallets and the five ways in;
/// Wallets shows the card and chart of the wallet chosen (the first held when none was), and the
/// same as Wallets start where none is held. On the wide layout Wallets start's tile is headed
/// Wallets and lists the wallets alone, the four neutral ways in at its foot
/// (`docs/MENU-PAGE.md` §8).
pub fn page<'s>(
    state: &'s State,
    page: crate::Page,
    built: Ways,
    view: &View<'s>,
    show: &Show<'s>,
) -> Model<'s> {
    {
        let s = show.strings();
        let mut sections = Vec::new();
        let held_wallets = view.session.wallets();
        let chosen = state
            .shown()
            .and_then(|id| held_wallets.iter().find(|w| w.id == id))
            .or_else(|| held_wallets.first());
        let tile = match (page, chosen) {
            (crate::Page::Wallets, Some(w)) => {
                sections.push(Section {
                    label: None,
                    body: Body::Block(crate::card::content(state, view, show, w)),
                });
                None
            }
            (crate::Page::Wallets | crate::Page::WalletsStart, _) => {
                let held = wallets(state, view, s);
                let listed = (!held.is_empty()).then(|| Section {
                    label: Some(Shown::plain(s.start_wallets)),
                    body: Body::Tiles(wallets(state, view, s)),
                });
                if !held.is_empty() {
                    sections.push(Section {
                        label: Some(Shown::plain(s.start_your_wallets)),
                        body: Body::Tiles(held),
                    });
                }
                sections.push(Section {
                    label: None,
                    body: Body::Tiles(ways(state, built, view, s, true)),
                });
                Some(PairTile {
                    sections: listed.into_iter().collect(),
                    foot: Some(Section {
                        label: None,
                        body: Body::Tiles(ways(state, built, view, s, false)),
                    }),
                })
            }
        };
        let page = MenuPageModel::new(SCROLL, usize::MAX, sections, panes()).with_search(None);
        let page = match tile {
            Some(tile) => page.with_tile(tile),
            None => page,
        };
        Model { page }
    }
}

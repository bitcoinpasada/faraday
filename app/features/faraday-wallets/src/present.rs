use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::WalletView;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::{Icon, Offered, Shown};
use faraday_present::{Present, offer};
use faraday_strings::Strings;
use faraday_templates::menu_page::{Body, Face, Mark, MenuPageModel, Section};
use faraday_text::Text;

use crate::{Model, Msg, Press, Refusal, SCROLL, State, Wallets};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::Gone => Line::Fixed(show.strings().wallets_no_wallet_loaded),
        }
    }
}

impl Refused for Refusal {}

/// The most wallets the page lists before "more" (two rows of two, `main`'s `wallet_rows`).
const LISTED: usize = 4;

/// How far a wallet stands from spending here (`main`'s `readiness`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Ready {
    /// None of its keys is loaded.
    Watch,
    /// Some of its keys are loaded, not enough to spend.
    Some,
    /// Enough keys are loaded to meet its quorum.
    Spend,
}

/// How many of the policy's keys are loaded.
pub(crate) fn held_here(policy: &WalletPolicy, loaded: &[Fingerprint]) -> usize {
    policy
        .keys()
        .iter()
        .filter(|k| k.fingerprint().is_some_and(|f| loaded.contains(&f)))
        .count()
}

/// Where a wallet stands: the keys it needs to spend (a single key, one) against those here.
pub(crate) fn ready_of(policy: &WalletPolicy, loaded: &[Fingerprint]) -> (Ready, usize, usize) {
    let need = policy.quorum().map_or(1, |(m, _)| m);
    let here = held_here(policy, loaded);
    let ready = if here >= need {
        Ready::Spend
    } else if here > 0 {
        Ready::Some
    } else {
        Ready::Watch
    };
    (ready, here, need)
}

/// A wallet's shape, as the card lists it: "2 of 3" or "single key".
pub(crate) fn shape(policy: &WalletPolicy, s: &Strings) -> Text {
    match policy.quorum() {
        Some((m, n)) => Text::fill(s.sidebar_count, &[&m.to_string(), &n.to_string()]),
        None => Text::of(s.sidebar_single_key),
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

/// The ways in this feature opens. Add a key and Make a new key belong to the keys area.
fn ways<'s>(state: &State, view: &View<'s>, s: &'s Strings) -> Vec<Face<'s, Press>> {
    let way = |icon: Icon, name: &'static str, line: &'static str, press: Press| Face {
        mark: Mark::Beside(icon.into()),
        name: Shown::plain(name),
        line: Shown::plain(line),
        warn: false,
        tags: Vec::new(),
        offered: gate(state, view, press),
    };
    vec![
        way(
            Icon::Flag,
            s.start_make_a_new_wallet,
            s.start_create_line,
            Press::Make,
        ),
        way(
            Icon::Wallet,
            s.start_restore_an_existing,
            s.start_from_its_backups,
            Press::Restore,
        ),
        way(
            Icon::Sign,
            s.start_spend_backup,
            s.start_a_stick_words,
            Press::SpendBackup,
        ),
    ]
}

impl Present for Wallets {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        page(state, crate::Page::WalletsStart, view, show)
    }
}

/// The model of one of the two pages: Wallets start lists the wallets and the ways in; Wallets
/// shows the card and chart of the wallet chosen (the first held when none was), and the same as
/// Wallets start where none is held.
pub fn page<'s>(
    state: &'s State,
    page: crate::Page,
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
        match (page, chosen) {
            (crate::Page::Wallets, Some(w)) => sections.push(Section {
                label: None,
                body: Body::Block(crate::card::content(state, view, show, w)),
            }),
            (crate::Page::Wallets | crate::Page::WalletsStart, _) => {
                let held = wallets(state, view, s);
                if !held.is_empty() {
                    sections.push(Section {
                        label: Some(Shown::plain(s.start_your_wallets)),
                        body: Body::Tiles(held),
                    });
                }
                sections.push(Section {
                    label: None,
                    body: Body::Tiles(ways(state, view, s)),
                });
            }
        }
        Model {
            page: MenuPageModel {
                scroll: SCROLL,
                row: None,
                most_columns: usize::MAX,
                fixed_columns: None,
                bar_still: false,
                panes: None,
                sections,
                above: None,
                results: None,
                details: None,
                on_placed: None,
                glide: None,
                tile_scroll: None,
                own: None,
            },
        }
    }
}

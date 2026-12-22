//! What Explore's pages say (04 §2): the model `present` works out from what Explore holds and the
//! session shows. Drawing reads it and works nothing out.

use std::borrow::Cow;

use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::ScriptType;
use faraday_kernel::{CodeOf, KeyId, Show, View};
use faraday_keys::{Reveal, Revealed};
use faraday_organisms::FieldEdit;
use faraday_organisms::session_pane::SessionPaneModel;
use faraday_present::SessionPress;
use faraday_strings::Strings;
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};
use faraday_text::Text;
use faraday_text_field::State as Field;

use super::shown::address_path;
use super::state::{AccountOf, ListOf, MakeWhy, preset};
use super::update::{account_of, read_of};
use super::{ExplorePress, PRESETS, Tab};
use crate::path::{DEPTHS, PAGE, PathError, implied_script};
use crate::{Addresses, Press, Script, State, Why};

/// A secret text lent for one frame: held by Explore's eyes, or lent by the key store.
pub enum Lent<'s> {
    Held(&'s str),
    Revealed(Revealed<'s>),
}

impl Lent<'_> {
    pub fn as_str(&self) -> &str {
        match self {
            Lent::Held(t) => t,
            Lent::Revealed(r) => r,
        }
    }
}

/// A button: its words, what it sends and whether it is the one chosen.
pub struct Btn {
    pub label: Text,
    pub press: ExplorePress,
    pub chosen: bool,
}

/// One part of a page, in the order it is drawn.
pub enum Item<'s> {
    Heading(&'static str),
    Para(Text),
    Fact {
        label: &'static str,
        value: Text,
        mono: bool,
    },
    /// A secret on show, behind an eye.
    Secret {
        label: Text,
        value: Lent<'s>,
    },
    Field {
        /// Whether it is an address field: grouped, wrapping.
        grouped: bool,
        label: &'static str,
        typed: Cow<'s, str>,
        edit: FieldEdit,
        error: Option<Text>,
        press: ExplorePress,
    },
    /// An address a search found, drawn whole by the address block with the part that matched
    /// marked, its row opening nothing.
    Found {
        label: Text,
        address: Text,
        /// The bytes of `address` that are the search text.
        mark: (usize, usize),
    },
    /// A public value drawn whole by the address block, its row opening its code.
    Address {
        label: &'static str,
        value: Text,
        of: CodeOf,
    },
    /// The addresses of a chain as a table: an index and an address on each row, a press on the
    /// row opening or closing that address's private key.
    Table {
        /// The headings of the index and address columns.
        heads: (&'static str, &'static str),
        /// The line of the empty state, where the page has no row to list.
        none: &'static str,
        lines: Vec<TableLine>,
    },
    Buttons(Vec<Btn>),
    Good(Text),
    Lost(Text),
    /// A line of work with its count: the words and the share done, 0 to 1.
    Progress(Text, f32),
}

/// One row of the addresses table.
pub struct TableLine {
    pub index: Text,
    pub address: Text,
    pub press: ExplorePress,
    /// Whether that address's private key is open.
    pub open: bool,
    /// The private key control's label.
    pub label: &'static str,
}

/// What Explore's page draws: its items in the card, and the session pane in a supporting role at
/// its left (the keys Explore acts on), which the frame fills in.
pub struct ExploreModel<'s> {
    /// The items of the page, in order.
    pub items: Vec<Item<'s>>,
    /// The panes it declares (`docs/HUB-LAYOUT.md` §1).
    pub(crate) panes: Panes,
    /// The key Explore works on, as the session names it: the pane's marked row.
    chosen: Option<KeyId>,
    /// The session pane, in this page's press, filled in by the frame.
    pub(crate) session: Option<SessionPaneModel<'s, Press>>,
}

impl<'s> ExploreModel<'s> {
    fn new(items: Vec<Item<'s>>, chosen: Option<KeyId>) -> Self {
        ExploreModel {
            items,
            panes: Panes {
                left: Left::Session(Mode::Keys),
                tile: Tile::Card,
                narrow: Narrow::OneColumn,
                tile_scroll: super::TILE_SCROLL,
            },
            chosen,
            session: None,
        }
    }

    /// A page with nothing to show.
    #[must_use]
    pub fn empty() -> Self {
        Self::new(Vec::new(), None)
    }

    /// The frame fills the session pane in: what the session owner built, in this page's press,
    /// with only the keys kept and the key Explore works on marked.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        let pane = pane
            .map(|p| Press::Explore(ExplorePress::Row(p)))
            .in_mode(Mode::Keys);
        self.session = Some(match self.chosen {
            Some(id) => pane.selecting(&Press::Explore(ExplorePress::Row(SessionPress::Key(id)))),
            None => pane,
        });
    }
}

/// Explore is drawn by [`crate::Addresses::draw_explore`], not as a page, and offers no aid of
/// Practice: one that would is a [`faraday_present::Page`] first.
impl faraday_present::aids::NoPage for ExploreModel<'_> {}

fn window(f: &Field) -> (&str, FieldEdit) {
    let r = f.read(0);
    let e = r.window_edit();
    (
        r.window(),
        FieldEdit {
            first: r.first(),
            caret: e.caret,
            anchor: e.anchor,
        },
    )
}

fn path_error(s: &Strings, e: PathError) -> Text {
    Text::of(match e {
        PathError::EmptyLevel => s.explore_path_empty,
        PathError::Unfinished => s.explore_path_unfinished,
        PathError::NotANumber => s.explore_path_not_a_number,
        PathError::IndexTooLarge => s.explore_path_too_large,
        PathError::TooDeep => s.explore_path_too_deep,
    })
}

fn script_name(s: &Strings, t: Script) -> &'static str {
    match t {
        Script::Native => s.explore_native_segwit,
        Script::Taproot => s.explore_taproot,
        Script::Nested => s.explore_nested_segwit,
        Script::Legacy => s.explore_legacy,
    }
}

/// An address in groups of four, so a long one wraps.
fn grouped(s: &str) -> Text {
    let mut out = Text::with_room(s.len() + s.len() / 4);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

fn num(n: u64) -> Text {
    Text::of(Text::num(n).as_str())
}

fn btn(label: &str, press: ExplorePress, chosen: bool) -> Btn {
    Btn {
        label: Text::of(label),
        press,
        chosen,
    }
}

fn why_words(s: &Strings, why: Why) -> Text {
    crate::present::why_words(s, why)
}

pub(crate) fn make_words(s: &Strings, why: &MakeWhy) -> Text {
    match why {
        MakeWhy::NotLoaded => Text::of(s.explore_load_a_key),
        MakeWhy::Differs(path) => Text::fill(s.made_wallet_differs, &[path.as_str()]),
        MakeWhy::Policy(e) => faraday_strings::bip::policy_error(e),
        MakeWhy::Session => Text::of(s.create_not_made_yet),
    }
}

impl Addresses {
    /// Explore's page as it stands: the page `Explore` holds, its key and path read as the session
    /// shows them.
    pub fn present_explore<'s>(
        state: &'s State,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> ExploreModel<'s> {
        let s = show.strings();
        let e = state.explore();
        let sess = view.session;
        let keys = sess.keys();
        let coin = keys.network().coin_type();
        let mut items = vec![Item::Heading(s.explore_explore)];
        let key = e.key_of(keys);
        let place = key.and_then(|fp| keys.position(fp));
        let Some(place) = place else {
            items.push(Item::Para(Text::of(s.explore_load_a_key)));
            return ExploreModel::new(items, None);
        };
        let chosen = sess
            .key_ids()
            .into_iter()
            .find(|id| sess.key(*id).is_some_and(|k| Some(k.fingerprint) == key));
        let of = account_of(e, view);
        match e.tab() {
            Tab::Path => path_page(&mut items, s, state, view, place, coin, of.as_ref()),
            Tab::Addresses => addresses_page(&mut items, s, state, of.as_ref()),
            Tab::Find => find_page(&mut items, s, state, view, of.as_ref()),
        }
        ExploreModel::new(items, chosen)
    }
}

/// The extended-key and address facts of what the path gives.
fn reading_facts(
    items: &mut Vec<Item<'_>>,
    s: &Strings,
    state: &State,
    view: &View<'_>,
    coin: u32,
) {
    let Some(Some(r)) = state.explore().reading().get(&read_of(state, view, coin)) else {
        return;
    };
    items.push(Item::Fact {
        label: s.explore_script,
        value: Text::of(script_name(s, r.script)),
        mono: false,
    });
    for (label, value, of) in [
        (s.explore_address, &r.address, CodeOf::Address),
        (s.explore_public_key, &r.public_key, CodeOf::PublicKey),
        (s.explore_extended_key, &r.xpub, CodeOf::ExtendedKey),
    ] {
        items.push(Item::Address {
            label,
            value: value.clone(),
            of,
        });
    }
}

fn account_line(s: &Strings, of: &AccountOf) -> Text {
    let path = faraday_text::Text::replaced(of.account.as_str(), "'", "h");
    Text::fill(s.explore_account_path, &[&path, script_name(s, of.script)])
}

fn path_page<'s>(
    items: &mut Vec<Item<'s>>,
    s: &'s Strings,
    state: &'s State,
    view: &View<'s>,
    place: usize,
    coin: u32,
    of: Option<&AccountOf>,
) {
    let e = state.explore();
    // Until it is touched the box holds the first preset, which the page reads.
    let (typed, edit) = if e.edited() {
        let (typed, edit) = window(e.path_field());
        (Cow::Borrowed(typed), edit)
    } else {
        (Cow::Owned(preset(0, coin)), FieldEdit::default())
    };
    let path = e.path(coin);
    items.push(Item::Field {
        grouped: false,
        label: s.explore_path,
        typed,
        edit,
        error: path.as_ref().err().map(|p| path_error(s, *p)),
        press: ExplorePress::PathBox(faraday_text_field::Press::Field),
    });
    items.push(Item::Buttons(vec![
        btn(s.explore_index_prev, ExplorePress::Index(-1), false),
        btn(s.explore_index_next, ExplorePress::Index(1), false),
    ]));
    let text = e.path_text(coin);
    items.push(Item::Buttons(
        PRESETS
            .iter()
            .enumerate()
            .map(|(i, (name, _))| {
                btn(
                    name,
                    ExplorePress::Preset(i as u8),
                    text == crate::path::normal(&preset(i, coin)),
                )
            })
            .collect(),
    ));
    let implied = path.as_ref().ok().and_then(implied_script);
    if implied.is_none() {
        items.push(Item::Buttons(
            ScriptType::ALL
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let script = Script::of(*t);
                    btn(
                        script_name(s, script),
                        ExplorePress::Script(i as u8),
                        e.script() == script,
                    )
                })
                .collect(),
        ));
    }
    if let Some(of) = of {
        items.push(Item::Fact {
            label: s.explore_account,
            value: account_line(s, of),
            mono: true,
        });
    }
    reading_facts(items, s, state, view, coin);
    eyes(items, s, state, view, place, path.ok());
    let mut nav = vec![
        btn(
            s.explore_addresses,
            ExplorePress::Page(Tab::Addresses),
            false,
        ),
        btn(s.explore_find, ExplorePress::Page(Tab::Find), false),
    ];
    if of.is_some_and(|o| super::make::offered(view, o)) {
        nav.push(btn(s.explore_make_wallet, ExplorePress::Make, false));
    } else if let Some(id) = of.and_then(|o| super::make::existing(view, o))
        // The note under the page already offers the wallet it made.
        && state.explore().made().is_none_or(|m| m.id != id)
    {
        nav.push(btn(s.explore_open_wallet, ExplorePress::OpenWallet, false));
    }
    items.push(Item::Buttons(nav));
    made_notes(items, s, state, view);
}

/// The made wallet's note, or what Make a wallet refused.
fn made_notes(items: &mut Vec<Item<'_>>, s: &Strings, state: &State, view: &View<'_>) {
    let e = state.explore();
    if let Some(why) = e.make_error() {
        items.push(Item::Lost(make_words(s, why)));
    }
    if let Some(m) = e.made()
        && view.session.wallets().iter().any(|w| w.id == m.id)
    {
        items.push(Item::Good(m.name.clone()));
        items.push(Item::Buttons(vec![
            btn(s.explore_open_wallet, ExplorePress::OpenMade, false),
            btn(s.made_wallet_done, ExplorePress::MadeDone, false),
        ]));
    }
}

/// The three eyes of the path page, each a button and, open, what it shows.
fn eyes<'s>(
    items: &mut Vec<Item<'s>>,
    s: &'s Strings,
    state: &'s State,
    view: &View<'s>,
    place: usize,
    path: Option<DerivationPath>,
) {
    let e = state.explore();
    let shown = e.shown();
    let keys = view.session.keys();
    items.push(Item::Buttons(vec![
        btn(
            s.explore_secret,
            ExplorePress::Eye(super::Eye::Secret),
            shown.secret(),
        ),
        btn(
            s.explore_xprvs,
            ExplorePress::Eye(super::Eye::Xprv),
            shown.xprvs().is_some(),
        ),
        btn(
            s.explore_wif,
            ExplorePress::Eye(super::Eye::Wif),
            path.as_ref().is_some_and(|p| shown.wif(p).is_some()),
        ),
    ]));
    if shown.secret() {
        if let Some(forms) = shown.seed() {
            for (k, form) in forms.iter().enumerate() {
                let index = form.as_bytes().get(8).copied().unwrap_or(b's');
                let name = match (k, index) {
                    (0, _) => Text::of(s.explore_master_seed),
                    (_, b's') => Text::of(s.explore_codex32_secret),
                    (_, i) => {
                        Text::fill(s.explore_codex32_share, &[&Text::from_char(char::from(i))])
                    }
                };
                items.push(Item::Secret {
                    label: name,
                    value: Lent::Held(form.as_str()),
                });
            }
        } else {
            let words = keys.reveal(place, Reveal::Words);
            if !words.is_empty() {
                items.push(Item::Secret {
                    label: Text::of(s.explore_words),
                    value: Lent::Revealed(words),
                });
            }
            let pass = keys.reveal(place, Reveal::Passphrase);
            if !pass.is_empty() {
                items.push(Item::Secret {
                    label: Text::of(s.explore_passphrase),
                    value: Lent::Revealed(pass),
                });
            }
        }
    }
    if let Some((at, root, account)) = shown.xprvs() {
        items.push(Item::Secret {
            label: Text::of(s.explore_xprv_root),
            value: Lent::Held(root),
        });
        let at = Text::fill(
            s.explore_path_m,
            &[&Text::replaced(&faraday_text::text!("{}", at), "'", "h")],
        );
        items.push(Item::Secret {
            label: at,
            value: Lent::Held(account),
        });
    }
    if let Some(p) = &path
        && let Some(w) = shown.wif(p)
    {
        items.push(Item::Secret {
            label: Text::of(s.explore_wif),
            value: Lent::Held(w),
        });
    }
}

fn addresses_page<'s>(
    items: &mut Vec<Item<'s>>,
    s: &'s Strings,
    state: &'s State,
    of: Option<&AccountOf>,
) {
    let e = state.explore();
    items.push(Item::Buttons(vec![btn(
        s.explore_explore,
        ExplorePress::Page(Tab::Path),
        false,
    )]));
    items.push(Item::Heading(s.explore_addresses));
    let Some(of) = of else {
        return;
    };
    items.push(Item::Fact {
        label: s.explore_account,
        value: account_line(s, of),
        mono: true,
    });
    items.push(Item::Buttons(vec![
        btn(s.explore_receive, ExplorePress::Chain(false), !e.change()),
        btn(s.explore_change, ExplorePress::Chain(true), e.change()),
    ]));
    let n = num(u64::from(PAGE));
    items.push(Item::Fact {
        label: s.explore_from_index,
        value: num(u64::from(e.from())),
        mono: true,
    });
    items.push(Item::Buttons(vec![
        btn(
            Text::fill(s.explore_previous_n, &[n.as_str()]).as_str(),
            ExplorePress::Step(-1),
            false,
        ),
        btn(
            Text::fill(s.explore_next_n, &[n.as_str()]).as_str(),
            ExplorePress::Step(1),
            false,
        ),
    ]));
    let list_of = ListOf {
        account: of.clone(),
        change: e.change(),
        from: e.from(),
    };
    let Some(rows) = e.list().get(&list_of) else {
        return;
    };
    let account: Option<DerivationPath> = of.account.as_str().parse().ok();
    items.push(Item::Table {
        heads: (s.explore_index, s.explore_address),
        none: s.explore_no_addresses,
        lines: rows
            .iter()
            .map(|(index, address)| TableLine {
                index: num(u64::from(*index)),
                address: grouped(address.as_str()),
                press: ExplorePress::Eye(super::Eye::Row(e.change(), *index)),
                open: account
                    .as_ref()
                    .map(|a| address_path(a, e.change(), *index))
                    .is_some_and(|p| e.shown().wif(&p).is_some()),
                label: s.explore_wif,
            })
            .collect(),
    });
    for (index, _) in rows {
        let at = account
            .as_ref()
            .map(|a| address_path(a, e.change(), *index));
        if let Some(p) = &at
            && let Some(w) = e.shown().wif(p)
        {
            items.push(Item::Secret {
                label: faraday_text::text!("{} · {}", index, s.explore_wif),
                value: Lent::Held(w),
            });
        }
    }
}

fn find_page<'s>(
    items: &mut Vec<Item<'s>>,
    s: &'s Strings,
    state: &'s State,
    view: &View<'s>,
    of: Option<&AccountOf>,
) {
    let e = state.explore();
    items.push(Item::Buttons(vec![btn(
        s.explore_explore,
        ExplorePress::Page(Tab::Path),
        false,
    )]));
    items.push(Item::Heading(s.explore_find));
    let (typed, edit) = crate::drawn::whole(&e.query_field().read(0));
    items.push(Item::Field {
        grouped: true,
        label: s.explore_find,
        typed: Cow::Borrowed(typed),
        edit,
        error: e.note().map(|w| why_words(s, w)),
        press: ExplorePress::QueryBox(faraday_text_field::Press::Field),
    });
    items.push(Item::Para(Text::of(s.explore_look_through)));
    items.push(Item::Buttons(
        DEPTHS
            .iter()
            .enumerate()
            .map(|(i, d)| {
                btn(
                    Text::fill(s.explore_first_n, &[num(u64::from(*d)).as_str()]).as_str(),
                    ExplorePress::Depth(i as u8),
                    usize::from(e.depth()) == i,
                )
            })
            .collect(),
    ));
    let search = e.search();
    let running = search.is_some_and(|x| x.running());
    let mut ways = Vec::new();
    if view.facts.abilities.clipboard {
        ways.push(btn(s.scan_paste, ExplorePress::Paste, false));
    }
    if running {
        ways.push(btn(s.explore_stop, ExplorePress::Search, false));
    } else if !e.query_field().is_empty() && of.is_some_and(|o| o.loaded) {
        ways.push(btn(s.explore_search, ExplorePress::Search, false));
    }
    items.push(Item::Buttons(ways));
    let Some(search) = search else {
        return;
    };
    let total = search.depth.max(search.next);
    items.push(Item::Progress(
        Text::fill(
            s.explore_searched,
            &[
                num(u64::from(search.next)).as_str(),
                Text::num(u64::from(total)).as_str(),
            ],
        ),
        search.next as f32 / total.max(1) as f32,
    ));
    if search.matched == 0 && !running {
        items.push(Item::Para(Text::fill(
            s.explore_not_in_the_first,
            &[num(u64::from(search.depth)).as_str()],
        )));
    }
    if search.matched > 0 {
        items.push(Item::Good(Text::fill(
            s.explore_found_n,
            &[num(u64::from(search.matched)).as_str()],
        )));
    }
    for m in &search.found {
        let label = num(u64::from(m.index));
        items.push(Item::Found {
            label: Text::fill(
                "{} {}",
                &[
                    if m.change {
                        s.explore_change
                    } else {
                        s.explore_receive
                    },
                    label.as_str(),
                ],
            ),
            address: m.address.clone(),
            mark: m.mark,
        });
    }
    let more = (search.matched as usize).saturating_sub(search.found.len());
    if more > 0 {
        items.push(Item::Para(Text::fill(
            s.explore_more_n,
            &[num(more as u64).as_str()],
        )));
    }
    if !running && search.matched > 0 && of.is_some_and(|o| super::make::offered(view, o)) {
        items.push(Item::Buttons(vec![btn(
            s.explore_make_wallet,
            ExplorePress::Make,
            false,
        )]));
    }
    made_notes(items, s, state, view);
}

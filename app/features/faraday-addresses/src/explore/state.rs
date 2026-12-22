use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_kernel::{AtLock, Derived, Public, Waiting, WalletId};
use faraday_keys::Keys;
use faraday_text::Text;
use faraday_text_field::{Rules, State as Field};

use super::find::{QUERY_MAX, Search};
use super::shown::Shown;
use super::{PRESETS, Tab};
use crate::path::{PATH_MAX, PathError, normal, parse_path};
use crate::{Script, Why};

/// What a reading of a path is of: any change of it works the reading out again.
#[derive(Public, PartialEq, Eq)]
pub struct ReadOf {
    pub key: Option<Fingerprint>,
    pub path: Text,
    pub script: Script,
    pub network: Network,
    /// The key is loaded now.
    pub loaded: bool,
}

/// What the path gives: the extended public key, the public key and the address, public values.
#[derive(Public)]
pub struct Reading {
    pub xpub: Text,
    pub public_key: Text,
    pub script: Script,
    pub address: Text,
}

/// The account a path is in, of a key: what the address list and a search are of.
#[derive(Public, PartialEq, Eq)]
pub struct AccountOf {
    pub key: Option<Fingerprint>,
    pub account: Text,
    pub script: Script,
    pub network: Network,
    pub loaded: bool,
}

/// What a page of the list is of.
#[derive(Public, PartialEq, Eq)]
pub struct ListOf {
    pub account: AccountOf,
    pub change: bool,
    pub from: u32,
}

/// The wallet made here: its name, for the note under the page.
#[derive(Public)]
pub struct Made {
    pub id: WalletId,
    pub name: Text,
}

/// Why a wallet was not made at the explored account.
#[derive(Public)]
pub enum MakeWhy {
    NotLoaded,
    /// The first address the wallet gives is not the key's own at the account: the path.
    Differs(Text),
    Policy(faraday_bip::policy::Error),
    /// The session refused it.
    Session,
}

/// What Explore holds: a key, the path as typed, the script asked for where the path names none,
/// the page, the address list's place, the search, the eyes and the wallet made. A key's secret is
/// in `shown` alone, wiped at Hide and at a lock; the fields wipe what is typed.
#[derive(AtLock)]
pub struct Explore {
    /// The key chosen, by fingerprint; the first loaded key until one is chosen.
    #[lock(public)]
    key: Option<Fingerprint>,
    #[lock(typed)]
    path: Field,
    /// Whether the path was typed, stepped or chosen: until then it is the first preset.
    #[lock(public)]
    edited: bool,
    /// The script for a path whose purpose names none.
    #[lock(public)]
    script: Script,
    #[lock(public)]
    tab: Tab,
    /// The address list's chain.
    #[lock(public)]
    change: bool,
    /// The address list's first index.
    #[lock(public)]
    from: u32,
    #[lock(typed)]
    query: Field,
    /// The search's depth, a place of `DEPTHS`.
    #[lock(public)]
    depth: u8,
    #[lock(session)]
    search: Option<Search>,
    /// What became of a paste that was not taken.
    #[lock(public)]
    note: Option<Why>,
    #[lock(shown)]
    shown: Shown,
    /// The eyes' asks of the device check: a secret opens only on its answer (06 §7).
    #[lock(shown)]
    reveal: faraday_kernel::reveal::Reveal<super::shown::Eye>,
    #[lock(public)]
    made: Option<Made>,
    /// What a press of Make a wallet refused.
    #[lock(public)]
    make_error: Option<MakeWhy>,
    /// The account the last Make was of: its refusal is said of no other.
    #[lock(public)]
    make_of: Option<AccountOf>,
    #[lock(public)]
    reading: Derived<ReadOf, Option<Reading>>,
    #[lock(public)]
    list: Derived<ListOf, Vec<(u32, Text)>>,
    #[lock(public)]
    paste_ask: Waiting,
    #[lock(public)]
    find_ask: Waiting,
    #[lock(public)]
    make_ask: Waiting,
}

impl Explore {
    pub(crate) fn new() -> Explore {
        Explore {
            key: None,
            path: Field::new(Rules::public().capped(PATH_MAX)),
            edited: false,
            script: Script::Native,
            tab: Tab::Path,
            change: false,
            from: 0,
            query: Field::new(Rules::public().capped(QUERY_MAX).multiline()),
            depth: 0,
            search: None,
            note: None,
            shown: Shown::default(),
            reveal: faraday_kernel::reveal::Reveal::new(0),
            made: None,
            make_error: None,
            make_of: None,
            reading: Derived::default(),
            list: Derived::default(),
            paste_ask: Waiting::default(),
            find_ask: Waiting::default(),
            make_ask: Waiting::default(),
        }
    }

    /// The page left: every ask out is forgotten, an eye's too, and a search under way ends; what
    /// was typed and found is kept until a lock (A13). Whether a search was under way.
    pub(crate) fn left_page(&mut self) -> bool {
        self.reveal.forget();
        self.paste_ask.forget();
        self.make_ask.forget();
        let under_way = self.find_ask.live();
        if under_way {
            self.find_ask.forget();
            self.search = None;
        }
        under_way
    }

    pub(crate) fn tab(&self) -> Tab {
        self.tab
    }

    pub(crate) fn set_tab(&mut self, t: Tab) {
        self.tab = t;
        self.note = None;
    }

    pub(crate) fn change(&self) -> bool {
        self.change
    }

    pub(crate) fn set_change(&mut self, change: bool) {
        self.change = change;
    }

    pub(crate) fn from(&self) -> u32 {
        self.from
    }

    pub(crate) fn set_from(&mut self, from: u32) {
        self.from = from;
    }

    pub(crate) fn script(&self) -> Script {
        self.script
    }

    pub(crate) fn set_script(&mut self, s: Script) {
        self.script = s;
    }

    pub(crate) fn depth(&self) -> u8 {
        self.depth
    }

    pub(crate) fn set_depth(&mut self, d: u8) {
        self.depth = d;
    }

    pub(crate) fn path_field(&self) -> &Field {
        &self.path
    }

    pub(crate) fn path_field_mut(&mut self) -> &mut Field {
        &mut self.path
    }

    pub(crate) fn query_field(&self) -> &Field {
        &self.query
    }

    pub(crate) fn query_field_mut(&mut self) -> &mut Field {
        &mut self.query
    }

    pub(crate) fn edited(&self) -> bool {
        self.edited
    }

    pub(crate) fn set_edited(&mut self) {
        self.edited = true;
    }

    pub(crate) fn choose(&mut self, fp: Fingerprint) {
        self.key = Some(fp);
    }

    /// A key left the session. Unless the one chosen is still loaded, none is chosen now, and an
    /// eye's ask and why a wallet was not made are dropped: they may have been of the key that left. Whether the key explored may
    /// have changed: the caller settles, which drops what was shown of another.
    pub(crate) fn key_gone(&mut self, keys: &Keys) -> bool {
        if self.key.is_some_and(|fp| keys.position(fp).is_some()) {
            return false;
        }
        self.key = None;
        self.reveal.forget();
        self.make_error = None;
        true
    }

    pub(crate) fn search(&self) -> Option<&Search> {
        self.search.as_ref()
    }

    pub(crate) fn search_mut(&mut self) -> Option<&mut Search> {
        self.search.as_mut()
    }

    pub(crate) fn set_search(&mut self, s: Option<Search>) {
        self.search = s;
    }

    pub(crate) fn note(&self) -> Option<Why> {
        self.note
    }

    pub(crate) fn set_note(&mut self, why: Option<Why>) {
        self.note = why;
    }

    pub(crate) fn shown(&self) -> &Shown {
        &self.shown
    }

    /// The eyes' asks of the device check.
    pub(crate) fn reveal_mut(&mut self) -> &mut faraday_kernel::reveal::Reveal<super::shown::Eye> {
        &mut self.reveal
    }

    pub(crate) fn shown_mut(&mut self) -> &mut Shown {
        &mut self.shown
    }

    pub(crate) fn made(&self) -> Option<&Made> {
        self.made.as_ref()
    }

    pub(crate) fn set_made(&mut self, made: Option<Made>) {
        self.made = made;
    }

    pub(crate) fn make_error(&self) -> Option<&MakeWhy> {
        self.make_error.as_ref()
    }

    pub(crate) fn set_make_error(&mut self, e: Option<MakeWhy>) {
        self.make_error = e;
    }

    pub(crate) fn make_of(&self) -> Option<&AccountOf> {
        self.make_of.as_ref()
    }

    pub(crate) fn set_make_of(&mut self, of: AccountOf) {
        self.make_of = Some(of);
    }

    pub(crate) fn reading(&self) -> &Derived<ReadOf, Option<Reading>> {
        &self.reading
    }

    pub(crate) fn reading_mut(&mut self) -> &mut Derived<ReadOf, Option<Reading>> {
        &mut self.reading
    }

    pub(crate) fn list(&self) -> &Derived<ListOf, Vec<(u32, Text)>> {
        &self.list
    }

    pub(crate) fn list_mut(&mut self) -> &mut Derived<ListOf, Vec<(u32, Text)>> {
        &mut self.list
    }

    pub(crate) fn paste_ask(&mut self) -> &mut Waiting {
        &mut self.paste_ask
    }

    pub(crate) fn find_ask(&mut self) -> &mut Waiting {
        &mut self.find_ask
    }

    pub(crate) fn make_ask(&mut self) -> &mut Waiting {
        &mut self.make_ask
    }

    /// The path as it is read: typed, or the first preset until it is.
    pub(crate) fn path_text(&self, coin: u32) -> String {
        if self.edited {
            normal(self.path.secret().as_str())
        } else {
            normal(&preset(0, coin))
        }
    }

    /// The path read, or why it is not one.
    pub(crate) fn path(&self, coin: u32) -> Result<DerivationPath, PathError> {
        parse_path(&self.path_text(coin))
    }

    /// The key explored: the chosen one, or the first loaded until one is chosen.
    pub(crate) fn key_of(&self, keys: &Keys) -> Option<Fingerprint> {
        self.key.or_else(|| keys.first().map(|k| k.fingerprint))
    }
}

/// The preset at `i` on coin type `coin`.
pub(crate) fn preset(i: usize, coin: u32) -> String {
    PRESETS
        .get(i)
        .map(|(_, p)| p.replace("{c}", &coin.to_string()))
        .unwrap_or_default()
}

/// The script a path is read as: its purpose's, or the one asked for.
pub(crate) fn script_of(path: &DerivationPath, asked: Script) -> ScriptType {
    crate::path::implied_script(path).unwrap_or_else(|| asked.kind())
}

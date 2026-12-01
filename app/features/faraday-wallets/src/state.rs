//! What the Wallets feature holds: the key checks of each wallet the session holds (public data:
//! a policy and what each key is known by), the new name being typed, and the wallet whose money
//! moves to a new one, and the chart's open field. The one secret is the passphrase typed into the
//! chart's field, held in `faraday-pass-field` alone and wiped at the comparison and at a lock.
//!
//! Every wallet is named by its `WalletId`, never by its place in a list, so a press made on a
//! wallet that left since it was drawn finds nothing (`main`'s fixes 68a0eff42 and c239c5105).

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Holds, WalletId};
use faraday_keys::Keys;

use crate::chart::{Chart, Field, Found};
use crate::keycheck::{Count, KeyChecks, KeyRow};

/// The most characters a wallet's new name takes as it is typed (`main`'s `rename_type`).
pub(crate) const NAME_MAX: usize = 40;

/// One wallet the session holds, with what each of its keys is known by.
struct Held {
    id: WalletId,
    policy: WalletPolicy,
    checks: KeyChecks,
}

/// A new name being typed for a wallet.
struct Renaming {
    wallet: WalletId,
    name: String,
}

/// The money of a wallet moving to a new wallet (`main`'s chart `Work::moving` and `moving_to`).
#[derive(Default)]
struct Moving {
    wallet: Option<WalletId>,
    to: Option<WalletId>,
}

pub struct State {
    held: Vec<Held>,
    renaming: Option<Renaming>,
    moving: Moving,
    chart: Option<Chart>,
    /// The wallet the Wallets page shows the card of.
    shown: Option<WalletId>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            held: Vec::new(),
            renaming: None,
            moving: Moving::default(),
            chart: None,
            shown: None,
        }
    }

    /// Costs a key derivation per key of `policy` under a loaded fingerprint. A wallet came: its
    /// key states are worked out once, here, and drawing only reads them. A wallet held already
    /// keeps its ticks.
    pub(crate) fn came(&mut self, id: WalletId, policy: &WalletPolicy, keys: &Keys, c: &Compute) {
        if self.held.iter().any(|h| h.id == id) {
            return;
        }
        self.held.push(Held {
            id,
            policy: policy.clone(),
            checks: KeyChecks::of(keys, c, policy),
        });
    }

    /// A wallet left: its key states, a name being typed for it and a move from or to it go too.
    pub(crate) fn gone(&mut self, id: WalletId) {
        self.held.retain(|h| h.id != id);
        if self.shown == Some(id) {
            self.shown = None;
        }
        if self.renaming.as_ref().is_some_and(|r| r.wallet == id) {
            self.renaming = None;
        }
        if self.moving.wallet == Some(id) {
            self.moving.wallet = None;
        }
        if self.moving.to == Some(id) {
            self.moving.to = None;
        }
        if self.chart.as_ref().is_some_and(|c| c.wallet == id) {
            self.chart_close();
        }
    }

    /// Costs a key derivation per key under a fingerprint in `new`, for each wallet: keys were
    /// loaded (`new`) or removed (a fingerprint not in `now`), the person's ticks kept.
    pub(crate) fn keys_changed(
        &mut self,
        keys: &Keys,
        c: &Compute,
        now: &[Fingerprint],
        new: &[Fingerprint],
    ) {
        for h in &mut self.held {
            h.checks.update(keys, c, &h.policy, (now, new));
        }
    }

    /// Toggles the person's tick of key `key` of wallet `id`, where the key is the person's to
    /// tick; whether it did. A wallet not held, a key it has not and a key a loaded key gives
    /// change nothing.
    pub(crate) fn tick(&mut self, id: WalletId, key: usize) -> bool {
        self.held
            .iter_mut()
            .find(|h| h.id == id)
            .is_some_and(|h| h.checks.tick(key))
    }

    /// Merges the ticks a sheet took (one per key of `from`) into wallet `id`, by key. A wallet
    /// not held changes nothing.
    pub fn merge_ticks(&mut self, id: WalletId, from: &WalletPolicy, ticks: &[bool]) {
        if let Some(h) = self.held.iter_mut().find(|h| h.id == id) {
            h.checks.merge_ticks(&h.policy, from, ticks);
        }
    }

    /// The Wallets page shows wallet `id`'s card.
    pub(crate) fn show_wallet(&mut self, id: WalletId) {
        self.shown = Some(id);
    }

    /// The wallet the Wallets page shows, if one was chosen.
    pub(crate) fn shown(&self) -> Option<WalletId> {
        self.shown
    }

    /// Whether wallet `id` is held here.
    pub(crate) fn holds_wallet(&self, id: WalletId) -> bool {
        self.held.iter().any(|h| h.id == id)
    }

    /// The rows of wallet `id`'s keys as they show; none for a wallet of one key or one not held.
    pub(crate) fn rows(&self, id: WalletId) -> &[KeyRow] {
        self.held
            .iter()
            .find(|h| h.id == id)
            .map_or(&[], |h| h.checks.rows())
    }

    /// How many keys of wallet `id` are not checked: the caution over its receive addresses
    /// shows while this is not nothing.
    pub fn unchecked(&self, id: WalletId) -> usize {
        self.held
            .iter()
            .find(|h| h.id == id)
            .map_or(0, |h| h.checks.unchecked())
    }

    /// The line under wallet `id`'s keys.
    pub(crate) fn count(&self, id: WalletId) -> Count {
        self.held
            .iter()
            .find(|h| h.id == id)
            .map_or(Count::NoLine, |h| h.checks.count())
    }

    /// The person's ticks of wallet `id`, one per key.
    pub fn ticks(&self, id: WalletId) -> &[bool] {
        self.held
            .iter()
            .find(|h| h.id == id)
            .map_or(&[], |h| h.checks.ticks())
    }

    /// Starts typing a new name for wallet `id`, from its name now.
    pub(crate) fn rename_begin(&mut self, id: WalletId, name: &str) {
        let name: String = name.chars().take(NAME_MAX).collect();
        self.renaming = Some(Renaming { wallet: id, name });
    }

    /// A character typed into the new name, up to [`NAME_MAX`].
    pub(crate) fn rename_type(&mut self, c: char) {
        if let Some(r) = self.renaming.as_mut()
            && r.name.chars().count() < NAME_MAX
        {
            r.name.push(c);
        }
    }

    /// The last character of the new name erased.
    pub(crate) fn rename_backspace(&mut self) {
        if let Some(r) = self.renaming.as_mut() {
            r.name.pop();
        }
    }

    /// The typing of a new name ended without a name.
    pub(crate) fn rename_cancel(&mut self) {
        self.renaming = None;
    }

    /// The new name being typed and the wallet it is for, if one is.
    pub(crate) fn renaming(&self) -> Option<(WalletId, &str)> {
        self.renaming.as_ref().map(|r| (r.wallet, r.name.as_str()))
    }

    /// The money of wallet `id` is to move to a new wallet.
    pub fn move_begin(&mut self, id: WalletId) {
        self.moving = Moving {
            wallet: Some(id),
            to: None,
        };
    }

    /// Create made wallet `id`: the wallet the money moves to, while a move is under way.
    pub fn moved_to(&mut self, id: WalletId) {
        if self.moving.wallet.is_some() {
            self.moving.to = Some(id);
        }
    }

    /// The wallet whose money moves, and the wallet it moves to once there is one.
    pub fn moving(&self) -> Option<(WalletId, Option<WalletId>)> {
        self.moving.wallet.map(|w| (w, self.moving.to))
    }
}

impl State {
    /// A chart's field opens for wallet `id`; the one open before is closed and its passphrase
    /// wiped. A wallet not held opens nothing.
    pub(crate) fn chart_open(&mut self, id: WalletId, field: Field) {
        self.chart_close();
        if self.holds_wallet(id) {
            self.chart = Some(Chart::open(id, field));
        }
    }

    /// The chart's field closes: a typed passphrase is wiped with it.
    pub(crate) fn chart_close(&mut self) {
        // The field wipes on drop.
        self.chart = None;
    }

    /// The chart's open field and its wallet.
    pub(crate) fn chart(&self) -> Option<(WalletId, &Field)> {
        self.chart.as_ref().map(|c| (c.wallet, &c.field))
    }

    /// The name typed into the chart's holder or vault field.
    pub fn chart_name(&self) -> Option<&str> {
        self.chart.as_ref().map(|c| c.name.as_str())
    }

    /// What the last check of the typed passphrase found.
    pub fn chart_found(&self) -> Option<&Found> {
        self.chart.as_ref().and_then(|c| c.found.as_ref())
    }

    pub(crate) fn chart_mut(&mut self) -> Option<&mut Chart> {
        self.chart.as_mut()
    }

    /// Whether anything is typed into the chart's passphrase.
    pub(crate) fn chart_typed(&self) -> bool {
        self.chart.as_ref().is_some_and(|c| c.pass.holds_any())
    }
}

impl AtLock for State {
    fn holds(&self) -> Holds {
        // The person's ticks, a name half typed and a move under way are lost at a lock and are
        // no secret; a passphrase typed is.
        let ticks = self.held.iter().any(|h| h.checks.ticks().contains(&true));
        Holds {
            typed: self.chart_typed(),
            session: ticks
                || self.renaming.is_some()
                || self.moving.wallet.is_some()
                || self.chart.is_some(),
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {
        if let Some(c) = self.chart.as_mut() {
            c.pass.hide();
        }
    }

    fn at_lock(&mut self) {
        self.held.clear();
        self.shown = None;
        self.renaming = None;
        self.moving = Moving::default();
        if let Some(c) = self.chart.as_mut() {
            c.pass.at_lock();
        }
        self.chart = None;
    }
}

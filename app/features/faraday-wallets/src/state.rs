//! What the Wallets feature holds: the key checks of each wallet the session holds (public data:
//! a policy and what each key is known by) and its backup as an open vault's plan keeps it, the new name being typed and the chart's open field. The one secret is the passphrase typed into the
//! chart's field, held in `faraday-pass-field` alone and wiped at the comparison and at a lock.
//!
//! Every wallet is named by its `WalletId`, never by its place in a list, so a press made on a
//! wallet that left since it was drawn finds nothing (`main`'s fixes 68a0eff42 and c239c5105).

use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Holds, Underway, WalletId};
use faraday_keys::Keys;
use faraday_plan::waits::Waits;
use faraday_text::Text;

use crate::backup_row::Backup;
use crate::chart::{Chart, Field};
use crate::keycheck::{Count, KeyChecks, KeyRow};

/// The most characters a wallet's new name takes as it is typed (`main`'s `rename_type`).
pub(crate) const NAME_MAX: usize = 40;

/// One wallet the session holds, with what each of its keys is known by.
struct Held {
    id: WalletId,
    policy: WalletPolicy,
    checks: KeyChecks,
    /// Its spend paths and their waits, read once as it came (`docs/BACKUP-FLOW.md` §18.4).
    waits: Waits,
    /// Its first receive address (0/0), worked out once as it came; none for a silent payments
    /// wallet, whose page shows its one address. Public text.
    receive: Option<Text>,
    /// Its backup as an open vault's plan keeps it, read as the vaults or the keys changed: the
    /// chart's backup row (`docs/BACKUP-FLOW.md` §18.3). No secret.
    backup: Option<Backup>,
}

/// A new name being typed for a wallet: lost at a lock, no secret.
#[derive(AtLock)]
struct Renaming {
    #[lock(public)]
    wallet: WalletId,
    #[lock(session)]
    name: Text,
    /// The typing is something a lock loses for as long as it goes on.
    #[lock(session)]
    under_way: Underway,
}

/// The wallets held with their key checks, and the wallet the Wallets page shows. Nothing here is
/// secret; a lock loses it.
struct Cards {
    held: Vec<Held>,
    /// The wallet the Wallets page shows the card of.
    shown: Option<WalletId>,
}

impl AtLock for Cards {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        // The person's ticks are lost at a lock and are no secret.
        let ticks = self.held.iter().any(|h| h.checks.ticks().contains(&true));
        Holds {
            session: ticks,
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.held.clear();
        self.shown = None;
    }
}

#[derive(AtLock)]
/// The feature's own state.
pub struct State {
    #[lock(session)]
    cards: Cards,
    #[lock(session)]
    rename: Option<Renaming>,
    #[lock(typed)]
    chart: Option<Chart>,
    /// The count of the checks begun, so an answer of an earlier chart's check is never taken
    /// for the open one's.
    #[lock(public)]
    checks_begun: u32,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            cards: Cards {
                held: Vec::new(),
                shown: None,
            },
            rename: None,
            chart: None,
            checks_begun: 0,
        }
    }

    /// Costs a key derivation per key of `policy` under a loaded fingerprint, what
    /// `Waits::of` costs and one address derivation. A wallet came: its key states, its spend
    /// paths and its first receive address on `network` are worked out once,
    /// here, and drawing only reads them. A wallet held already
    /// keeps its ticks.
    /// Whether the wallet is new here.
    pub(crate) fn came(
        &mut self,
        id: WalletId,
        (policy, network): (&WalletPolicy, Network),
        keys: &Keys,
        c: &Compute,
    ) -> bool {
        if self.cards.held.iter().any(|h| h.id == id) {
            return false;
        }
        self.cards.held.push(Held {
            id,
            policy: policy.clone(),
            checks: KeyChecks::of(keys, c, policy),
            waits: Waits::of(policy),
            receive: match policy.silent() {
                Some(_) => None,
                None => policy
                    .address_at(c, network, false, 0)
                    .ok()
                    .map(|a| Text::of(&a.to_string())), // public text: a receive address
            },
            backup: None,
        });
        true
    }

    /// Each wallet held takes the backup `read` gives for it: the plans the open vaults keep,
    /// read again as the vaults or the keys held here changed.
    pub(crate) fn backups_read(&mut self, read: impl Fn(&WalletPolicy) -> Option<Backup>) {
        for h in &mut self.cards.held {
            h.backup = read(&h.policy);
        }
        // A sheet on a thing the plan no longer keeps goes with it.
        let gone = self.chart.as_ref().is_some_and(|c| {
            let kept = |at, what: Option<_>| {
                self.backup(c.wallet)
                    .and_then(|b| b.spot(at))
                    .is_some_and(|s| what.is_none_or(|w| s.things.iter().any(|t| t.what == w)))
            };
            match &c.field {
                Field::Node(at) => !kept(*at, None),
                Field::Line(at, what) => !kept(*at, Some(*what)),
                Field::Marked(at, what) => !kept(*at, *what),
                Field::VaultName(v) => !kept(faraday_plan::At::Vault(*v), None),
                Field::Key(fp) => self
                    .backup(c.wallet)
                    .is_none_or(|b| b.seed_here(*fp).is_none()),
                Field::Holder(_) | Field::Passphrase { .. } => false,
            }
        });
        if gone {
            self.chart_close();
        }
    }

    /// Wallet `id`'s backup as an open vault's plan keeps it; `None` where none does or the
    /// wallet is not held.
    pub(crate) fn backup(&self, id: WalletId) -> Option<&Backup> {
        self.cards
            .held
            .iter()
            .find(|h| h.id == id)
            .and_then(|h| h.backup.as_ref())
    }

    /// A wallet left: its key states, a name being typed for it and a move from or to it go too.
    pub(crate) fn gone(&mut self, id: WalletId) {
        self.cards.held.retain(|h| h.id != id);
        if self.cards.shown == Some(id) {
            self.cards.shown = None;
        }
        if self.rename.as_ref().is_some_and(|r| r.wallet == id) {
            self.rename = None;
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
        for h in &mut self.cards.held {
            h.checks.update(keys, c, &h.policy, (now, new));
        }
    }

    /// Toggles the person's tick of key `key` of wallet `id`, where the key is the person's to
    /// tick; whether it did. A wallet not held, a key it has not and a key a loaded key gives
    /// change nothing.
    pub(crate) fn tick(&mut self, id: WalletId, key: usize) -> bool {
        self.cards
            .held
            .iter_mut()
            .find(|h| h.id == id)
            .is_some_and(|h| h.checks.tick(key))
    }

    /// The person's tick of key `key` of wallet `id`; `None` for a wallet not held or a key it
    /// has not.
    pub(crate) fn ticked(&self, id: WalletId, key: usize) -> Option<bool> {
        self.cards
            .held
            .iter()
            .find(|h| h.id == id)
            .and_then(|h| h.checks.ticks().get(key).copied())
    }

    /// Whether the ticks of a register sheet that asked about `from` fit wallet `id`
    /// ([`crate::keycheck::ticks_fit`]); false for a wallet not held.
    pub(crate) fn ticks_fit(&self, id: WalletId, from: &WalletPolicy, ticks: &[bool]) -> bool {
        self.cards
            .held
            .iter()
            .find(|h| h.id == id)
            .is_some_and(|h| crate::keycheck::ticks_fit(&h.policy, from, ticks))
    }

    /// Merges a register sheet's ticks into wallet `id`'s key checks, key by key
    /// ([`KeyChecks::merge_ticks`]). A wallet not held changes nothing.
    pub(crate) fn merge_ticks(&mut self, id: WalletId, from: &WalletPolicy, ticks: &[bool]) {
        if let Some(h) = self.cards.held.iter_mut().find(|h| h.id == id) {
            h.checks.merge_ticks(&h.policy, from, ticks);
        }
    }

    /// Each wallet held with the person's ticks of its keys, one per key.
    pub(crate) fn tick_marks(&self) -> impl Iterator<Item = (WalletId, &[bool])> {
        self.cards.held.iter().map(|h| (h.id, h.checks.ticks()))
    }

    /// Wallet `id` and the person's ticks of its keys, one per key, where any key is ticked;
    /// `None` for a wallet not held or with no tick.
    pub(crate) fn ticks_held(&self, id: WalletId) -> Option<(&WalletPolicy, &[bool])> {
        self.cards
            .held
            .iter()
            .find(|h| h.id == id && h.checks.ticks().contains(&true))
            .map(|h| (&h.policy, h.checks.ticks()))
    }

    /// The spend paths of wallet `id` and their waits, as read when it came.
    pub(crate) fn waits(&self, id: WalletId) -> Option<&Waits> {
        self.cards
            .held
            .iter()
            .find(|h| h.id == id)
            .map(|h| &h.waits)
    }

    /// The first receive address of wallet `id`, as worked out when it came. It says nothing
    /// about whether it may be shown: the card and the press ask that.
    pub(crate) fn receive(&self, id: WalletId) -> Option<&Text> {
        self.cards
            .held
            .iter()
            .find(|h| h.id == id)
            .and_then(|h| h.receive.as_ref())
    }

    /// The wallet `id` as this feature holds it; `None` for a wallet not held.
    pub(crate) fn policy_of(&self, id: WalletId) -> Option<&WalletPolicy> {
        self.cards
            .held
            .iter()
            .find(|h| h.id == id)
            .map(|h| &h.policy)
    }

    /// The Wallets page shows wallet `id`'s card.
    pub(crate) fn show_wallet(&mut self, id: WalletId) {
        self.cards.shown = Some(id);
    }

    /// The wallet the Wallets page shows, if one was chosen.
    pub(crate) fn shown(&self) -> Option<WalletId> {
        self.cards.shown
    }

    /// Whether wallet `id` is held here.
    pub(crate) fn holds_wallet(&self, id: WalletId) -> bool {
        self.cards.held.iter().any(|h| h.id == id)
    }

    /// The rows of wallet `id`'s keys as they show; none for a wallet of one key or one not held.
    pub(crate) fn rows(&self, id: WalletId) -> &[KeyRow] {
        self.cards
            .held
            .iter()
            .find(|h| h.id == id)
            .map_or(&[], |h| h.checks.rows())
    }

    /// The line under wallet `id`'s keys.
    pub(crate) fn count(&self, id: WalletId) -> Count {
        self.cards
            .held
            .iter()
            .find(|h| h.id == id)
            .map_or(Count::NoLine, |h| h.checks.count())
    }

    /// Starts typing a new name for wallet `id`, from its name now.
    pub(crate) fn rename_begin(&mut self, id: WalletId, name: &str) {
        let mut text = Text::default();
        for c in name.chars().take(NAME_MAX) {
            text.push(c);
        }
        self.rename = Some(Renaming {
            wallet: id,
            name: text,
            under_way: Underway,
        });
    }

    /// A character typed into the new name, up to [`NAME_MAX`].
    pub(crate) fn rename_type(&mut self, c: char) {
        if let Some(r) = self.rename.as_mut()
            && r.name.chars().count() < NAME_MAX
        {
            r.name.push(c);
        }
    }

    /// The last character of the new name erased.
    pub(crate) fn rename_backspace(&mut self) {
        if let Some(r) = self.rename.as_mut() {
            r.name.pop();
        }
    }

    /// The typing of a new name ended without a name.
    pub(crate) fn rename_cancel(&mut self) {
        self.rename = None;
    }

    /// The new name being typed and the wallet it is for, if one is.
    pub(crate) fn renaming(&self) -> Option<(WalletId, &str)> {
        self.rename.as_ref().map(|r| (r.wallet, r.name.as_str()))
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

    /// The check of the typed passphrase begins: the passphrase leaves the field and the field waits
    /// for the answer. The ticket of the check; `None` with no passphrase field open or one
    /// already checking.
    pub(crate) fn chart_check_begin(&mut self) -> Option<(u32, faraday_text::secret::SecretText)> {
        let ticket = self.checks_begun.wrapping_add(1);
        let open = self.chart.as_mut()?;
        if open.checking.is_some() {
            return None;
        }
        self.checks_begun = ticket;
        open.checking = Some(ticket);
        open.matched = None;
        Some((ticket, open.pass.take()))
    }

    /// The page is left: a check of the chart's passphrase out is given up, so its answer marks
    /// nothing; the field stays open for the page shown again.
    pub(crate) fn chart_check_forget(&mut self) {
        if let Some(open) = self.chart.as_mut() {
            open.checking = None;
        }
    }

    /// Whether the chart's passphrase is being checked: its field shows that and takes no key.
    pub(crate) fn chart_checking(&self) -> bool {
        self.chart.as_ref().is_some_and(|c| c.checking.is_some())
    }

    /// The check of ticket `ticket` ended: the open chart's wallet and passphrase line, if the
    /// answer is for it. Another ticket or no chart open is `None`.
    pub(crate) fn chart_check_end(
        &mut self,
        ticket: u32,
        matched: Option<bool>,
    ) -> Option<(WalletId, [u8; 4], Vec<crate::chart::Thing>)> {
        let open = self.chart.as_mut()?;
        if open.checking != Some(ticket) {
            return None;
        }
        open.checking = None;
        open.matched = matched;
        match &open.field {
            Field::Passphrase { key, things } => Some((open.wallet, *key, things.clone())),
            Field::Holder(_)
            | Field::VaultName(_)
            | Field::Node(_)
            | Field::Line(..)
            | Field::Marked(..) => None,
        }
    }

    /// The chart's open field and its wallet.
    pub(crate) fn chart(&self) -> Option<(WalletId, &Field)> {
        self.chart.as_ref().map(|c| (c.wallet, &c.field))
    }

    /// The chart's open passphrase field and what its last check found.
    pub(crate) fn chart_pass(&self) -> Option<(&faraday_pass_field::State, Option<bool>)> {
        self.chart.as_ref().map(|c| (&c.pass, c.matched))
    }

    /// The name typed into the chart's open name field, for a holder or a vault.
    pub(crate) fn chart_name(&self) -> Option<&str> {
        self.chart.as_ref().map(|c| c.name.as_str())
    }

    pub(crate) fn chart_mut(&mut self) -> Option<&mut Chart> {
        self.chart.as_mut()
    }
}

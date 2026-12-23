//! What the Backups page is given (`main`'s `backups_now`): the open vaults' wallets and the plans
//! they keep, read when a vault or the session changes and as the page is shown, never as it is
//! drawn; and what its presses open.

use faraday_backup::{KeptBackup, KeptSpot, kept_backup};
use faraday_backups_list::{Read, Record, Spot};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{WalletView, kind_line};
use faraday_kernel::{Ctx, Effects, FlowMsg, Notice, WalletId};
use faraday_plan::At;
use faraday_plan::waits::Waits;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault::records::{field, kind};

use crate::{Msg, Out, State};

/// Costs what [`read`] costs, on a notice that changes what the page shows.
pub(crate) fn noticed(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) {
    use faraday_kernel::session::Changed as S;
    use faraday_kernel::shared::Changed;
    let moved = match notice {
        Notice::Shared(Changed::Session(changed)) => matches!(
            changed,
            S::WalletCame(_) | S::WalletGone(_) | S::KeyCame(_) | S::KeyGone(_)
        ),
        Notice::Shared(Changed::Vaults(_)) => true,
        Notice::Shared(Changed::Settings(_))
        | Notice::Facts(_)
        | Notice::Left
        | Notice::Hide
        | Notice::LockStopped => false,
    };
    if moved {
        read(state, cx);
    }
}

/// Costs a parse of each wallet record of each open vault and, for each wallet, what
/// `kept_backup` costs. What the open vaults keep of each wallet's backup is read again.
pub(crate) fn read(state: &mut State, cx: &Ctx<'_>) {
    let mut all: Vec<Read> = Vec::new();
    for w in cx.view.session.wallets() {
        add(&mut all, cx, &w.policy, w.name.as_str(), Some(w));
        // A backup under way names its places before a vault keeps the names.
        let typed = state.backup.inner().place_names(w.id);
        if let (Some(names), Some(read)) = (typed, all.last_mut()) {
            read.names = names;
        }
    }
    let store = cx.view.vaults.open();
    for vault in store.ids() {
        for (_, r) in store.records(vault).of(kind::WALLET) {
            let policy = r
                .public_text(field::WALLET)
                .and_then(|t| WalletPolicy::parse_any(cx.compute, t).ok());
            let name = r
                .public_text(field::WALLET_NAME)
                .filter(|n| !n.trim().is_empty())
                .unwrap_or(EN.backups_wallet);
            if let Some(policy) = policy {
                add(&mut all, cx, &policy, name, None);
            }
        }
    }
    state.backups_list.set_reads(all);
}

/// Adds one wallet, once by its id.
fn add(
    all: &mut Vec<Read>,
    cx: &Ctx<'_>,
    policy: &WalletPolicy,
    name: &str,
    loaded: Option<&WalletView>,
) {
    let id = Text::of(&policy.id().to_hex());
    if all.iter().any(|r| r.id == id) {
        return;
    }
    let sum = Text::of(policy.checksum());
    let name = Text::of(name);
    let (plan, names, notes) = match kept_backup(cx, policy, &name, loaded) {
        Some(KeptBackup {
            spots,
            names,
            notes,
        }) => (Some(record(cx, (&id, &sum, &name), spots)), names, notes),
        None => (None, Vec::new(), Vec::new()),
    };
    all.push(Read {
        shape: kind_line(policy, &EN),
        interval: Waits::of(policy).interval(),
        id,
        sum,
        name,
        plan,
        names,
        notes,
    });
}

/// The plan an open vault keeps, as the page words a record: nothing of it checked here.
fn record(cx: &Ctx<'_>, (id, sum, name): (&Text, &Text, &Text), spots: Vec<KeptSpot>) -> Record {
    let mut ids: Vec<([u8; 4], [u8; 32])> = Vec::new();
    for fp in spots.iter().flat_map(|s| &s.copies) {
        let mut keys = cx.view.session.keys().all();
        if let Some(k) = keys.find(|k| k.fingerprint.0 == *fp)
            && !ids.contains(&(*fp, k.id.0))
        {
            ids.push((*fp, k.id.0));
        }
    }
    Record {
        sum: sum.clone(),
        id: id.clone(),
        name: name.clone(),
        ids,
        spots: spots
            .into_iter()
            .map(|s| Spot {
                at: s.at,
                holds: s.holds,
                tag: s.tag,
                copies: s.copies,
                untold: s.untold,
                files: s.files,
                secret: s.secret,
            })
            .collect(),
        ..Record::default()
    }
}

/// A place's row was pressed on a wallet whose plan no open vault keeps: its item of the checklist
/// of the backup under way, where one is made, else Back up.
pub(crate) fn place(state: &State, wallet: WalletId, at: At) -> Effects<Msg, Out> {
    let Some(item) = state.backup.inner().item_at(wallet, at) else {
        return Effects::none().then(Msg::back_up(wallet));
    };
    Effects::none()
        .then(Msg::finish_backup(wallet))
        .then(Msg::Backup(FlowMsg::Own(faraday_backup::Own::Open(item))))
}

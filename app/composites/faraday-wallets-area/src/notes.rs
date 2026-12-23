//! The chart's changes to what the open vaults keep of a wallet's plan (`docs/BACKUP-FLOW.md`
//! §18.3, `main`'s `chart_edit.rs`): asked of the vault owner, and what is done once it answers.

use faraday_kernel::vaults::{NoteEdit, Plan, PlanChange, PlanNotes};
use faraday_kernel::{Ctx, Effects, Feature, FlowMsg, Public, WalletId};
use faraday_plan::{At, What};
use faraday_text::Text;
use faraday_wallets::NoteChange as N;

use crate::state::State;
use crate::update::Told;
use crate::{Msg, Out, Wallets};

/// What a change asked of the vault owner was, for what follows once it is kept.
#[derive(Public)]
pub enum Noting {
    /// Nothing is said: the chart shows it.
    Quiet,
    /// I moved every coin.
    CoinsMoved,
    /// Mark checked.
    Checked,
    /// Lost or Exposed: what follows from it is shown.
    Marked(WalletId, At, Option<What>),
    /// A kept old part or share left the plan.
    Destroyed {
        /// The wallet.
        wallet: WalletId,
        /// The part or share.
        old: What,
        /// The plan's answers without it, for the wallet's Backups record.
        answers: Text,
    },
}

/// The chart's change to a wallet's notes, asked of the vault owner, which writes it into each
/// open vault that keeps the wallet's plan. Nothing where the wallet is gone.
pub(crate) fn notes(state: &State, wallet: WalletId, change: N, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(w) = cx.view.session.wallet(wallet) else {
        return Effects::none();
    };
    let (edit, noting) = match change {
        N::Check {
            things,
            date,
            pressed,
        } => (
            NoteEdit::Check { things, date },
            if pressed {
                Noting::Checked
            } else {
                Noting::Quiet
            },
        ),
        N::KeyChecked(fp, date) => (NoteEdit::KeyChecked(fp, date), Noting::Checked),
        N::Marked {
            at,
            what,
            things,
            mark,
        } => (
            NoteEdit::Marked { things, mark },
            Noting::Marked(wallet, at, what),
        ),
        N::Holder(fp, name) => (NoteEdit::Holder(fp, name), Noting::Quiet),
        N::VaultName(v, name) => (NoteEdit::VaultName(v, name), Noting::Quiet),
        N::Moved(date) => (NoteEdit::Moved(date), Noting::CoinsMoved),
        N::Destroyed(what) => return destroyed(wallet, what, cx),
    };
    // The plan the chart shows, for a wallet no open vault keeps one of: its Backups record's.
    let id = w.policy.id().to_hex();
    let plan = state
        .backups_list
        .area()
        .records()
        .iter()
        .find(|r| *r.id == *id)
        .filter(|r| !r.answers.is_empty())
        .and_then(|r| faraday_backup::recorded_plan(&cx.view, wallet, &r.answers))
        .map(Box::new);
    let change = PlanChange::Notes(Box::new(PlanNotes {
        policy: w.policy.clone(),
        edit,
        plan,
    }));
    Effects::none().change(Plan(Box::new(change)), noting, Msg::Noted)
}

/// The kept old part or share `what` is, as Back up names it; `None` for any other thing.
fn old_of(what: What) -> Option<faraday_backup::Old> {
    use faraday_backup::Old;
    match what {
        What::XorKept(i, fp) => Some(Old::Part(i, fp)),
        What::Slip39Kept(i, id, g, m) => Some(Old::Share(i, id, g, m)),
        _ => None,
    }
}

/// A kept old part or share destroyed: each open vault that keeps the wallet's plan is asked to
/// hold it without the part. Nothing where the plan no longer keeps it.
fn destroyed(wallet: WalletId, what: What, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(save) =
        old_of(what).and_then(|old| faraday_backup::without_old(&cx.view, cx.compute, wallet, old))
    else {
        return Effects::none();
    };
    let noting = Noting::Destroyed {
        wallet,
        old: what,
        answers: Text::of(&save.answers.to_text()),
    };
    let change = PlanChange::Save(Box::new(save));
    Effects::none().change(Plan(Box::new(change)), noting, Msg::Noted)
}

/// A change the vaults kept: what the person is told, and who else holds the plan.
pub(crate) fn noted(state: &mut State, noting: Noting, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match noting {
        Noting::Quiet => Effects::none(),
        Noting::CoinsMoved => Effects::none().note(Told::CoinsMoved),
        Noting::Checked => Effects::none().note(Told::Checked),
        Noting::Marked(wallet, at, what) => {
            Effects::none().then(Msg::Wallets(faraday_wallets::Msg::Marked {
                wallet,
                at,
                what,
            }))
        }
        Noting::Destroyed {
            wallet,
            old,
            answers,
        } => {
            // The device's own record follows once a vault holds the plan without the part.
            if let Some(w) = cx.view.session.wallet(wallet) {
                let id = w.policy.id().to_hex();
                let area = state.backups_list.area_mut();
                let mut records = area.records().to_vec();
                if let Some(r) = records
                    .iter_mut()
                    .find(|r| *r.id == *id && !r.answers.is_empty())
                {
                    r.answers = answers;
                    area.set_records(records);
                }
            }
            // An open Back up keeps its unsaved changes, without the part.
            if state.backup.begun()
                && state.backup.inner().is_on(wallet)
                && let Some(old) = old_of(old)
            {
                return Wallets::update(
                    state,
                    Msg::Backup(FlowMsg::Own(faraday_backup::Own::OldDestroyed(old))),
                    cx,
                );
            }
            Effects::none()
        }
    }
}

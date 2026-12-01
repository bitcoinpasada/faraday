use faraday_bip::keys::Fingerprint;
use faraday_kernel::shared::session::RenameWallet;
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, ScanFor, View, WalletId};
use faraday_pass_field as pass;
use faraday_port::event::Key;
use faraday_text::Text;

use crate::chart::{self, Field, Found, NoteChange};
use crate::{Msg, Out, Page, Press, State, Wallets};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The wallet the press is for is not held any more: a press drawn before it left.
    Gone,
}

/// The fingerprints of the keys loaded now.
fn loaded(view: &View<'_>) -> Vec<Fingerprint> {
    view.session.keys().all().map(|k| k.fingerprint).collect()
}

/// Enter in the new name: the name, one line and trimmed, goes to the session, which keeps a
/// secret-looking name out; an empty one changes nothing. The typing ends either way.
fn rename_commit(state: &mut State) -> Effects<Msg, Out> {
    let Some((wallet, typed)) = state.renaming() else {
        return Effects::none();
    };
    let name = typed.lines().next().unwrap_or("").trim().to_owned();
    state.rename_cancel();
    if name.is_empty() {
        return Effects::none();
    }
    Effects::none().change(
        RenameWallet {
            wallet,
            name: Text::of(&name),
        },
        0u8,
        |_, done| Msg::Renamed(done.is_ok()),
    )
}

/// A key while a chart's field is open: a name's characters, or the passphrase through its
/// field, Enter keeping the name or comparing the passphrase and Escape closing the field.
fn chart_key(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(open) = state.chart_mut() else {
        return Effects::none();
    };
    let wallet = open.wallet;
    match open.field.clone() {
        Field::Holder(fp) => name_key(state, key, wallet, |name| {
            NoteChange::Holder(fp, Text::of(name))
        }),
        Field::VaultName(v) => name_key(state, key, wallet, |name| {
            NoteChange::VaultName(v, Text::of(name))
        }),
        Field::Passphrase { key: fp, things } => {
            let _ = pass::update(&mut open.pass, pass::Msg::Key(key, pass::By::Hardware), cx);
            match open.pass.last() {
                pass::Last::Enter => {
                    let typed = open.pass.take();
                    let matched =
                        chart::pass_matches(cx.view.session.keys(), cx.compute, fp, &typed);
                    drop(typed);
                    let date = chart::today(&cx.view.clock);
                    if matched {
                        open.found = Some(Found::Matched {
                            things: things.clone(),
                            date: date.clone(),
                        });
                        Effects::none().out(Out::Notes(wallet, NoteChange::Check { things, date }))
                    } else {
                        open.found = Some(Found::Different);
                        Effects::none()
                    }
                }
                pass::Last::Escape => {
                    state.chart_close();
                    Effects::none()
                }
                pass::Last::Typed => {
                    open.found = None;
                    Effects::none()
                }
                pass::Last::Nothing | pass::Last::Refused(_) | pass::Last::Ignored => {
                    Effects::none()
                }
            }
        }
    }
}

/// A key into a holder's or a vault's name: Enter hands the name on and closes the field.
fn name_key(
    state: &mut State,
    key: Key,
    wallet: WalletId,
    change: impl FnOnce(&str) -> NoteChange,
) -> Effects<Msg, Out> {
    let Some(open) = state.chart_mut() else {
        return Effects::none();
    };
    match key {
        Key::Char(c) => open.type_name(c),
        Key::Backspace | Key::Delete => {
            open.name.pop();
        }
        Key::Enter => {
            let change = change(&open.name);
            state.chart_close();
            return Effects::none().out(Out::Notes(wallet, change));
        }
        Key::Escape => state.chart_close(),
        Key::Up
        | Key::Down
        | Key::Left
        | Key::Right
        | Key::Tab
        | Key::BackTab
        | Key::Home
        | Key::End
        | Key::PageUp
        | Key::PageDown
        | Key::SelectAll
        | Key::Paste => {}
    }
    Effects::none()
}

impl Feature for Wallets {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(Press::Tick { wallet, key }) => {
                let _ = state.tick(wallet, usize::from(key));
            }
            Msg::Press(Press::Rename(wallet)) => {
                // Pressing the name again keeps what is typed.
                if state.renaming().is_none_or(|(w, _)| w != wallet)
                    && let Some(w) = cx.view.session.wallet(wallet)
                {
                    state.rename_begin(wallet, w.name.as_str());
                }
            }
            Msg::Press(Press::Chart { wallet, field }) => state.chart_open(wallet, field),
            Msg::Press(Press::Open(wallet)) => {
                state.show_wallet(wallet);
                return Effects::none().out(Out::Open(Page::Wallets));
            }
            Msg::Press(Press::ScanKey) => return Effects::none().out(Out::Scan(ScanFor::Key)),
            Msg::Press(Press::Make) => return Effects::none().out(Out::CreateWallet),
            Msg::Press(Press::Restore) => return Effects::none().out(Out::RestoreWallet),
            Msg::Press(Press::SpendBackup) => return Effects::none().out(Out::SpendBackup),
            Msg::Key(key) if state.chart().is_some() => return chart_key(state, key, cx),
            Msg::Key(Key::Char(c)) => state.rename_type(c),
            Msg::Key(Key::Backspace) => state.rename_backspace(),
            Msg::Key(Key::Escape) => state.rename_cancel(),
            Msg::Key(Key::Enter) => return rename_commit(state),
            Msg::Key(
                Key::Delete
                | Key::Up
                | Key::Down
                | Key::Left
                | Key::Right
                | Key::Tab
                | Key::BackTab
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown
                | Key::SelectAll
                | Key::Paste,
            ) => {}
            Msg::Renamed(true) => {}
            Msg::Renamed(false) => return Effects::none().note(Refusal::Gone),
        }
        Effects::none()
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Shared(Changed::Session(changed)) => match changed {
                session::Changed::WalletCame(id) => {
                    if let Some(w) = cx.view.session.wallet(*id) {
                        state.came(*id, &w.policy, cx.view.session.keys(), cx.compute);
                    }
                }
                session::Changed::WalletGone(id) => state.gone(*id),
                session::Changed::KeyCame(id) => {
                    let new: Vec<Fingerprint> = cx
                        .view
                        .session
                        .key(*id)
                        .map(|k| k.fingerprint)
                        .into_iter()
                        .collect();
                    state.keys_changed(cx.view.session.keys(), cx.compute, &loaded(&cx.view), &new);
                }
                session::Changed::KeyGone(_) => {
                    state.keys_changed(cx.view.session.keys(), cx.compute, &loaded(&cx.view), &[]);
                }
                session::Changed::HeldReleased(_)
                | session::Changed::FileCame(_)
                | session::Changed::FileGone(_)
                | session::Changed::Network(_) => {}
            },
            Notice::Left => state.rename_cancel(),
            Notice::Shared(Changed::Vaults(_) | Changed::Settings(_))
            | Notice::Hide
            | Notice::Facts(_)
            | Notice::LockStopped => {}
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::Tick { wallet, .. }) => (view.session.wallet(*wallet).is_none()
                || !state.holds_wallet(*wallet))
            .then_some(Refusal::Gone),
            Msg::Press(Press::Open(wallet) | Press::Rename(wallet)) => view
                .session
                .wallet(*wallet)
                .is_none()
                .then_some(Refusal::Gone),
            Msg::Press(Press::Chart { wallet, .. }) => view
                .session
                .wallet(*wallet)
                .is_none()
                .then_some(Refusal::Gone),
            Msg::Press(Press::Make | Press::Restore | Press::SpendBackup | Press::ScanKey)
            | Msg::Key(_)
            | Msg::Renamed(_) => None,
        }
    }
}

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::shared::session::WalletSource;
use faraday_kernel::shared::session::{CheckPassphrase, PassCheck, RemoveWallet, RenameWallet};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::vaults::{KeepTicks, SetTick};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, ScanFor, View, WalletId};
use faraday_pass_field as pass;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_vault::records::{field, kind};

use crate::chart::{self, Field, NoteChange, Say};
use crate::vault_keys::Said;
use crate::{Act, Msg, Out, Page, Press, State, Wallets};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The wallet the press is for is not held any more: a press drawn before it left.
    Gone,
    /// A press while the chart's passphrase is checked: only Escape is taken.
    Checking,
    /// The first receive address's code, asked while a key of the wallet waits for its backup
    /// (F31).
    BackUpFirst,
    /// A register sheet's ticks name a key the wallet does not have, or are not one per key of
    /// the policy the sheet asked about: nothing is merged.
    NotInWallet,
    /// The key the press is for is not held any more, or a wallet held now uses it.
    KeyGone,
    /// The session did not add an Electrum key's wallet: the line said after its answer.
    ElectrumNotLoaded,
    /// I moved every coin for a wallet whose plan no open vault keeps: nothing would keep the
    /// date.
    NoPlan,
    /// I moved every coin with the clock not checked: no date is kept from it.
    NoClock,
}

/// Costs a parse of each wallet record of each open vault. A wallet that came from a vault takes
/// the ticks that vault's records of the same wallet keep, key by key and never by place: a
/// second record of the wallet in another key order adds its ticks to the first's, as `main`'s
/// load did. The person's ticks of this session are kept.
fn read_back(state: &mut State, id: WalletId, policy: &WalletPolicy, view: &View<'_>, c: &Compute) {
    let same = policy.same_text();
    let store = view.vaults.open();
    for vault in store.ids() {
        for (_, r) in store.records(vault).of(kind::WALLET) {
            let Some(own) = r
                .public_text(field::WALLET)
                .and_then(|t| WalletPolicy::parse_any(c, t).ok())
            else {
                continue;
            };
            if *own.same_text() != *same {
                continue;
            }
            let checked = r.keys_checked();
            let ticks: Vec<bool> = (0..own.keys().len())
                .map(|k| checked.contains(&k))
                .collect();
            state.merge_ticks(id, &own, &ticks);
        }
    }
}

/// Costs a parse of each plan record of each open vault. The holder's name of key `fp` a plan an
/// open vault keeps for wallet `id` notes, the last one read; `None` where none does.
fn kept_holder(view: &View<'_>, c: &Compute, id: WalletId, fp: [u8; 4]) -> Option<Text> {
    use faraday_plan::Note;
    use faraday_plan::kept::Described;
    let w = view.session.wallet(id)?;
    let store = view.vaults.open();
    let mut name = None;
    for vault in store.ids() {
        for (_, r) in store.records(vault).of(kind::PLAN) {
            let Some(d) = r
                .public_text(field::PLAN_WALLET)
                .and_then(|t| Described::read(c, t))
            else {
                continue;
            };
            if !d.is_of(&w.policy) {
                continue;
            }
            for line in r.public_all(field::PLAN_NOTE) {
                let line = Text::from_utf8_lossy(line);
                if let Some(Note::Holder(f, n)) = Note::from_text(&line, usize::MAX)
                    && f == fp
                {
                    name = Some(n);
                }
            }
        }
    }
    name
}

/// Costs a parse of each plan record of each open vault and a map of each plan read, for each
/// wallet held. Each wallet's backup row is read again from the plans the open vaults keep.
fn backups(state: &mut State, cx: &Ctx<'_>) {
    state.backups_read(|policy| crate::backup_row::read(&cx.view, cx.compute, policy));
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
    let name = typed.lines().next().unwrap_or("").trim().to_owned(); // public text: a wallet's name, fingerprint and checksum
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
        |_, done| Msg::Renamed(done),
    )
}

/// A key while a chart's field is open: a name's characters, or the passphrase through its
/// field, Enter keeping the name or comparing the passphrase and Escape closing the field.
fn chart_key(state: &mut State, key: Key, by: pass::By, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(open) = state.chart_mut() else {
        return Effects::none();
    };
    let wallet = open.wallet;
    match open.field.clone() {
        Field::Holder(fp) => name_key(state, key, wallet, |name| {
            NoteChange::Holder(fp, Text::of(name.trim()))
        }),
        Field::VaultName(v) => name_key(state, key, wallet, |name| {
            NoteChange::VaultName(v, Text::of(name.trim()))
        }),
        // Nothing is typed on these: Escape closes them.
        Field::Node(_) | Field::Line(..) | Field::Marked(..) => {
            if key == Key::Escape {
                state.chart_close();
            }
            Effects::none()
        }
        Field::Passphrase { key: fp, .. } => {
            // A check waiting for the session takes no key but Escape, which ends it: its answer
            // is dropped (the session's job runs to its end and wipes what it holds).
            if state.chart_checking() {
                if key == Key::Escape {
                    state.chart_close();
                }
                return Effects::none();
            }
            let Some(open) = state.chart_mut() else {
                return Effects::none();
            };
            let _ = pass::update(&mut open.pass, pass::Msg::Key(key, by), cx);
            if matches!(open.pass.last(), pass::Last::Typed) {
                open.matched = None;
            }
            match open.pass.last() {
                pass::Last::Enter => {
                    let Some((ticket, typed)) = state.chart_check_begin() else {
                        return Effects::none();
                    };
                    // The session works the check out: a key not loaded is answered as different.
                    Effects::none().change(
                        CheckPassphrase {
                            key: fp,
                            passphrase: typed,
                        },
                        ticket,
                        |ticket, found| Msg::PassChecked { ticket, found },
                    )
                }
                pass::Last::Escape => {
                    state.chart_close();
                    Effects::none()
                }
                pass::Last::Typed
                | pass::Last::Nothing
                | pass::Last::Refused(_)
                | pass::Last::Moved
                | pass::Last::Ignored => Effects::none(),
            }
        }
    }
}

/// The check's answer: a match marks the passphrase's line of the chart checked, if the chart is
/// still open on that check. A check a lock stopped is said: the field it empties reads otherwise
/// as a passphrase that is wrong.
fn checked(state: &mut State, ticket: u32, found: PassCheck, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let matched = match found {
        PassCheck::Matches => Some(true),
        PassCheck::Differs => Some(false),
        PassCheck::Stopped => None,
    };
    let Some((wallet, _, things)) = state.chart_check_end(ticket, matched) else {
        return Effects::none();
    };
    match found {
        PassCheck::Matches => {}
        PassCheck::Differs => return Effects::none(),
        PassCheck::Stopped => return Effects::none().note(Said::CheckStopped),
    }
    let date = chart::today(&cx.view.clock);
    let things = chart::checkable(&things);
    // Opened from the key, no line of the chart is named: the match is shown and nothing dated.
    if things.is_empty() {
        return Effects::none();
    }
    Effects::none().out(Out::Notes(
        wallet,
        NoteChange::Check {
            things,
            date,
            pressed: false,
        },
    ))
}

/// What the chart's sheet says of a thing, or of all a node keeps, as the change to the plan's
/// notes it is. Nothing where the plan no longer keeps it.
fn said(
    state: &State,
    wallet: WalletId,
    (at, what): (faraday_plan::At, Option<faraday_plan::What>),
    say: Say,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    use faraday_plan::Mark;
    let things: Vec<chart::Thing> = state
        .backup(wallet)
        .and_then(|b| b.spot(at))
        .map(|s| {
            s.things
                .iter()
                .map(|t| (at, t.what))
                .filter(|(_, w)| what.is_none_or(|x| x == *w))
                .collect()
        })
        .unwrap_or_default();
    let marked = |things, mark| NoteChange::Marked {
        at,
        what,
        things,
        mark,
    };
    let change = match say {
        Say::Checked => NoteChange::Check {
            things: chart::checkable(&things),
            date: chart::today(&cx.view.clock),
            pressed: true,
        },
        Say::Lost => marked(things, Mark::Lost),
        Say::Exposed => marked(things, Mark::Exposed),
        Say::Destroyed => match things.as_slice() {
            [(_, w)] => NoteChange::Destroyed(*w),
            _ => return Effects::none(),
        },
    };
    let none = match &change {
        NoteChange::Check { things, .. } | NoteChange::Marked { things, .. } => things.is_empty(),
        _ => false,
    };
    if none {
        return Effects::none();
    }
    Effects::none().out(Out::Notes(wallet, change))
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
        | Key::Paste
        | Key::Help => {}
    }
    Effects::none()
}

/// A row of the card's What you can do: what it opens, or Remove from session, which acts at once
/// (`main`'s `RemoveWallet`; the wallet's keys stay loaded).
fn acted(wallet: WalletId, act: Act, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_kernel::Tool;
    match act {
        Act::Spend => Effects::none().out(Out::SpendFrom(wallet)),
        Act::AddKey => Effects::none().out(Out::AddKey),
        // Continue the backup: the one left part way, as it was left.
        Act::BackUp
            if cx
                .view
                .session
                .wallet(wallet)
                .is_some_and(|w| cx.view.facts.backups.part_way(w)) =>
        {
            Effects::none().out(Out::FinishBackup(wallet))
        }
        Act::BackUp => Effects::none().out(Out::BackUp(wallet)),
        Act::FinishBackup => Effects::none().out(Out::FinishBackup(wallet)),
        Act::CheckAddress => Effects::none().out(Out::Go(Tool::CheckAddress)),
        Act::SignMessage => Effects::none().out(Out::Go(Tool::SignMessage)),
        Act::Explore => Effects::none().out(Out::Go(Tool::Explore)),
        Act::NewFrom => Effects::none().out(Out::NewFrom(wallet)),
        Act::MoveMoney => Effects::none().out(Out::MoveMoney(wallet)),
        Act::ShowWallet => match cx.view.session.wallet(wallet) {
            Some(w) => Effects::none().out(Out::Code(
                faraday_kernel::CodeOf::Descriptor(wallet),
                w.policy.to_descriptor_checksummed(),
            )),
            None => Effects::none(),
        },
        Act::Remove => Effects::none().change(RemoveWallet(wallet), (), |(), _| Msg::Removed),
    }
}

/// The person's ticks of each wallet, set on the session's wallet where they differ from what it
/// shows (`WalletView::ticks`), so a screen of another feature (Spend's Review) reads them there.
fn ticks_said(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let mut fx = Effects::none();
    for (wallet, ticks) in state.tick_marks() {
        let Some(w) = cx.view.session.wallet(wallet) else {
            continue;
        };
        if (0..ticks.len().max(w.ticks.len()))
            .all(|i| w.ticked(i) == ticks.get(i).copied().unwrap_or(false))
        {
            continue;
        }
        let set = session::TickKeys {
            wallet,
            ticks: ticks.to_vec(),
        };
        fx = fx.change(set, (), |(), ()| Msg::TicksSet);
    }
    fx
}

fn step(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match msg {
        Msg::Press(Press::Tick { wallet, key }) => {
            let key = usize::from(key);
            // Each open vault keeping the wallet sets or clears the key as the card now shows it
            // (`main`'s `vault_toggle_tick`); a key a loaded key gives is not the person's to tick
            // and sends nothing.
            if state.tick(wallet, key)
                && let Some(policy) = state.policy_of(wallet)
                && let Some(on) = state.ticked(wallet, key)
            {
                let set = SetTick {
                    policy: policy.clone(),
                    key,
                    on,
                };
                return Effects::none().change(set, (), |(), done| Msg::TicksKept(done));
            }
        }
        Msg::Press(Press::Rename(wallet)) => {
            // Pressing the name again keeps what is typed.
            if state.renaming().is_none_or(|(w, _)| w != wallet)
                && let Some(w) = cx.view.session.wallet(wallet)
            {
                state.rename_begin(wallet, w.name.as_str());
            }
        }
        Msg::Press(Press::Chart { wallet, field }) => {
            let holder = match &field {
                Field::Holder(fp) => Some(*fp),
                _ => None,
            };
            // A vault's name kept already is the name the field opens on.
            let named = match &field {
                Field::VaultName(v) => state
                    .backup(wallet)
                    .and_then(|b| b.vault_name(*v))
                    .map(Text::of),
                _ => None,
            };
            state.chart_open(wallet, field);
            if let Some(name) = named
                && let Some(open) = state.chart_mut()
            {
                open.name = name;
            }
            // A holder's name kept already is the name the field opens on.
            if let Some(fp) = holder
                && let Some(kept) = kept_holder(&cx.view, cx.compute, wallet, fp)
                && let Some(open) = state.chart_mut()
            {
                open.name = kept;
            }
        }
        Msg::Press(Press::ChartSay {
            wallet,
            at,
            what,
            say,
        }) => return said(state, wallet, (at, what), say, cx),
        Msg::Press(Press::ChartItem { wallet, item }) => {
            return Effects::none().out(Out::BackUpItem(wallet, item));
        }
        Msg::Press(Press::KeyChecked { wallet, key }) => {
            let date = chart::today(&cx.view.clock);
            return Effects::none().out(Out::Notes(wallet, NoteChange::KeyChecked(key, date)));
        }
        Msg::Marked { wallet, at, what } => {
            let on = match state.chart() {
                Some((w, Field::Node(a))) => w == wallet && *a == at && what.is_none(),
                Some((w, Field::Line(a, x))) => w == wallet && *a == at && what == Some(*x),
                _ => false,
            };
            if on {
                state.chart_open(wallet, Field::Marked(at, what));
            }
        }
        // The sheet's buttons do what Enter and Escape do in its field.
        Msg::Press(Press::ChartKey(typed)) => {
            return chart_key(state, typed.key, typed.by.into(), cx);
        }
        // The new name's own key route: what the keyboard types into it.
        Msg::Press(Press::RenameKey(typed)) => return step(state, Msg::Key(typed.key), cx),
        // Pressing the field keeps the typing where it is.
        Msg::Press(Press::ChartField) => {}
        Msg::Press(Press::ChartSave) => {
            return chart_key(state, Key::Enter, pass::By::Hardware, cx);
        }
        Msg::Press(Press::ChartCancel) => {
            return chart_key(state, Key::Escape, pass::By::Hardware, cx);
        }
        Msg::Press(Press::PublicFiles(wallet)) => {
            return Effects::none().out(Out::PublicFiles(wallet));
        }
        Msg::Press(Press::Open(wallet)) => {
            state.show_wallet(wallet);
            return Effects::none().out(Out::Open(Page::Wallets));
        }
        Msg::Press(Press::Silent(wallet)) => return Effects::none().out(Out::Silent(wallet)),
        // Refused before it reaches here while a key of the wallet waits for its backup.
        Msg::Press(Press::Receive(wallet)) => {
            if let Some(address) = state.receive(wallet) {
                let address = address.clone();
                return Effects::none().out(Out::Code(faraday_kernel::CodeOf::Address, address));
            }
        }
        Msg::Press(Press::Act { wallet, act }) => {
            // A sheet of the chart that offered it ends with it (`main`'s `chart_move_money`).
            state.chart_close();
            return acted(wallet, act, cx);
        }
        // Refused before it reaches here with no vault open, the clock not checked, or no
        // relative wait: the date kept is a checked one.
        Msg::Press(Press::Moved(wallet)) => {
            let date = chart::today(&cx.view.clock);
            return Effects::none().out(Out::Notes(wallet, NoteChange::Moved(date)));
        }
        Msg::Press(Press::SetTime) => return Effects::none().out(Out::SetTime),
        Msg::Press(Press::LoadFromVault { wallet, key }) => {
            return crate::vault_keys::load(wallet, key, cx);
        }
        Msg::Press(Press::VaultSeeds(wallet)) => {
            return Effects::none().out(Out::VaultSeeds(wallet));
        }
        Msg::VaultKey { vault, done } => return crate::vault_keys::loaded(vault, done),
        Msg::Removed => {}
        Msg::Press(Press::ScanKey) => return Effects::none().out(Out::Scan(ScanFor::Key)),
        // The session answers a press on its pane's rows with nothing (04 §12.4).
        Msg::Press(Press::Session(_)) => return Effects::none(),
        Msg::Press(Press::Make) => return Effects::none().out(Out::CreateWallet),
        Msg::Press(Press::Restore) => return Effects::none().out(Out::RestoreWallet),
        Msg::Press(Press::SpendBackup) => return Effects::none().out(Out::SpendBackup),
        Msg::Press(Press::AddKey) => return Effects::none().out(Out::AddKey),
        Msg::Press(Press::NewKey) => return Effects::none().out(Out::NewKey),
        Msg::Press(Press::FromKey(fp)) => return Effects::none().out(Out::CreateFromKey(fp)),
        Msg::Press(Press::Electrum(fp)) => {
            // Refused before it reaches here where the key is gone or no Electrum key.
            if let Some(add) = crate::electrum::wallet(cx, fp) {
                return Effects::none().change(add, (), |(), done| {
                    Msg::ElectrumAdded(done.map_err(Box::new))
                });
            }
        }
        Msg::ElectrumAdded(Ok(wallet)) => {
            state.show_wallet(wallet);
            return Effects::none().out(Out::Open(Page::Wallets));
        }
        Msg::ElectrumAdded(Err(_)) => return Effects::none().note(Refusal::ElectrumNotLoaded),
        Msg::Key(key) if state.chart().is_some() => {
            return chart_key(state, key, pass::By::Hardware, cx);
        }
        Msg::PassKey(typed) => {
            return chart_key(state, typed.key, typed.by.into(), cx);
        }
        // The passphrase's field pressed, its eye, or a place in it. A check waiting takes none.
        Msg::Press(Press::ChartPass(press)) => {
            if !state.chart_checking()
                && let Some(open) = state.chart_mut()
            {
                let _ = pass::update(&mut open.pass, pass::Msg::Press(press), cx);
            }
        }
        // Handed on as `Msg::PassKey`, which is withheld, before it is a press.
        Msg::Press(Press::ChartPassKey(typed)) => return step(state, Msg::PassKey(typed), cx),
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
            | Key::Paste
            | Key::Help,
        ) => {}
        Msg::Renamed(Ok(())) => {}
        // The wallet left between the press and Enter: the name went nowhere, and the person is
        // told.
        Msg::Renamed(Err(_)) => return Effects::none().note(Refusal::Gone),
        Msg::Ticked {
            wallet,
            from,
            ticks,
        } => {
            state.merge_ticks(wallet, &from, &ticks);
            // Each open vault keeping the wallet keeps the ticks too (`main`'s
            // `vault_keep_sheet_ticks`).
            if let Some(policy) = state.policy_of(wallet) {
                let keep = KeepTicks {
                    policy: policy.clone(),
                    from: *from,
                    ticks,
                };
                return Effects::none().change(keep, (), |(), done| Msg::TicksKept(done));
            }
        }
        Msg::TicksKept(_) | Msg::TicksSet => {}
        Msg::PassChecked { ticket, found } => return checked(state, ticket, found, cx),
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
        // A press but its own closes the chart's open field, and a passphrase typed in it.
        if let Msg::Press(p) = &msg
            && !matches!(
                p,
                Press::Chart { .. }
                    | Press::Tick { .. }
                    | Press::ChartKey(_)
                    | Press::ChartField
                    | Press::ChartPass(_)
                    | Press::ChartPassKey(_)
                    | Press::ChartSay { .. }
                    | Press::ChartSave
                    | Press::ChartCancel
            )
        {
            state.chart_close();
        }
        step(state, msg, cx).and(ticks_said(state, cx))
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Shared(Changed::Session(changed)) => match changed {
                session::Changed::WalletCame(id) => {
                    if let Some(w) = cx.view.session.wallet(*id)
                        && state.came(
                            *id,
                            (&w.policy, w.network),
                            cx.view.session.keys(),
                            cx.compute,
                        )
                    {
                        if matches!(w.source, WalletSource::Vault(_)) {
                            read_back(state, *id, &w.policy, &cx.view, cx.compute);
                        }
                        backups(state, cx);
                        return ticks_said(state, cx);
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
                    backups(state, cx);
                }
                session::Changed::KeyGone(_) => {
                    state.keys_changed(cx.view.session.keys(), cx.compute, &loaded(&cx.view), &[]);
                    backups(state, cx);
                }
                session::Changed::Held(_)
                | session::Changed::Renamed
                | session::Changed::HeldReleased(_)
                | session::Changed::FileCame(_)
                | session::Changed::FileGone(_)
                | session::Changed::Network(_) => {}
            },
            // The page left: a rename is given up (a name is no secret), and a passphrase check
            // out with it.
            Notice::Left => {
                state.rename_cancel();
                state.chart_check_forget();
            }
            Notice::Hide => faraday_kernel::AtLock::hide(state),
            // Vaults' Save wrote the wallet's record: it keeps the person's ticks of its keys
            // (`main`'s `vault_save_wallet` wrote `key_ticks`), matched key by key; the plans the
            // vault keeps are read again, as at every vault change.
            Notice::Shared(Changed::Vaults(faraday_kernel::vaults::Changed::WalletSaved(
                _,
                id,
            ))) => {
                backups(state, cx);
                if let Some((policy, ticks)) = state.ticks_held(*id) {
                    let keep = KeepTicks {
                        policy: policy.clone(),
                        from: policy.clone(),
                        ticks: ticks.to_vec(),
                    };
                    return Effects::none().change(keep, (), |(), done| Msg::TicksKept(done));
                }
            }
            // A vault opened, closed or saved: the plans it keeps are read again.
            Notice::Shared(Changed::Vaults(_)) => backups(state, cx),
            Notice::Shared(Changed::Settings(_)) | Notice::Facts(_) | Notice::LockStopped => {}
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        // A26: while the check waits, every press is refused.
        if matches!(msg, Msg::Press(_)) && state.chart_checking() {
            return Some(Refusal::Checking);
        }
        match msg {
            Msg::Ticked {
                wallet,
                from,
                ticks,
            } => {
                if view.session.wallet(*wallet).is_none() || !state.holds_wallet(*wallet) {
                    Some(Refusal::Gone)
                } else {
                    (!state.ticks_fit(*wallet, from, ticks)).then_some(Refusal::NotInWallet)
                }
            }
            Msg::Press(Press::Tick { wallet, .. }) => (view.session.wallet(*wallet).is_none()
                || !state.holds_wallet(*wallet))
            .then_some(Refusal::Gone),
            Msg::Press(
                Press::Open(wallet)
                | Press::Rename(wallet)
                | Press::PublicFiles(wallet)
                | Press::Act { wallet, .. }
                | Press::LoadFromVault { wallet, .. }
                | Press::VaultSeeds(wallet),
            ) => view
                .session
                .wallet(*wallet)
                .is_none()
                .then_some(Refusal::Gone),
            Msg::Press(Press::Moved(wallet)) => {
                if view.session.wallet(*wallet).is_none()
                    || state.waits(*wallet).is_none_or(|w| w.shortest.is_none())
                {
                    Some(Refusal::Gone)
                } else if view.vaults.kept_plan(*wallet).is_none() {
                    Some(Refusal::NoPlan)
                } else if view.clock.checked().is_none() {
                    Some(Refusal::NoClock)
                } else {
                    None
                }
            }
            Msg::Press(
                Press::Chart { wallet, .. }
                | Press::ChartSay { wallet, .. }
                | Press::KeyChecked { wallet, .. },
            ) => view
                .session
                .wallet(*wallet)
                .is_none()
                .then_some(Refusal::Gone),
            // The plan may have changed since the sheet was drawn: the item is still on it.
            Msg::Press(Press::ChartItem { wallet, item }) => state
                .backup(*wallet)
                .is_none_or(|b| !b.items.contains(item))
                .then_some(Refusal::Gone),
            Msg::Press(Press::Receive(wallet)) => match view.session.wallet(*wallet) {
                Some(w) => crate::card::waits_for_backup(view, w).then_some(Refusal::BackUpFirst),
                None => Some(Refusal::Gone),
            },
            Msg::Press(Press::Silent(wallet)) => view
                .session
                .wallet(*wallet)
                .is_none_or(|w| w.policy.silent().is_none())
                .then_some(Refusal::Gone),
            Msg::Press(Press::FromKey(fp)) => (!crate::loose::loose_keys(view)
                .iter()
                .any(|k| k.fingerprint == *fp))
            .then_some(Refusal::KeyGone),
            Msg::Press(Press::Electrum(fp)) => view
                .session
                .keys()
                .find(*fp)
                .is_none_or(|k| k.electrum.is_none())
                .then_some(Refusal::KeyGone),
            Msg::Press(
                Press::Make
                | Press::Restore
                | Press::SpendBackup
                | Press::AddKey
                | Press::NewKey
                | Press::ScanKey
                | Press::RenameKey(_)
                | Press::ChartKey(_)
                | Press::ChartField
                | Press::ChartPass(_)
                | Press::ChartPassKey(_)
                | Press::ChartSave
                | Press::ChartCancel
                | Press::SetTime
                | Press::Session(_),
            )
            | Msg::Key(_)
            | Msg::PassKey(_)
            | Msg::Marked { .. }
            | Msg::TicksKept(_)
            | Msg::TicksSet
            | Msg::ElectrumAdded(_)
            | Msg::PassChecked { .. }
            | Msg::Removed
            | Msg::VaultKey { .. }
            | Msg::Renamed(_) => None,
        }
    }
}

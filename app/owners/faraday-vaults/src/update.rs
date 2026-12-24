use faraday_gpg::Gpg;
use faraday_kernel::Never;
use faraday_kernel::feature::{KeyFlow, KeyMark, VaultLead};
use faraday_kernel::vaults::{self, Change};
use faraday_kernel::{AnyChange, ChangeId, Done, Owner};
use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, FlowMsg, Notice, Route, View, route,
};
use faraday_keys::vault::VaultId;
use faraday_port::event::Key;
use faraday_randomness::Randomness;
use faraday_totp::Totp;
use faraday_vault::records::kind;
use faraday_vault_contents::VaultContents;
use faraday_vault_list::VaultList;
use faraday_vault_unlock::VaultUnlock;

use crate::shown::Up;
use crate::state::{Asker, OpenVault, Reader};
use crate::summaries::{Summary, hex_id};
use crate::{gpg, history, keys_read, labels, save, signed, ticks};

use crate::{Msg, Out, State, Vaults};

impl Feature for Vaults {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::start(carried, cx), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        let fx = step(state, msg, cx);
        let fx = fx.and(settle(state, cx));
        state.open.refresh_unsealed(&state.on_stick);
        read_marks(state, cx);
        let fx = fx.and(crate::files_kept::ask(state, cx));
        crate::files_kept::refresh(state, cx);
        state
            .open
            .refresh_copies(&state.file_shas, &state.summaries);
        fx
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        let fx = noticed(state, notice, cx);
        let fx = fx.and(settle(state, cx));
        state.open.refresh_unsealed(&state.on_stick);
        read_marks(state, cx);
        let fx = fx.and(crate::files_kept::ask(state, cx));
        crate::files_kept::refresh(state, cx);
        state
            .open
            .refresh_copies(&state.file_shas, &state.summaries);
        fx
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }

    /// What the lock did with each vault goes across (05 §7.4).
    fn carry(state: &mut State, into: &mut Carried) {
        <faraday_vault_seal::VaultSeal as Feature>::carry(&mut state.seal, into);
        signed::carry(state, into);
        state.pending_marks.carry(into);
        // The copies seen of each vault go across a lock, as `main` kept them for the power-on.
        if !state.summaries.all().is_empty() {
            into.put(crate::summaries::SUMMARIES, &state.summaries);
        }
        // The sticks vault files are on go across too, as `main` kept its receipt and
        // `vault-from` until power-off (`docs/VAULT.md` §6).
        state.on_stick.carry(into);
    }
}

/// What the one open vault holds of the session's keys and wallets, for Vaults' pane: read again
/// only where the vault or the session changed (a key loaded, a Save, a lock), never while
/// drawing; with no vault or several open there are none.
fn read_marks(state: &mut State, cx: &Ctx<'_>) {
    let one = match state.open.each() {
        [o] => Some(o.id),
        _ => None,
    };
    state
        .marks
        .read(cx.compute, &state.open.store, one, cx.view.session);
}

/// What holds after each message and notice: the contents page is covered exactly while the codes
/// screen is up (it holds no secret and makes no code then, and keeps its item and its form), and
/// the codes screen's Add form lives only as long as its form.
fn settle(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !state.contents.form_is_up() {
        state.open.from_codes = false;
    }
    // The dice entry goes with the form it was opened on: its rolls are wiped.
    let fx = if state.dice.entry().0.is_open() && !state.list.inner().dice_open() {
        let close = faraday_randomness::Press::Dice(faraday_randomness::Pad::Close);
        route::<Randomness>(&mut state.dice, close.into(), cx).lift(Msg::Dice, dice_out)
    } else {
        Effects::none()
    };
    fx.and(covered(state, cx))
        .and(unlock_left(state))
        .and(import_offered(state))
        .and(crate::room::ask(state))
}

/// The Load sheet of the vault the import opened is gone, however it went: the import is told the
/// vault is open, and goes on to its next.
fn import_offered(state: &mut State) -> Effects<Msg, Out> {
    match state.import_offers {
        Some(vault) if !state.contents.load_sheet_of(vault) => {
            state.import_offers = None;
            import_answered(state, faraday_kernel::feature::UnlockAnswer::Opened)
        }
        Some(_) | None => Effects::none(),
    }
}

/// The ticket of the import's live ask, where it is for `file`.
fn import_asks(state: &State, file: faraday_kernel::FileId) -> Option<faraday_kernel::Ticket> {
    let (ticket, asked) = state.import_ask.filter(|_| state.import_live.live())?;
    (asked == file).then_some(ticket)
}

/// The import's ask is answered and over; one a lock ended says nothing.
fn import_answered(
    state: &mut State,
    answer: faraday_kernel::feature::UnlockAnswer,
) -> Effects<Msg, Out> {
    match state.import_ask.take().filter(|_| state.import_live.live()) {
        Some((ticket, _)) => {
            state.import_live.forget();
            Effects::none().out(Out::UnlockAnswered(ticket, answer))
        }
        None => Effects::none(),
    }
}

/// Unlock, asked for by a page that waits for the vault (`unlock_back`), ended with the vault
/// locked, by Back, Escape or Keep locked: that page is shown again.
fn unlock_left(state: &mut State) -> Effects<Msg, Out> {
    if state.unlock.picked().is_none() {
        state.setup.drop_code();
        state.key_page = None;
    }
    if state.unlock_back && state.unlock.picked().is_none() {
        state.unlock_back = false;
        return Effects::none().out(Out::UnlockLeft);
    }
    Effects::none()
}

/// Covers the contents page while the codes screen is up.
fn covered(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let over = state.totp.is_up();
    if over == state.contents.is_covered() {
        return Effects::none();
    }
    Vaults::update(
        state,
        Msg::Contents(faraday_vault_contents::Msg::Cover(over)),
        cx,
    )
}

fn step(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let stick = crate::stick::is_in(&cx.view);
    if stick && crate::stick::waits(state, &msg) {
        return crate::stick::hold(state, msg);
    }
    {
        match msg {
            Msg::Given(id, change) => given(state, id, change, cx),
            Msg::Press(press) => Vaults::update(state, press.into(), cx),
            Msg::Key(key) => {
                // Each page says whether the key may be secret (`Up::typing`): with a stick in, such
                // a page gets no key from the root, the one place a vault page's key with no field
                // route of its own is refused (SECURITY-MODEL, "A stick plugged in while a vault is
                // open").
                let up = Up::of(state);
                if stick && up.typing().is_private() {
                    return Effects::none();
                }
                let to = match up {
                    Up::Seeds => Msg::Contents(faraday_vault_contents::Msg::Key(key)),
                    Up::Unlock => Msg::Unlock(faraday_vault_unlock::Msg::Key(key)),
                    Up::NewVault if dice_typed(state) && key != Key::Escape => {
                        Msg::Dice(faraday_randomness::Msg::Key(key))
                    }
                    Up::NewVault | Up::List => Msg::List(faraday_vault_list::Msg::Key(key)),
                    Up::Codes => Msg::Totp(faraday_totp::Msg::Key(key)),
                    Up::Contents => Msg::Contents(faraday_vault_contents::Msg::Key(key)),
                };
                Vaults::update(state, to, cx)
            }
            Msg::StickOut => crate::stick::out(state),
            Msg::Asked(who, inner) => match state.gates.ask(who, inner) {
                Some(gate) => Effects::none().out(Out::Reveal(gate)),
                None => Effects::none(),
            },
            Msg::ScanAsked(who, scan) => {
                // A setup code is scanned into the form Add an entry opens: where that form is
                // refused (a read-only vault, a stick in the way) the camera is not asked.
                if who == Asker::Totp && form_refused(state, cx) {
                    return Effects::none();
                }
                let ticket = state.scan.begin();
                state.scan_by = Some(who);
                Effects::none().out(Out::ScanAsked(ticket, scan))
            }
            // Only the ask this composite has out is answered; a late answer, or one for another
            // ask, is dropped (and wiped with the text).
            Msg::Scanned(ticket, text) => {
                if !state.scan.take(ticket) {
                    return Effects::none();
                }
                match state.scan_by.take() {
                    // A stick came while the camera read: the code goes into no form.
                    Some(Asker::Totp) if stick => Effects::none(),
                    Some(Asker::Totp) => scanned_setup(state, text, cx),
                    Some(Asker::Gpg | Asker::Contents | Asker::ContentsPart) | None => {
                        Effects::none()
                    }
                }
            }
            Msg::Cleared(gate) => match state.gates.answer(gate) {
                Some((Asker::Totp, inner)) => Vaults::update(
                    state,
                    Msg::Totp(faraday_totp::Msg::Revealed(
                        faraday_kernel::reveal::Answer::cleared(inner),
                    )),
                    cx,
                ),
                Some((Asker::Gpg, inner)) => Vaults::update(
                    state,
                    Msg::Gpg(faraday_gpg::Msg::Revealed(
                        faraday_kernel::reveal::Answer::cleared(inner),
                    )),
                    cx,
                ),
                Some((Asker::Contents | Asker::ContentsPart, inner)) => Vaults::update(
                    state,
                    Msg::Contents(faraday_vault_contents::Msg::Answered(
                        faraday_kernel::reveal::Answer::cleared(inner),
                    )),
                    cx,
                ),
                None => Effects::none(),
            },
            Msg::Pressed => pressed(state, cx),
            Msg::Free(free) => {
                crate::room::told(state, free);
                Effects::none()
            }
            Msg::CreateLeft => {
                let alone = core::mem::take(&mut state.alone);
                if let Some(told) = crate::flow_create::left(state) {
                    return told.then(ended()).out(Out::UnlockLeft);
                }
                Effects::none().then(ended()).out(Out::VaultsBack(alone))
            }
            Msg::List(m) => {
                // A form begun anew is not the one Vaults opened by itself.
                if matches!(
                    m,
                    faraday_vault_list::Msg::CreateThen(_)
                        | faraday_vault_list::Msg::CreateNamed(_)
                        | faraday_vault_list::Msg::Press(faraday_vault_list::Press::Create)
                ) {
                    state.alone = false;
                }
                route::<VaultList>(&mut state.list, m, cx).lift(Msg::List, list_out)
            }
            Msg::Dice(m) => route::<Randomness>(&mut state.dice, m, cx).lift(Msg::Dice, dice_out),
            Msg::SaveKey(key, fp) => save::key_shown(state, key, fp, cx),
            Msg::SaveWallet(wallet) => match save::one(state) {
                Some(v) => save::wallet(state, v, wallet, cx),
                None => Effects::none(),
            },
            Msg::PutKey(save) => save::key(state, &save, cx),
            Msg::PutWallet(v, wallet) => save::wallet(state, v, wallet, cx),
            Msg::Unlock(m) => {
                route::<VaultUnlock>(&mut state.unlock, m, cx).lift(Msg::Unlock, unlock_out)
            }
            Msg::UnlockAsked(ticket, file, name, passphrase) => {
                // A second ask replaces the first: the answer of the first is never sent.
                state.import_ask = Some((ticket, file));
                state.import_offers = None;
                let _ = state.import_live.begin();
                Vaults::update(
                    state,
                    Msg::Unlock(faraday_vault_unlock::Msg::Import(Box::new(
                        faraday_vault_unlock::Import {
                            open: faraday_vault_unlock::Open {
                                file,
                                name,
                                made: false,
                                parts: None,
                                waits: false,
                            },
                            passphrase,
                        },
                    ))),
                    cx,
                )
            }
            Msg::UnlockStopped(ticket) => match state.import_ask {
                Some((asked, file)) if asked == ticket && state.import_live.live() => {
                    state.import_ask = None;
                    state.import_offers = None;
                    state.import_live.forget();
                    Vaults::update(
                        state,
                        Msg::Unlock(faraday_vault_unlock::Msg::Stop(file)),
                        cx,
                    )
                }
                Some(_) | None => Effects::none(),
            },
            Msg::ImportNotOpened(file, why) => {
                match state.import_ask.filter(|_| state.import_live.live()) {
                    Some((ticket, asked)) if asked == file => {
                        state.import_ask = None;
                        state.import_live.forget();
                        Effects::none().out(Out::UnlockAnswered(ticket, why))
                    }
                    // Not the import's: the backup flow's ask of the file, if it is.
                    Some(_) | None => crate::flow_unlock::not_opened(state, file, why),
                }
            }
            Msg::Made(made) => {
                state.alone = false;
                match crate::flow_create::made(state, &made) {
                    Some(told) => {
                        let fx = made_vault(state, *made, cx);
                        // Its one unlock goes back to the flow's page, opened or left.
                        state.unlock_back = true;
                        told.and(fx)
                    }
                    None => made_vault(state, *made, cx),
                }
            }
            Msg::OpenFile(file, name) => open_file(state, file, name, cx),
            Msg::SetupCode(ticket, text, into) => {
                crate::setup::asked(state, ticket, text, into, cx)
            }
            Msg::FileAsked(file, name, ask) => file_asked(state, file, name, ask, cx),
            Msg::FileRead(file, name, done) => crate::add_file::read(state, file, name, done, cx),
            Msg::FileHashed(file, done) => {
                crate::files_kept::hashed(state, file, done, cx);
                Effects::none()
            }
            Msg::Contents(m) => {
                let seen = Seen::of(&m);
                // The form that Add an entry opened on the codes screen's behalf ends with its
                // Save or Cancel: the codes screen is shown again, as `main` left it behind the
                // form.
                let ends = state.open.from_codes
                    && matches!(
                        m,
                        faraday_vault_contents::Msg::Edited(..)
                            | faraday_vault_contents::Msg::Press(
                                faraday_vault_contents::Press::FormCancel
                            )
                            | faraday_vault_contents::Msg::Key(faraday_port::event::Key::Escape)
                    );
                state
                    .contents
                    .know(locked_vaults(state, cx), state.open.moved().to_vec());
                let fx = {
                    let reader = Reader {
                        open: &state.open,
                        current: state.contents.current(),
                        nonces: &state.nonces,
                        amounts: &state.amounts,
                    };
                    let cx = reading(cx, &reader);
                    route::<VaultContents>(&mut state.contents, m, &cx)
                        .lift(Msg::Contents, contents_out)
                };
                if ends && !state.contents.form_is_up() {
                    state.open.from_codes = false;
                    return fx.and(open_codes(state, cx));
                }
                fx.and(key_page(state, seen, cx))
            }
            Msg::Totp(m) => {
                let reader = Reader {
                    open: &state.open,
                    current: state.contents.current(),
                    nonces: &state.nonces,
                    amounts: &state.amounts,
                };
                let cx = reading(cx, &reader);
                route::<Totp>(&mut state.totp, m, &cx).lift(Msg::Totp, totp_out)
            }
            Msg::RestoreGpg => Vaults::update(state, Msg::Gpg(faraday_gpg::Msg::Sheet), cx),
            Msg::OpenGpg(id, record) => open_gpg(state, id, record, cx),
            Msg::Tool(tool) => open_tool(state, tool, cx),
            Msg::Codes => {
                // A form left up under the codes screen is no longer the codes screen's to end.
                state.open.from_codes = false;
                open_codes(state, cx)
            }
            Msg::OpenEntry(id, record) => open_entry(state, id, record, cx),
            Msg::AddEntry => add_entry(state, cx),
            Msg::Edit(id, edit) => edit_vault(state, id, *edit, cx),
            Msg::KeyFile(ticket, id, edit) => key_file(state, ticket, id, *edit, cx),
            Msg::Rekey(id, rekey) => crate::rekey::asked(state, id, *rekey, cx),
            Msg::KeysRead(vault, version, keys, wallet_keys) => {
                keys_read::answered(state, vault, version, keys, wallet_keys, cx)
            }
            Msg::KeyPending(id, file) => {
                key_pending(state, id, file);
                Effects::none()
            }
            Msg::Opened(opened) => kept(state, *opened, cx),
            Msg::OlderAnswered(open) => older_answered(state, open, cx),
            Msg::Removed => Effects::none(),
            Msg::KeyFileUsed(name) => {
                state.unlock.note_key_file(name);
                Effects::none()
            }
            // The seal works on the store, which only this composite holds `&mut`.
            Msg::Seal(m) => {
                if let faraday_vault_seal::Msg::Free(_, free) = &m {
                    crate::room::told(state, *free);
                }
                let fx = faraday_vault_seal::drive(&mut state.seal, &mut state.open.store, m, cx);
                record_seals(state);
                let gone = state.open.sync();
                let closed = state.seal.take_closed();
                let before = state.nonces.generation();
                history::closed(state);
                signed::closed(state);
                remember_short(state);
                settle_key_files(state, closed)
                    .and(fx.lift(Msg::Seal, seal_out))
                    .and(history::told(state, before))
                    .and(told_closed(state, gone, closed))
                    // The page never shows a vault the seal has closed: Back from the Unlock a new
                    // passphrase opens lands on the list, not on the vault sealed.
                    .and(forget_closed(state, cx))
                    .and(crate::rekey::settle(state, cx))
            }
            Msg::Gpg(m) => {
                let reader = Reader {
                    open: &state.open,
                    current: state.contents.current(),
                    nonces: &state.nonces,
                    amounts: &state.amounts,
                };
                let cx = reading(cx, &reader);
                route::<Gpg>(&mut state.gpg, m, &cx).lift(Msg::Gpg, gpg_out)
            }
        }
    }
}

fn noticed(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    {
        let unmarked = crate::pending::follow(state, notice, cx);
        // The pages are left: the camera ask of the GPG page ends, and its late answer is dropped.
        if matches!(notice, Notice::Left) {
            state.unlock_back = false;
            state.key_page = None;
            state.setup.drop_code();
            state.scan.forget();
            // A tile waiting for a vault to open is not wanted once the pages are left.
            state.tile = None;
        }
        let create = matches!(notice, Notice::Left)
            .then(|| crate::flow_create::left(state))
            .flatten()
            .unwrap_or_else(Effects::none);
        // The nonce history follows the setting as it is read at each change of the choices.
        let before = state.nonces.generation();
        if matches!(
            notice,
            Notice::Shared(faraday_kernel::shared::Changed::Settings(
                faraday_kernel::settings::Changed::Choices
            ))
        ) {
            history::follow_setting(state, cx.view.settings.nonce_history);
            signed::follow_setting(state, cx.view.settings.seal_amounts);
        }
        let setting = history::told(state, before);
        // The Lock sheet reads these, never works them out: read again once a vault changed.
        if !state.seal.sealing()
            && matches!(
                notice,
                Notice::Facts(faraday_kernel::FactsChanged::Time) | Notice::LockStopped
            )
        {
            state.open.warm(cx.compute);
        }
        // What the vaults hold of the session's keys and wallets, read again where either
        // changed, for the Lock card and the Power sheet to say what is kept.
        if !state.seal.sealing()
            && matches!(
                notice,
                Notice::Shared(_) | Notice::Facts(faraday_kernel::FactsChanged::Time)
            )
        {
            state.open.warm_kept(cx.compute, cx.view.session);
        }
        // The fingerprint each key record loads as, read in a job of this owner for each vault
        // whose version moved, never on this thread.
        if matches!(notice, Notice::LockStopped) {
            state.open.keys_stopped();
        }
        let read = if matches!(
            notice,
            Notice::Shared(_)
                | Notice::Facts(faraday_kernel::FactsChanged::Time)
                | Notice::LockStopped
        ) {
            keys_read::start(state, cx)
        } else {
            Effects::none()
        };
        // A lock that stopped after sealing and closing some vaults: the contents page no longer
        // lists them, so that it never shows a vault the store has closed (`main`'s `seal_close`).
        let closed = if matches!(notice, Notice::LockStopped) {
            forget_closed(state, cx)
        } else {
            Effects::none()
        };
        let list = VaultList::notice(&mut state.list, notice, cx).lift(Msg::List, list_out);
        // The roller's die lands as time goes on, never with a stick in. The page left keeps the
        // rolls with the form they are for (A13), so the entry hears of nothing else.
        let list = if matches!(notice, Notice::Facts(FactsChanged::Time))
            && !crate::stick::is_in(&cx.view)
        {
            list.and(Randomness::notice(&mut state.dice, notice, cx).lift(Msg::Dice, dice_out))
        } else {
            list
        };
        let unlock =
            VaultUnlock::notice(&mut state.unlock, notice, cx).lift(Msg::Unlock, unlock_out);
        let reader = Reader {
            open: &state.open,
            current: state.contents.current(),
            nonces: &state.nonces,
            amounts: &state.amounts,
        };
        let reading = reading(cx, &reader);
        // **Sign with {key}** gone to Set the time and back (F63): the contents keep their place
        // under the key's page, and the runtime's Hide after the leave takes what they show off
        // the screen.
        let contents = if matches!(notice, Notice::Left) && state.gpg.away_for_time() {
            Effects::none()
        } else {
            VaultContents::notice(&mut state.contents, notice, &reading)
                .lift(Msg::Contents, contents_out)
        };
        let codes = Totp::notice(&mut state.totp, notice, &reading).lift(Msg::Totp, totp_out);
        let keys = Gpg::notice(&mut state.gpg, notice, &reading).lift(Msg::Gpg, gpg_out);
        unmarked
            .and(create)
            .and(setting)
            .and(read)
            .and(closed)
            .and(list)
            .and(unlock)
            .and(contents)
            .and(codes)
            .and(keys)
    }
}

/// The context the composite's children update in: the same, with the open vaults read from
/// this composite's own state, which the runtime cannot lend while it holds it `&mut`.
pub(crate) fn reading<'a>(
    cx: &'a Ctx<'_>,
    vaults: &'a dyn faraday_kernel::vaults::Read,
) -> Ctx<'a> {
    let v = &cx.view;
    Ctx {
        view: View {
            session: v.session,
            vaults,
            settings: v.settings,
            facts: v.facts,
            mode: v.mode,
            clock: faraday_kernel::Clock {
                now_ms: v.clock.now_ms,
                unix_secs: v.clock.unix_secs,
                offset_secs: v.clock.offset_secs,
                set: v.clock.set,
                last_input_ms: v.clock.last_input_ms,
                prev_key_ms: v.clock.prev_key_ms,
            }
            .into(),
            running: v.running,
            started: v.started,
        },
        compute: cx.compute,
        // A child's press of a hold held to its end keeps its hold (`Ctx::hold`).
        hold: cx.hold,
    }
}

/// An edit of open vault `id` the contents page asked for: made on the store, counted as a change
/// of the vault only where it was made (a refused edit leaves the vault unchanged, so a lock does
/// not write it), and answered to the page. A change that cannot be sealed is named by the Lock
/// sheet on the next read.
pub(crate) fn edit_vault(
    state: &mut State,
    id: faraday_keys::vault::VaultId,
    edit: faraday_vault_contents::Edit,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let done = faraday_vault_contents::apply(
        &mut state.open.store,
        cx.compute,
        cx.view.mode.network,
        id,
        edit,
    );
    let moved_in = match &done {
        // The record was put into `to`, and the item left `id` only where the store took the
        // removal: each vault is counted as changed only where it was.
        Ok(faraday_vault_contents::EditDone::Moved { to, left }) => {
            state.open.edited(*to);
            if *left {
                state.open.edited(id);
                state.open.moved_add(id, *to);
                state.open.moved_key(*to);
            }
            left.then_some(*to)
        }
        Ok(_) => {
            state.open.edited(id);
            state.open.moved_keys_kept();
            None
        }
        Err(_) => None,
    };
    let told = moved_in.map_or_else(Effects::none, |v| crate::save::moved_in(state, v, cx));
    // What the Lock card and the Power sheet say of the vaults follows the edit at once, not at
    // the next wall second: a record deleted or moved out is no longer kept there.
    if !state.seal.sealing() {
        state.open.warm(cx.compute);
        state.open.warm_kept(cx.compute, cx.view.session);
    }
    let read = keys_read::start(state, cx);
    told.and(read).and(Vaults::update(
        state,
        Msg::Contents(faraday_vault_contents::Msg::Edited(id, done)),
        cx,
    ))
}

/// An edit of open vault `id`'s key file the contents page asked for: made on the store (which
/// counts it itself, `OpenVaults::rekeyed`), and answered to the page. A key file made or chosen
/// before is let go: a made key's `.keyx` leaves the Outbox, a chosen file stays in Files.
fn key_file(
    state: &mut State,
    ticket: u32,
    id: faraday_keys::vault::VaultId,
    edit: faraday_vault_contents::KeyEdit,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    use faraday_vault_contents::{KeyApplied, KeyEdit};
    let chosen = match &edit {
        KeyEdit::Choose { file, .. } => Some(*file),
        _ => None,
    };
    let done = faraday_vault_contents::apply_key_file(&mut state.open.store, id, edit);
    let mut fx = Effects::none();
    let open = state
        .open
        .each()
        .iter()
        .find(|o| o.id == id)
        .map(|o| (o.vault_id, o.file.clone()));
    if let (Some((vault_id, vault_file)), Ok(applied)) = (open, &done) {
        // The key file the vault had pending is replaced, or taken back.
        let (gone, kept): (Vec<_>, Vec<_>) = core::mem::take(&mut state.open.key_files)
            .into_iter()
            .partition(|k| k.vault_id == vault_id);
        state.open.key_files = kept;
        for old in gone.into_iter().filter(|k| k.made) {
            fx = fx.change(
                faraday_kernel::session::RemoveFile(old.file),
                false,
                |_, _| Msg::Removed,
            );
        }
        if let (KeyApplied::Chosen(_), Some(file)) = (applied, chosen) {
            state.open.key_files.push(crate::state::KeyPend {
                vault_id,
                vault_file,
                file,
                made: false,
            });
        }
    }
    fx.and(Vaults::update(
        state,
        Msg::Contents(faraday_vault_contents::Msg::KeyApplied(ticket, done)),
        cx,
    ))
}

/// The `.keyx` of vault `id`'s made key is in the Outbox as `file`.
fn key_pending(state: &mut State, id: faraday_keys::vault::VaultId, file: faraday_kernel::FileId) {
    let Some(o) = state.open.each().iter().find(|o| o.id == id) else {
        return;
    };
    let entry = crate::state::KeyPend {
        vault_id: o.vault_id,
        vault_file: o.file.clone(),
        file,
        made: true,
    };
    state.open.key_files.push(entry);
}

/// A made key whose `.keyx` was taken out of the Outbox is taken back before a seal, so that the
/// next seal writes the vault's own components and not a key with no document (`main`'s
/// `outbox_removed`). One gone from the Outbox was deleted and never written to a stick: nothing
/// is written to a stick while a vault is open (`Facts::clean`).
pub(crate) fn take_back_lost_keys(state: &mut State, cx: &Ctx<'_>) {
    let outbox: Vec<_> = cx.view.session.outbox().iter().map(|f| f.id).collect();
    let (lost, kept): (Vec<_>, Vec<_>) = core::mem::take(&mut state.open.key_files)
        .into_iter()
        .partition(|k| k.made && !outbox.contains(&k.file));
    state.open.key_files = kept;
    for k in lost {
        if let Some(id) = state
            .open
            .each()
            .iter()
            .find(|o| o.vault_id == k.vault_id)
            .map(|o| o.id)
        {
            state.open.store.unmake_key_file(id);
        }
    }
}

/// Each vault a seal wrote is a copy of itself seen, descending from the file it was opened from
/// or last sealed into (`main`'s `seals_sealed`): recorded before the vault leaves the list, so a
/// copy of it from Files is this session's (public facts: a SHA-256 of a vault file).
fn record_seals(state: &mut State) {
    use faraday_vault_seal::How;
    crate::seals::count_lines(state);
    let from = state.open.seals_read.min(state.seal.outcomes().len());
    let sealed: Vec<(Option<VaultId>, [u8; 32], u64)> = state.seal.outcomes()[from..]
        .iter()
        .filter_map(|o| match o.how {
            How::Sealed { digest, count, .. } => Some((o.id, digest, count)),
            How::Closed | How::Lost(_) | How::Kept(_) => None,
        })
        .collect();
    state.open.seals_read = state.seal.outcomes().len();
    for (id, digest, count) in sealed {
        let Some(o) = state.open.each.iter_mut().find(|o| Some(o.id) == id) else {
            continue;
        };
        let (vault, parent) = (o.vault_id, o.digest.replace(digest));
        state.summaries.sealed(&vault, parent, digest, count);
        state.pending_marks.sealed(id, digest);
        if let Some(id) = id {
            crate::contents::remember(state, id);
        }
    }
}

/// What the owner settles once a `Close` has met its vaults, the seal's own effects `fx` among it.
fn close_met(
    state: &mut State,
    fx: Effects<faraday_vault_seal::Msg, faraday_vault_seal::Out>,
) -> Effects<Msg, Out> {
    record_seals(state);
    let gone = state.open.sync();
    let closed = state.seal.take_closed();
    let before = state.nonces.generation();
    history::closed(state);
    signed::closed(state);
    remember_short(state);
    // A lock that stops reads the vaults again against the memory free then.
    state.open.unread();
    settle_key_files(state, closed)
        .and(fx.lift(Msg::Seal, seal_out))
        .and(history::told(state, before))
        .and(told_closed(state, gone, closed))
}

/// The key files of vaults the lock has met: a vault that is closed was sealed (its seal wrote the
/// key, so a made key's `.keyx` stays and a chosen file leaves Files) or let go unsealed (a made
/// key's `.keyx` leaves the Outbox and a chosen file stays in Files), as the seal's outcome says
/// (`main`'s `drop_gone` and `sealed`). A vault still open keeps its entries.
fn settle_key_files(state: &mut State, closed: bool) -> Effects<Msg, Out> {
    use faraday_vault_seal::How;
    let outcomes = state.seal.outcomes();
    let gone = state.open.settle_keys(closed, |file| {
        outcomes.iter().any(|o| {
            matches!(o.how, How::Sealed { .. }) && crate::state::written_as(file, o.name.as_str())
        })
    });
    gone.into_iter().fold(Effects::none(), |fx, file| {
        fx.change(faraday_kernel::session::RemoveFile(file), false, |_, _| {
            Msg::Removed
        })
    })
}

/// A vault a person's lock stopped at for want of memory is remembered with what it needs.
pub(crate) fn remember_short(state: &mut State) {
    if let Some((id, mib)) = state.seal.take_short() {
        state.open.ran_short(id, mib);
    }
}

/// The locked vaults this session knows, as the contents page lists them for Copy to: each with the
/// vault file in Files that unlocks it, if one is at hand: a file whose SHA-256 is a copy of that
/// vault seen since power-on, whatever its name (`main`'s `summary_of_file`). A file of the vault's
/// name with other bytes may be another vault and is not offered as this one.
pub(crate) fn locked_vaults(state: &State, cx: &Ctx<'_>) -> Vec<faraday_vault_contents::Locked> {
    let session = cx.view.session;
    state
        .summaries
        .all()
        .iter()
        .filter(|s| !state.open.each().iter().any(|o| o.vault_id == s.id))
        .map(|s| {
            let file = session
                .outbox()
                .iter()
                .chain(session.inbox())
                .filter(|f| f.kind == faraday_kernel::session::FileKind::Vault)
                .find(|f| {
                    state
                        .file_shas
                        .of(f.id)
                        .is_some_and(|sha| s.copies.contains(&sha))
                })
                .map(|f| (f.id, f.name.clone()));
            faraday_vault_contents::Locked {
                id: s.id,
                name: if s.name.is_empty() {
                    s.file.clone()
                } else {
                    s.name.clone()
                },
                file,
            }
        })
        .collect()
}

/// The contents page drops each vault it lists that the store no longer holds.
pub(crate) fn forget_closed(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let gone: Vec<_> = state
        .contents
        .listed()
        .into_iter()
        .filter(|id| !state.open.each().iter().any(|o| o.id == *id))
        .collect();
    gone.into_iter().fold(Effects::none(), |fx, id| {
        let fx = fx.and(Vaults::update(
            state,
            Msg::Contents(faraday_vault_contents::Msg::Closed(id)),
            cx,
        ));
        fx.and(Vaults::update(
            state,
            Msg::Totp(faraday_totp::Msg::Closed(id)),
            cx,
        ))
    })
}

/// The change given, answered once. The runtime's Close at a lock seals every changed open vault
/// one at a time and is answered when the last is met (05 §7.2 step 3); it is answered at once
/// where nothing is open or changed. A record put in goes nowhere until the vault's contents are
/// built.
fn given(state: &mut State, id: ChangeId, change: AnyChange, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match change {
        // Given again while the first waits: the seal running never returned.
        AnyChange::Vaults(Change::Close(_)) if faraday_vault_seal::awaits_close(&state.seal) => {
            state.open.seals_read = 0;
            let fx = faraday_vault_seal::give_up(&mut state.seal, id);
            close_met(state, fx)
        }
        AnyChange::Vaults(Change::Close(close)) => {
            // A copy held at Open this copy? is closed unread before anything is sealed.
            let held = older_at_lock(state, cx);
            take_back_lost_keys(state, cx);
            // What waits in the nonce history goes into every writable vault before the seal
            // targets are built; a vault that gained a record is sealed as any changed one.
            if close.seal {
                history::seal(state, cx.compute);
                signed::seal(state, cx.compute);
            }
            for vault in state.open.store.ids().collect::<Vec<_>>() {
                crate::pending::before_seal(state, vault, cx);
            }
            // The seals wait for randomness: every changed vault may be let go where its seal
            // cannot be made (`main`'s `seal_waits`).
            let waits = {
                let need = state.open.answers();
                need > 0
                    && (!cx.view.session.seeded()
                        || cx.view.session.answers()
                            < need.min(faraday_kernel::session::ANSWER_POOL))
            };
            // An original is sealed after the target its item was moved to.
            let order = state
                .open
                .moved_order(state.open.each().iter().map(|o| o.id).collect());
            let targets = order
                .iter()
                .filter_map(|id| state.open.each().iter().find(|o| o.id == *id))
                .map(|o| faraday_vault_seal::Target {
                    id: o.id,
                    name: o.file.clone(),
                    edits: o.changes,
                    named: !close.seal && (waits || state.open.named(o.id)),
                    waits_for: state.open.waits_for(o.id),
                })
                .collect();
            let known = crate::seals::known(state, cx.compute);
            state.seal.know(known);
            // The seal starts its outcomes again: each is read once.
            state.open.seals_read = 0;
            let fx = faraday_vault_seal::lock(
                &mut state.seal,
                &mut state.open.store,
                targets,
                close.seal,
                close.idle,
                id,
                cx,
            );
            close_met(state, fx).and(held)
        }
        // A record put in a feature's Save: written into the vault named, else the current one,
        // and answered with what `main`'s `vault_put_in` refused it for (03 §7.3).
        AnyChange::Vaults(Change::Put(put)) => {
            let written = put_record(state, put, cx);
            let answer = written.as_ref().map(|_| ()).map_err(|why| *why);
            Effects::none()
                .done(id, Done::Vaults(vaults::Done::Put(answer)))
                .and(put_told(state, written.ok(), cx))
        }
        // Back up's Save into: the plan's seeds, wallet and plan into one open vault.
        AnyChange::Vaults(Change::BackupSave(save)) => {
            let (answer, told) = crate::backup_save::save(state, *save, cx);
            Effects::none()
                .done(id, Done::Vaults(vaults::Done::BackupSave(answer)))
                .and(told)
        }
        // Back up's Lock and write: whether every vault of the plan holds what the plan puts in it.
        AnyChange::Vaults(Change::BackupLock(ask)) => {
            let answer = crate::backup_save::lock(state, *ask, cx);
            Effects::none().done(id, Done::Vaults(vaults::Done::BackupLock(answer)))
        }
        // A backup flow's Unlock {vault}: the file named unlocked, answered when it ends.
        AnyChange::Vaults(Change::FlowUnlock(ask)) => crate::flow_unlock::asked(state, id, ask, cx),
        AnyChange::Vaults(Change::FlowCreate(ask)) => crate::flow_create::asked(state, id, ask, cx),
        // A backup flow's Make: the key made, into every vault given or into none.
        AnyChange::Vaults(Change::PutEvery(every)) => {
            let (answer, told) = crate::put_every::put_every(state, every, cx);
            Effects::none()
                .done(id, Done::Vaults(vaults::Done::PutEvery(answer)))
                .and(told)
        }
        // A wallet's Copy the key: what each vault added after the lock takes, or nothing at all.
        AnyChange::Vaults(Change::WalletCopy(ask)) => {
            let (answer, told) = crate::wallet_copy::copy(state, &ask, cx);
            Effects::none()
                .done(id, Done::Vaults(vaults::Done::WalletCopy(answer)))
                .and(told)
        }
        // The vaults a backup's plan let go of after its key was made.
        AnyChange::Vaults(Change::LetGo(ask)) => {
            let fx = crate::let_go::let_go(state, ask, cx);
            Effects::none()
                .done(id, Done::Vaults(vaults::Done::LetGo(())))
                .and(fx)
        }
        // A plan saved, forgotten or noted, written by the seal's own functions on the store.
        AnyChange::Vaults(Change::Plan(plan)) => {
            let result = plan_change(state, *plan.0, cx);
            let told = match result {
                Ok(first) => put_told(state, first, cx),
                Err(_) => Effects::none(),
            };
            let result = result.map(|_| ());
            Effects::none()
                .done(id, Done::Vaults(vaults::Done::Plan(result)))
                .and(told)
        }
        // The nonce check's signatures noted (03 §7.5), answered `()` in every case.
        AnyChange::Vaults(Change::NoteNonces(note)) => {
            let before = state.nonces.generation();
            history::note(state, note.tx, &note.entries);
            Effects::none()
                .done(id, Done::Vaults(vaults::Done::NoteNonces(())))
                .and(history::told(state, before))
        }
        // A vault file's bytes on a stick, written or read by the stick visit: answered `()` in
        // every case, and read into each open vault's standing at the end of this update.
        AnyChange::Vaults(Change::OnStick(on)) => {
            state.on_stick.note(&on);
            Effects::none().done(id, Done::Vaults(vaults::Done::OnStick(())))
        }
        // A signed transaction's amounts noted (03 §7.7), answered `()` in every case.
        AnyChange::Vaults(Change::NoteAmounts(note)) => {
            signed::note(state, note.tx, &note.amounts);
            Effects::none().done(id, Done::Vaults(vaults::Done::NoteAmounts(())))
        }
        // A silent payments wallet's label count raised in every vault holding it (03 §7.6).
        AnyChange::Vaults(Change::RaiseLabels(raise)) => {
            let (answer, raised) = labels::raise(state, &raise, cx.compute);
            let mut fx = Effects::none().done(id, Done::Vaults(vaults::Done::RaiseLabels(answer)));
            for v in raised {
                state.open.edited(v);
                fx = fx.out(Out::Shared(faraday_kernel::shared::Changed::Vaults(
                    vaults::Changed::Edited(v),
                )));
            }
            fx
        }
        // A GPG key's record edited in an open vault (03 §7), as `main` edited it.
        AnyChange::Vaults(Change::GpgEdit(edit)) => {
            let (answer, wrote) = gpg::edit(state, &edit, cx.compute);
            let mut fx = Effects::none().done(id, Done::Vaults(vaults::Done::GpgEdit(answer)));
            if wrote {
                state.open.edited(edit.vault);
                fx = fx.out(Out::Shared(faraday_kernel::shared::Changed::Vaults(
                    vaults::Changed::Edited(edit.vault),
                )));
            }
            fx
        }
        // A register sheet's ticks kept in every vault holding the wallet (03 §7), answered
        // without a word to the person, as `main` did.
        AnyChange::Vaults(Change::KeepTicks(keep)) => {
            let (answer, written) = ticks::keep(state, &keep, cx.compute);
            let mut fx = Effects::none().done(id, Done::Vaults(vaults::Done::KeepTicks(answer)));
            for v in written {
                state.open.edited(v);
                fx = fx.out(Out::Shared(faraday_kernel::shared::Changed::Vaults(
                    vaults::Changed::Edited(v),
                )));
            }
            fx
        }
        // A key's tick set or cleared by hand on a wallet's card, in every vault holding the
        // wallet (`main`'s `vault_toggle_tick`), answered without a word to the person.
        AnyChange::Vaults(Change::SetTick(tick)) => {
            let (answer, written) = crate::hand_tick::set(state, &tick, cx.compute);
            let mut fx = Effects::none().done(id, Done::Vaults(vaults::Done::SetTick(answer)));
            for v in written {
                state.open.edited(v);
                fx = fx.out(Out::Shared(faraday_kernel::shared::Changed::Vaults(
                    vaults::Changed::Edited(v),
                )));
            }
            fx
        }
        // Another owner's change is not this one's to answer.
        AnyChange::Session(_) | AnyChange::Settings(_) => Effects::none(),
    }
}

/// One vault sealed alone and closed, the rest left open: a rekey's or a flow's (VAULT §5), never
/// the vault card's, whose Lock is the app's Lock and seals every open vault. What waits in the
/// nonce history is written into the vault first, as at every seal (`None` while a seal is under
/// way, or when `id` is not open), and a made key whose `.keyx` was deleted is taken back, as at
/// every seal. `None` too for a vault an item moved out of waits elsewhere unsealed
/// (`Open::lock_first`, which names that vault). The seal's own messages come back as `Msg::Seal`.
pub fn lock_one(state: &mut State, id: VaultId, cx: &Ctx<'_>) -> Option<Effects<Msg, Out>> {
    state.open.each().iter().find(|o| o.id == id)?;
    if state.open.lock_first(id).is_some() {
        return None;
    }
    take_back_lost_keys(state, cx);
    history::seal_one(state, cx.compute, id);
    signed::seal_one(state, cx.compute, id);
    crate::pending::before_seal(state, id, cx);
    let o = state.open.each().iter().find(|o| o.id == id)?;
    let target = faraday_vault_seal::Target {
        id,
        name: o.file.clone(),
        edits: o.changes,
        named: false,
        waits_for: state.open.waits_for(id),
    };
    let known = crate::seals::known(state, cx.compute);
    state.seal.know(known);
    state.open.seals_read = 0;
    let fx = faraday_vault_seal::lock_one(&mut state.seal, &mut state.open.store, target, cx)?;
    // A vault with nothing to write is closed inside the call: the owner is put in step as at a
    // `Msg::Seal`, so it leaves the list and the history and nothing waits with no vault open.
    record_seals(state);
    let gone = state.open.sync();
    let closed = state.seal.take_closed();
    let before = state.nonces.generation();
    history::closed(state);
    signed::closed(state);
    remember_short(state);
    Some(
        settle_key_files(state, closed)
            .and(fx.lift(Msg::Seal, seal_out))
            .and(history::told(state, before))
            .and(told_closed(state, gone, closed)),
    )
}

/// `Changed::Closed` for each vault a seal let go and, where the lock's `Close` was answered as
/// closed (`closed`), each vault still open, which the lock lets go unsealed (03 §7).
pub(crate) fn told_closed(
    state: &State,
    mut gone: Vec<VaultId>,
    closed: bool,
) -> Effects<Msg, Out> {
    if closed {
        gone.extend(state.open.each().iter().map(|o| o.id));
    }
    gone.into_iter().fold(Effects::none(), |fx, v| {
        fx.out(Out::Shared(faraday_kernel::shared::Changed::Vaults(
            vaults::Changed::Closed(v),
        )))
    })
}

/// As every other write, after a record was put in vault `v`: the watchers hear of the vault
/// edited (a silent payments label raise waiting on it is sent again), and the Lock card follows
/// at once. Nothing where nothing was written.
pub(crate) fn put_told(state: &mut State, v: Option<VaultId>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(v) = v else {
        return Effects::none();
    };
    let mut fx = Effects::none().out(Out::Shared(faraday_kernel::shared::Changed::Vaults(
        vaults::Changed::Edited(v),
    )));
    if !state.seal.sealing() {
        state.open.warm(cx.compute);
        state.open.warm_kept(cx.compute, cx.view.session);
        fx = fx.and(keys_read::start(state, cx));
    }
    fx
}

/// A feature's record written into open vault `put.vault`, else the current one (the first open
/// where none is current), counted as a change of the vault only where it was written. The
/// record is the caller's own and moves into the store; nothing is kept here.
fn put_record(
    state: &mut State,
    put: vaults::Put,
    cx: &Ctx<'_>,
) -> Result<VaultId, vaults::PutRefusal> {
    let staged = faraday_keys::vault::Staged::Made(put.record);
    put_staged(state, put.vault, staged, put.also, cx)
}

/// Open vault `vault`, else the current one, else the first open; `None` where it is not open
/// or none is.
pub(crate) fn target(state: &State, vault: Option<VaultId>) -> Option<VaultId> {
    let ids: Vec<_> = state.open.store.ids().collect();
    match vault {
        Some(v) => ids.contains(&v).then_some(v),
        None => state
            .contents
            .current()
            .filter(|v| ids.contains(v))
            .or_else(|| ids.first().copied()),
    }
}

/// A record put in open vault `vault`, else the current one, with every check of a put: the vault
/// is open, not sealing, asked first for a share of a set it holds (unless `also`), and has room.
pub(crate) fn put_staged(
    state: &mut State,
    vault: Option<VaultId>,
    staged: faraday_keys::vault::Staged,
    also: bool,
    cx: &Ctx<'_>,
) -> Result<VaultId, vaults::PutRefusal> {
    use faraday_vault_contents::Edit;
    use vaults::PutRefusal;
    let Some(v) = target(state, vault) else {
        return Err(PutRefusal::NoVault);
    };
    // A lock under way takes every open vault with it, one nobody changed too: what is written
    // now would be answered saved and wiped unsealed. The seal's own run refuses it as a vault
    // that is sealing.
    if state.seal.sealing() {
        return Err(PutRefusal::Unwritable);
    }
    // A share of a set the vault already holds a share of is the person's to say yes to (`main`'s
    // `vault_push_in`): nothing is written; the caller asks and sends it again with `also`.
    if !also && state.open.store.relates(v, &staged) {
        return Err(PutRefusal::AsksFirst);
    }
    match faraday_vault_contents::apply(
        &mut state.open.store,
        cx.compute,
        cx.view.mode.network,
        v,
        Edit::Copy(staged),
    ) {
        Ok(_) => {
            state.open.edited(v);
            Ok(v)
        }
        Err(why) => Err(put_refusal(state, v, why)),
    }
}

/// What a put says of a copy the contents edit refused into vault `v`: the one mapping of an
/// edit's refusal to a put's, which a backup flow's key written into every vault shares
/// (`put_every.rs`: a vault that holds the key already is refused as the edit refuses it).
pub(crate) fn put_refusal(
    state: &State,
    v: VaultId,
    why: faraday_vault_contents::EditRefused,
) -> vaults::PutRefusal {
    use faraday_vault_contents::EditRefused;
    use vaults::PutRefusal;
    match why {
        EditRefused::Full => PutRefusal::NoRoom,
        EditRefused::Holds => PutRefusal::Holds,
        EditRefused::Short(n) => PutRefusal::Short(vaults::short_need_mib(&state.open.store, v, n)),
        // A vault that is read-only or sealing, or a record the seal refuses; the rest are
        // refusals of other edits, which a copy never meets.
        EditRefused::Locked
        | EditRefused::Unwritable
        | EditRefused::NoRecord
        | EditRefused::Kind
        | EditRefused::NoteEmpty
        | EditRefused::EntryNeedsTitle
        | EditRefused::NotATotpKey
        | EditRefused::Changed
        | EditRefused::LoadsWithWallet
        | EditRefused::NotLoadable
        | EditRefused::TrimRefused => PutRefusal::Unwritable,
    }
}

/// Why open vault `v` does not take a plan, as the asker is told.
fn plan_refusal(
    state: &State,
    v: VaultId,
    e: faraday_vault_seal::plan::NotSaved,
) -> vaults::PlanRefusal {
    use faraday_vault_seal::plan::NotSaved;
    use vaults::PlanRefusal;
    match e {
        NotSaved::OtherOrder => PlanRefusal::OtherOrder,
        NotSaved::NoRoom => PlanRefusal::NoRoom,
        NotSaved::Short(len) => PlanRefusal::Short {
            need: vaults::short_need_mib(&state.open.store, v, len),
            free: state.told.free(),
        },
        NotSaved::Locked => PlanRefusal::Unwritable,
        NotSaved::NoPlan => PlanRefusal::NoVault,
    }
}

/// A plan change made on the store. Every vault it would write is checked first (open, writable,
/// not keeping the plan for the other key order, room for the record): one refusal writes
/// nothing anywhere (`main`'s `plan_save_with`). The first vault it changed, if any.
fn plan_change(
    state: &mut State,
    change: vaults::PlanChange,
    cx: &Ctx<'_>,
) -> Result<Option<VaultId>, vaults::PlanRefusal> {
    use faraday_vault_seal::plan;
    use vaults::{PlanChange, PlanRefusal};
    let c = cx.compute;
    let ids: Vec<_> = state.open.store.ids().collect();
    let keeps = |state: &State, w: &faraday_bip::policy::WalletPolicy| -> Vec<_> {
        ids.iter()
            .copied()
            .filter(|&v| !plan::ours(&state.open.store, c, v, w).is_empty())
            .collect()
    };
    match change {
        PlanChange::Save(save) => save_plan(state, &save, &ids, &keeps(state, &save.policy), cx),
        PlanChange::Notes(n) => {
            let mut targets = keeps(state, &n.policy);
            if targets.is_empty() {
                // The plan the chart shows is saved with the note into the current vault.
                let Some(mut save) = n.plan else {
                    return Err(PlanRefusal::NoVault);
                };
                save.notes = Some(plan::notes_of(&n.edit));
                return save_plan(state, &save, &ids, &[], cx);
            }
            // A date is kept only in a current copy of a vault (`main`'s `chart_copy_not_current`).
            if matches!(
                n.edit,
                vaults::NoteEdit::Check { .. }
                    | vaults::NoteEdit::KeyChecked(..)
                    | vaults::NoteEdit::Moved(_)
            ) {
                targets.retain(|&v| state.open.warned(v).is_none());
                if targets.is_empty() {
                    return Err(PlanRefusal::NotCurrent);
                }
            }
            let mut made = Vec::new();
            for v in targets {
                match plan::prepare_notes(&state.open.store, c, v, &n.policy, &n.edit) {
                    Ok(Some(p)) => made.push((v, p)),
                    Ok(None) => {}
                    Err(e) => return Err(plan_refusal(state, v, e)),
                }
            }
            let mut first = None;
            for (v, p) in made {
                if plan::write(&mut state.open.store, v, p).is_ok() {
                    state.open.edited(v);
                    first = first.or(Some(v));
                }
            }
            Ok(first)
        }
    }
}

/// The plan saved into the vault that keeps it (`keepers`), else the current one, and into the
/// flow's other vaults; the vaults the answers leave out lose theirs. `main`'s `plan_save_vaults`
/// and `plan_left_out`: outside a flow nothing is left out, so nothing is deleted. The first vault
/// it changed, none where each kept that plan already: who reads the vaults' plans is told of that
/// one and reads them all.
pub(crate) fn save_plan(
    state: &mut State,
    save: &vaults::PlanSave,
    ids: &[faraday_keys::vault::VaultId],
    keepers: &[faraday_keys::vault::VaultId],
    cx: &Ctx<'_>,
) -> Result<Option<VaultId>, vaults::PlanRefusal> {
    use faraday_vault_seal::plan::{self, NotSaved, PlanSource};
    use vaults::PlanRefusal;
    let c = cx.compute;
    if ids
        .iter()
        .any(|&v| plan::refused(&state.open.store, c, v, &save.policy))
    {
        return Err(PlanRefusal::OtherOrder);
    }
    let mut targets = keepers.to_vec();
    if targets.is_empty() {
        let current = state.contents.current().filter(|v| ids.contains(v));
        targets.extend(current.or_else(|| ids.first().copied()));
    }
    for &v in &save.flow {
        if ids.contains(&v) && !targets.contains(&v) {
            targets.push(v);
        }
    }
    targets.retain(|v| !save.left_out.contains(v));
    if targets.is_empty() {
        if ids.is_empty() {
            return Err(PlanRefusal::NoVault);
        }
        // Every vault is left out: a plan the answers keep in some vault is not written yet, and
        // the vaults left out keep theirs until it is.
        let any = save
            .answers
            .vaults_made(&save.shape)
            .iter()
            .any(|&v| save.answers.keeps_plan(v));
        if any {
            return Ok(None);
        }
    }
    let mut made = Vec::new();
    // Each plan records the counts of the wallet's other vaults (VAULT §11).
    let seen = crate::seals::known(state, c);
    for &v in &targets {
        #[rustfmt::skip]
        let extras: Vec<String> = plan::extras_of( // public text: places' labels
            &state.open.store,
            c,
            v,
            &save.policy,
            &save.shape,
            &save.answers,
        )
        .iter()
        .map(|t| String::from(&**t)) // public text: vault and place names
        .collect();
        let src = PlanSource {
            wallet_text: &save.wallet_text,
            policy: &save.policy,
            held: save.held.clone(),
            shape: save.shape.clone(),
            medium: &save.medium,
            answers: &save.answers,
            names: &save.names,
            extras: &extras,
            notes: save.notes.as_deref(),
            edits: &save.edits,
            replaced: &save.replaced,
            seen: &seen,
        };
        match plan::prepare(&state.open.store, c, v, &src) {
            Ok(Some(p)) => made.push((v, p)),
            Ok(None) => {}
            Err(NotSaved::NoPlan) => {}
            Err(e) => return Err(plan_refusal(state, v, e)),
        }
    }
    let mut first = None;
    for &v in &save.left_out {
        if ids.contains(&v) && plan::forget(&mut state.open.store, c, v, &save.policy) {
            state.open.edited(v);
            first = first.or(Some(v));
        }
    }
    for (v, p) in made {
        if plan::write(&mut state.open.store, v, p).is_ok() {
            state.open.edited(v);
            first = first.or(Some(v));
        }
    }
    Ok(first)
}

impl Owner for Vaults {
    fn given(id: ChangeId, change: AnyChange) -> Msg {
        Msg::Given(id, change)
    }
}

/// The seal tells its parent nothing: it answers the runtime's Close itself.
fn seal_out(out: faraday_vault_seal::Out) -> Route<Msg, Out> {
    match out {}
}

/// Vaults was pressed on another page (`main`'s `vaults_pressed_from`): with no vault file in
/// Files, no vault open, no samples on offer and nothing else on the page, its one choice is taken
/// and Make a new vault opens.
fn pressed(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let session = &cx.view.session;
    let mut files = session.outbox().iter().chain(session.inbox());
    if Up::of(state) != Up::List
        || cx.view.mode.practice
        || !state.open.each().is_empty()
        || files.any(|f| f.kind == faraday_kernel::session::FileKind::Vault)
    {
        return Effects::none();
    }
    let fx = Vaults::update(
        state,
        Msg::List(faraday_vault_list::Press::Create.into()),
        cx,
    );
    state.alone = state.list.inner().creating();
    fx
}

/// What the list tells its parent: a made vault is unlocked once with its passphrase (F301), a
/// vault file of the list is opened; Create left ends an item's wait.
pub(crate) fn list_out(out: faraday_vault_list::Out) -> Route<Msg, Out> {
    match out {
        faraday_vault_list::Out::Made(made) => Route::To(Msg::Made(made)),
        faraday_vault_list::Out::Open(file, name) => Route::To(Msg::OpenFile(file, name)),
        // The wait of an item for a vault made ends with Create.
        faraday_vault_list::Out::KeyFileUsed(name) => Route::To(Msg::KeyFileUsed(name)),
        faraday_vault_list::Out::Left => Route::To(Msg::CreateLeft),
        // The dice entry is the randomness feature's, hosted here (`main`'s `vault/dice.rs`).
        faraday_vault_list::Out::Dice(i) => {
            Route::To(Msg::Dice(faraday_randomness::Press::DiceOpen(i).into()))
        }
        faraday_vault_list::Out::Pad(pad) => {
            Route::To(Msg::Dice(faraday_randomness::Press::Dice(pad).into()))
        }
        faraday_vault_list::Out::SaveKey(key, fp) => Route::To(Msg::SaveKey(key, fp)),
        faraday_vault_list::Out::SaveWallet(wallet) => Route::To(Msg::SaveWallet(wallet)),
    }
}

/// What the dice entry tells its host: Use's words go into the passphrase it was opened for.
/// Add randomness's page, which takes the camera, is not shown here.
pub(crate) fn dice_out(out: faraday_randomness::Out) -> Route<Msg, Out> {
    match out {
        faraday_randomness::Out::Used {
            tag, phrase, bits, ..
        } => Route::To(Msg::List(faraday_vault_list::Msg::Flow(FlowMsg::Own(
            faraday_vault_list::Own::Used(tag, phrase, bits),
        )))),
        // The area holds no camera for it: one it asked for is told to be off.
        faraday_randomness::Out::Camera(_) => Route::To(Msg::Dice(faraday_randomness::Msg::Taken)),
        // quiet: the entry alone is drawn here, never the page's camera, so none is asked for and
        // none answers; and this owner does not know who holds the camera.
        faraday_randomness::Out::Late => Route::Drop,
        // quiet: Back of Add randomness's own page, which no vault page draws.
        faraday_randomness::Out::Left => Route::Drop,
    }
}

/// Whether the page's keys go to the dice entry on Make a new vault's card: to its number of
/// rolls. Its boxes take their keys by their own route; these are the ones no box took.
pub fn dice_typed(state: &State) -> bool {
    state.list.inner().rolling().is_some_and(|r| r.focused) && state.dice.count_typed()
}

/// What Unlock tells its parent: a vault opened is kept; Unlock left ends an item's wait.
pub(crate) fn unlock_out(out: faraday_vault_unlock::Out) -> Route<Msg, Out> {
    match out {
        faraday_vault_unlock::Out::Opened(opened) => Route::To(Msg::Opened(opened)),
        // The wait of an item for the vault unlocked ends with Unlock.
        faraday_vault_unlock::Out::Left => Route::To(ended()),
        // An unlock the boot import asked for ended with the vault locked: the import is told.
        faraday_vault_unlock::Out::NotOpened(file, why) => {
            Route::To(Msg::ImportNotOpened(file, why))
        }
        faraday_vault_unlock::Out::Older(open) => Route::To(Msg::OlderAnswered(open)),
    }
}

/// The contents page told that the Unlock or Create an item waited at ended with no vault.
fn ended() -> Msg {
    Msg::Contents(faraday_vault_contents::Msg::Ended)
}

/// A vault the list made: remembered by its file's SHA-256, which links the file to the vault
/// (`stretch.rs:600-640`), and handed to Unlock with the key file's key it was made with, to be
/// unlocked once with its passphrase (F301).
fn made_vault(
    state: &mut State,
    made: faraday_vault_list::Made,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let made_id = hex_id(&made.id);
    state.summaries.merge(Summary {
        file: made.name.clone(),
        id: made_id,
        name: made.name.clone(),
        entries: 0,
        copies: vec![made.sha],
        parents: Vec::new(),
        seen: None,
        wallets: Vec::new(),
        contents: Default::default(),
        contents_file: None,
    });
    let open = faraday_vault_unlock::Open {
        file: made.file,
        name: made.name,
        made: true,
        parts: made.parts,
        waits: faraday_vault_contents::item_waits(&state.contents),
    };
    // An item waiting for a new vault learns which vault it is.
    let told = Vaults::update(
        state,
        Msg::Contents(faraday_vault_contents::Msg::Made(made_id)),
        cx,
    );
    told.and(Vaults::update(
        state,
        Msg::Unlock(faraday_vault_unlock::Msg::Open(open)),
        cx,
    ))
}

/// A vault Unlock opened: kept in the store, unless the same vault is open from another copy,
/// which is refused naming the one open. The key file it opened with leaves Files.
fn kept(
    state: &mut State,
    opened: faraday_vault_unlock::Opened,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let from = opened.file;
    match keep(state, opened) {
        Err(problem) => Vaults::update(
            state,
            Msg::Unlock(faraday_vault_unlock::Msg::Refused(problem)),
            cx,
        ),
        // An older copy is held unread: Unlock asks **Open this copy?** (VAULT §11).
        Ok(_)
            if let Some(held) = &state.open.held
                && let Some(older) = state.open.warned(held.vault.id).cloned() =>
        {
            let fx = Vaults::update(
                state,
                Msg::Unlock(faraday_vault_unlock::Msg::Older(older)),
                cx,
            )
            .and(crate::seals::tell(state, cx));
            // The import's and a backup flow's unlock are asked over the page they are on, and
            // each waits for the answer; the import is told that it does.
            if let Some(ticket) = import_asks(state, from) {
                fx.out(Out::UnlockAnswered(
                    ticket,
                    faraday_kernel::feature::UnlockAnswer::Asks,
                ))
            } else {
                fx
            }
        }
        Ok(key_file) => {
            let fx = opened_vault(state, from, key_file, cx);
            // Its plans may name another vault open as an older copy.
            fx.and(crate::seals::tell(state, cx))
        }
    }
}

/// A Tools tile of the vault pages (`Top::VaultTool`): with a vault open it opens at once; with
/// none the list stays, to make or unlock one, and the tile opens once a vault is open. Diceware
/// passphrase is Make a new vault.
fn open_tool(state: &mut State, tool: faraday_kernel::Tool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_kernel::Tool;
    state.tile = None;
    match tool {
        Tool::Diceware => Vaults::update(
            state,
            Msg::List(faraday_vault_list::Press::Create.into()),
            cx,
        ),
        Tool::Codes | Tool::KeepassExport | Tool::GpgKey if state.open.each().is_empty() => {
            state.tile = Some(tool);
            Effects::none()
        }
        Tool::Codes | Tool::KeepassExport | Tool::GpgKey => tile_opens(state, tool, cx),
        _ => Effects::none(),
    }
}

/// The tile of a vault page, with a vault open: the codes screen, or the first open vault's
/// contents on the kind the tile names (Entries for the KeePass export, GPG keys).
fn tile_opens(state: &mut State, tool: faraday_kernel::Tool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_kernel::Tool;
    use faraday_vault_contents::{Msg as C, Press as P};
    let kind = match tool {
        Tool::Codes => return Vaults::update(state, Msg::Codes, cx),
        Tool::KeepassExport => ENTRIES,
        Tool::GpgKey => GPG_KEYS,
        _ => return Effects::none(),
    };
    let Some(id) = state.open.each().first().map(|o| o.id) else {
        return Effects::none();
    };
    [C::Show(id), C::Press(P::Kind(kind))]
        .into_iter()
        .fold(Effects::none(), |fx, m| {
            fx.and(Vaults::update(state, Msg::Contents(m), cx))
        })
}

/// **Open this copy?** answered: **Open** makes the held copy an open vault as any unlock does;
/// **Keep locked** closes it unread, with its key, and puts back what was remembered of it.
fn older_answered(state: &mut State, open: bool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !open {
        return closed_unread(state, faraday_kernel::feature::UnlockAnswer::KeptLocked);
    }
    let Some(held) = state.open.held.take() else {
        return Effects::none();
    };
    let crate::state::HeldCopy {
        vault, key_file, ..
    } = held;
    let from = vault.source;
    state.open.each.push(vault);
    let fx = opened_vault(state, from, key_file, cx);
    // Its head goes on saying what was asked.
    fx.and(crate::seals::tell(state, cx))
}

/// The copy held at **Open this copy?** is closed unread, with its key, and what was remembered of
/// it is put back. A backup flow that asked for the file is told `why`, the import that it ended.
fn closed_unread(
    state: &mut State,
    why: faraday_kernel::feature::UnlockAnswer,
) -> Effects<Msg, Out> {
    let Some(held) = state.open.held.take() else {
        return Effects::none();
    };
    let crate::state::HeldCopy { vault, prior, .. } = held;
    let from = vault.source;
    state.open.unwarn(vault.id);
    state.open.store.close(vault.id);
    state.summaries.put_back(&vault.vault_id, prior);
    let fx = crate::flow_unlock::not_opened(state, from, why);
    match state.import_ask.filter(|_| state.import_live.live()) {
        Some((ticket, asked)) if asked == from => {
            state.import_ask = None;
            state.import_live.forget();
            fx.out(Out::UnlockAnswered(
                ticket,
                faraday_kernel::feature::UnlockAnswer::Ended,
            ))
        }
        Some(_) | None => fx,
    }
}

/// A lock with a copy held at **Open this copy?**: the copy is closed unread, as Keep locked, but
/// the person has not answered, so a backup flow goes on with the file it tries.
fn older_at_lock(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.open.held.is_none() {
        return Effects::none();
    }
    let fx = closed_unread(state, faraday_kernel::feature::UnlockAnswer::Ended);
    fx.and(Vaults::update(
        state,
        Msg::Unlock(faraday_vault_unlock::Msg::OlderEnded),
        cx,
    ))
}

/// A vault kept among the open ones: its records are read, the owners told, and its page shown.
fn opened_vault(
    state: &mut State,
    from: faraday_kernel::FileId,
    key_file: Option<faraday_kernel::FileId>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    // The vault's nonce records are read, the setting read first (03 §7.5).
    let before = state.nonces.generation();
    if let Some(id) = state.open.each().last().map(|o| o.id) {
        history::opened(state, cx.view.settings.nonce_history, id);
        signed::opened(state, cx.view.settings.seal_amounts, id);
        crate::seals::remember(state, cx.compute, id);
        crate::pending::opened(state, id, cx);
    }
    let mut fx = history::told(state, before);
    // What the vault keeps is read before the owners that follow vaults are told.
    if !state.seal.sealing() {
        state.open.warm_kept(cx.compute, cx.view.session);
        if let Some(id) = state.open.each().last().map(|o| o.id) {
            crate::contents::remember(state, id);
        }
        fx = fx.and(keys_read::start(state, cx));
    }
    // The vault is open: told to every owner that follows vaults (03 §7).
    if let Some(id) = state.open.each().last().map(|o| o.id) {
        fx = fx.out(Out::Shared(faraday_kernel::shared::Changed::Vaults(
            vaults::Changed::Opened(id),
        )));
    }
    // The vault is open: Unlock ends here, and is not left.
    let back = core::mem::take(&mut state.unlock_back);
    let key_page = state.key_page.take().filter(|(file, _)| *file == from);
    let setup = state.setup.take_for(from);
    // Nothing of the passphrase or the key file is remembered, and the key file's copy
    // in Files is gone.
    let fx = fx.and(Vaults::update(
        state,
        Msg::Unlock(faraday_vault_unlock::Msg::Kept),
        cx,
    ));
    // The vault kept is shown: Unlock ends in its contents (`mod.rs:1212`). A backup
    // flow's unlock ends on the flow's card, with nothing offered over it: the vault has its tab,
    // so View contents shows it. So does one that goes back to the page that asked for the vault.
    // The import's stays on the page the import is on, with what the vault holds offered over it.
    let imported = import_asks(state, from);
    // One asked for a key ends on that key's page, with nothing offered over it.
    let opened = state.open.each().last().map(|o| o.id);
    let fx = if let (Some((_, key)), Some(id)) = (key_page, opened) {
        let tab = keep_tab(state, cx);
        fx.and(tab).and(show_key(state, id, key, cx))
    } else if back || crate::flow_unlock::asks(state, from) {
        fx.and(keep_tab(state, cx))
    } else if imported.is_some() {
        let fx = fx.and(keep_tab(state, cx));
        fx.and(offer_imported(state, cx))
    } else {
        fx.and(show_contents(state, cx))
    };
    // A setup code carried through this vault's unlock goes in now.
    let fx = match (setup, state.contents.current()) {
        (Some(text), Some(id)) => match crate::setup::into(state, id, text, cx) {
            Ok(put) => fx.and(put),
            // Read-only or full, which only the open vault could say: the card is gone by now, so
            // the code is dropped, and the note says why.
            Err(why) => fx.note(why),
        },
        _ => fx,
    };
    // A Tools tile pressed with no vault open opens now.
    let fx = match state.tile.take() {
        Some(tool) => fx.and(tile_opens(state, tool, cx)),
        None => fx,
    };
    // The import asked for this file: it is told the vault is open, and first that its Load sheet
    // is up, where it is, so its next vault waits for it (`main`'s `import_unlocked`).
    let offered = state.open.each().last().map(|o| o.id);
    let fx = match (
        imported,
        offered.filter(|v| state.contents.load_sheet_of(*v)),
    ) {
        (Some(ticket), Some(vault)) => {
            state.import_offers = Some(vault);
            fx.out(Out::UnlockAnswered(
                ticket,
                faraday_kernel::feature::UnlockAnswer::Asks,
            ))
        }
        (Some(_), None) => fx.and(import_answered(
            state,
            faraday_kernel::feature::UnlockAnswer::Opened,
        )),
        (None, _) => fx,
    };
    // A backup flow asked for this file: it is told which vault is open.
    let fx = fx.and(crate::flow_unlock::opened(state, from, cx));
    match key_file {
        Some(key) => fx.change(faraday_kernel::session::RemoveFile(key), false, |_, _| {
            Msg::Removed
        }),
        None => fx,
    }
}

/// The store takes the opened vault and the summary is written; the key file it opened with, to
/// be taken out of Files, or why the vault is not kept.
pub(crate) fn keep(
    state: &mut State,
    opened: faraday_vault_unlock::Opened,
) -> Result<Option<faraday_kernel::FileId>, faraday_vault_unlock::Problem> {
    let faraday_vault_unlock::Opened {
        stretched,
        file,
        name,
        key_file,
        sha,
    } = opened;
    let crate::state::Open { store, each, .. } = &mut state.open;
    let (id, _facts) = store.adopt(stretched).map_err(|e| {
        // Unlock checked the answer before it came: this is not reached for a failed open.
        faraday_vault_unlock::Problem::Stopped(e, None)
    })?;
    let vault_id = store.vault_id(id).unwrap_or_default();
    // The same vault from another copy: refused, naming the one open.
    if let Some(open) = each.iter().find(|o| o.vault_id == vault_id) {
        let problem = faraday_vault_unlock::Problem::AlreadyOpen {
            label: open.file.clone(),
            file: open.file.clone(),
        };
        store.close(id);
        return Err(problem);
    }
    let entries = store.records(id).of(kind::ENTRY).count();
    let count = store.seal_state(id).map_or(0, |(_, s)| s.count);
    let vault = OpenVault {
        id,
        vault_id,
        file: name.clone(),
        source: file,
        changes: 0,
        digest: sha,
    };
    // A copy older than one seen since power-on, or of the same count with other changes, is
    // asked about before it opens (VAULT §11): never refused.
    let prior = state.summaries.of(&vault_id).cloned();
    let asks = prior.as_ref().and_then(|p| p.asks(count, sha));
    // The bytes opened are a copy of the vault seen, even where the vault is held at an
    // older-copy dialog (`main`'s `vault_unlock_held`).
    state.summaries.merge(Summary {
        file: name.clone(),
        id: vault_id,
        name,
        entries,
        copies: sha.into_iter().collect(),
        parents: Vec::new(),
        seen: sha.map(|d| (count, d)),
        wallets: Vec::new(),
        contents: Default::default(),
        contents_file: None,
    });
    // The plans of the vaults open, and its own, may record a copy sealed more often.
    if crate::seals::unlocked(state, &vault, count, asks) {
        state.open.held = Some(crate::state::HeldCopy {
            vault,
            prior,
            key_file,
        });
        return Ok(None);
    }
    state.open.each.push(vault);
    Ok(key_file)
}

/// The vault open last has its tab, its page not up.
fn keep_tab(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(open) = state.open.each().last() else {
        return Effects::none();
    };
    let (id, name) = (open.id, open.file.clone());
    Vaults::update(
        state,
        Msg::Contents(faraday_vault_contents::Msg::OpenAside(id, name)),
        cx,
    )
}

/// What the vault open last holds is offered to load, over the page the import is on.
fn offer_imported(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match state.open.each().last().map(|o| o.id) {
        Some(id) => Vaults::update(
            state,
            Msg::Contents(faraday_vault_contents::Msg::OfferImported(id)),
            cx,
        ),
        None => Effects::none(),
    }
}

/// The vault open last has its tab and its page up.
fn show_contents(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(open) = state.open.each().last() else {
        return Effects::none();
    };
    let (id, name) = (open.id, open.file.clone());
    let shown = Vaults::update(
        state,
        Msg::Contents(faraday_vault_contents::Msg::Open(id, name)),
        cx,
    );
    // The unlock offers what the vault holds to load (`mod.rs:load_sheet_offer`).
    let offered = Vaults::update(
        state,
        Msg::Contents(faraday_vault_contents::Msg::Offer(id)),
        cx,
    );
    shown.and(offered)
}

/// A vault file of the list is opened: the contents of the open vault it is a copy of, else
/// Unlock.
pub(crate) fn open_file(
    state: &mut State,
    file: faraday_kernel::FileId,
    name: faraday_text::Text,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if let Some(open) = state.open.opened_from(file) {
        let msg = faraday_vault_contents::Msg::Show(open.id);
        return Vaults::update(state, Msg::Contents(msg), cx);
    }
    Vaults::update(
        state,
        Msg::Unlock(faraday_vault_unlock::Msg::Open(
            faraday_vault_unlock::Open {
                file,
                name,
                made: false,
                parts: None,
                waits: faraday_vault_contents::item_waits(&state.contents),
            },
        )),
        cx,
    )
}

/// A vault file's line in Files asks for the vault on that file (`Top::VaultFile`), each ask its
/// own arm. Unlock and View contents open the file as the list's Open does: the contents of the
/// open vault the file is a copy of, else Unlock on it. Load wallet with keys shows the contents of
/// the vault open from that file and offers its Load sheet again; for a file no vault is open
/// from it does nothing (the line is drawn only for an open vault's file).
fn file_asked(
    state: &mut State,
    file: faraday_kernel::FileId,
    name: faraday_text::Text,
    ask: faraday_kernel::feature::VaultAsk,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    use faraday_kernel::feature::VaultAsk;
    // Unlock for the page that asked: the vault opened next is not shown over the way back.
    state.unlock_back = ask == VaultAsk::UnlockAndBack && state.open.opened_from(file).is_none();
    state.key_page = None;
    match ask {
        VaultAsk::KeyPage(key) => match state.open.opened_from(file).map(|o| o.id) {
            Some(id) => show_key(state, id, key, cx),
            None => {
                state.key_page = Some((file, key));
                open_file(state, file, name, cx)
            }
        },
        VaultAsk::Unlock | VaultAsk::UnlockAndBack | VaultAsk::ViewContents => {
            open_file(state, file, name, cx)
        }
        // Add to vault: the file read, then kept in the open vault as its kind's record.
        VaultAsk::Add => crate::add_file::ask(file, name),
        // The page that asked stays: the sheet comes over it.
        VaultAsk::LoadHere => match state.open.opened_from(file).map(|o| o.id) {
            Some(id) => Vaults::update(
                state,
                Msg::Contents(faraday_vault_contents::Msg::OfferHere(id)),
                cx,
            ),
            None => Effects::none(),
        },
        VaultAsk::LoadWithKeys => {
            let Some(id) = state.open.opened_from(file).map(|o| o.id) else {
                return Effects::none();
            };
            let shown = Vaults::update(
                state,
                Msg::Contents(faraday_vault_contents::Msg::Show(id)),
                cx,
            );
            shown.and(Vaults::update(
                state,
                Msg::Contents(faraday_vault_contents::Msg::Offer(id)),
                cx,
            ))
        }
    }
}

/// What the contents page tells its parent: a press that would show a secret.
fn contents_out(out: faraday_vault_contents::Out) -> Route<Msg, Out> {
    match out {
        // The device check is asked with the composite's own gate; no answer, no secret.
        faraday_vault_contents::Out::Reveal(gate) => Route::To(Msg::Asked(Asker::Contents, gate)),
        faraday_vault_contents::Out::RevealPart(gate) => {
            Route::To(Msg::Asked(Asker::ContentsPart, gate))
        }
        // The store is this composite's: the edit is made here and the page told.
        faraday_vault_contents::Out::Edit(id, edit) => Route::To(Msg::Edit(id, edit)),
        faraday_vault_contents::Out::SaveKey(save) => Route::To(Msg::PutKey(save)),
        faraday_vault_contents::Out::SaveWallet(v, wallet) => Route::To(Msg::PutWallet(v, wallet)),
        faraday_vault_contents::Out::KeyFile(ticket, id, edit) => {
            Route::To(Msg::KeyFile(ticket, id, edit))
        }
        faraday_vault_contents::Out::KeyPending(id, file) => Route::To(Msg::KeyPending(id, file)),
        faraday_vault_contents::Out::Rekey(id, rekey) => Route::To(Msg::Rekey(id, rekey)),
        // A copy or a move waits for a vault: its unlock, or a vault made for it.
        faraday_vault_contents::Out::KeyFileUsed(name) => Route::To(Msg::KeyFileUsed(name)),
        faraday_vault_contents::Out::Unlock(file, name) => Route::To(Msg::OpenFile(file, name)),
        faraday_vault_contents::Out::Create(title) => {
            Route::To(Msg::List(faraday_vault_list::Msg::CreateThen(title)))
        }
        // The codes screen's way in from the entries list or an entry's page: its Show asks the
        // device check itself, as the frame's `Msg::Codes` does.
        faraday_vault_contents::Out::OpenCodes => Route::To(Msg::Codes),
        // A GPG key's page was opened: the key's own page (signing, renewing, revoking, the
        // paperkey) is shown by the GPG feature.
        faraday_vault_contents::Out::OpenGpg(id, record) => Route::To(Msg::OpenGpg(id, record)),
        // A Secure Boot record's page was opened: the app's Secure Boot keys sheet comes over it.
        faraday_vault_contents::Out::OpenSecureBoot(id, owner) => {
            Route::Up(Out::SecureBoot(faraday_kernel::feature::SecureBootRecord {
                vault: id,
                owner,
            }))
        }
        // A GPG key restored from its paperkey: the GPG page's sheet of Files' public keys.
        faraday_vault_contents::Out::RestoreGpg => Route::To(Msg::RestoreGpg),
        // Make a GPG key, Make Secure Boot keys: the app's backup flow makes them.
        faraday_vault_contents::Out::KeyFlow(flow) => Route::Up(Out::KeyFlow(flow)),
        faraday_vault_contents::Out::Loaded(id) => Route::Up(Out::Shared(
            faraday_kernel::shared::Changed::Vaults(vaults::Changed::Loaded(id)),
        )),
        // Set the time is the settings owner's page: the root opens it (`Top::SetTime`).
        faraday_vault_contents::Out::SetTime => Route::Up(Out::SetTime),
        // A secret as a code: the code sheet is the app's, drawn over the page.
        faraday_vault_contents::Out::Code(title, text) => Route::Up(Out::SecretCode(title, text)),
        // Where another area opens on what the vault loaded: the root's page for it.
        faraday_vault_contents::Out::OpenKey(fp) => {
            Route::Up(Out::VaultLeads(VaultLead::Explore(fp.0)))
        }
        faraday_vault_contents::Out::BackUp(id) => {
            Route::Up(Out::VaultLeads(VaultLead::BackUp(id)))
        }
        faraday_vault_contents::Out::Convert(fp) => {
            Route::Up(Out::VaultLeads(VaultLead::Convert(fp.0)))
        }
        faraday_vault_contents::Out::OpenWallet(id) => {
            Route::Up(Out::VaultLeads(VaultLead::Wallet(id)))
        }
    }
}

/// What a message to the contents page does to the item shown, as far as the GPG key's page is
/// concerned: the item left (a record's page opened is the contents' `Out::OpenGpg`).
enum Seen {
    Left,
    Neither,
}

impl Seen {
    fn of(m: &faraday_vault_contents::Msg) -> Seen {
        use faraday_vault_contents::{Msg as C, Press as P};
        match m {
            C::Press(P::ItemBack | P::Back | P::Kind(_) | P::Tab(_)) | C::Show(_) | C::Open(..) => {
                Seen::Left
            }
            _ => Seen::Neither,
        }
    }
}

/// A page of the contents other than a key's put the key's page away.
fn key_page(state: &mut State, seen: Seen, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !matches!(seen, Seen::Neither) {
        state.scan.forget();
    }
    match seen {
        Seen::Neither => Effects::none(),
        Seen::Left => put_key_away(state, cx),
    }
}

/// The key's page is put away, with what it held, and its paperkey off the screen (a leave and
/// its hide, as the runtime gives at a leave of the vault pages).
fn put_key_away(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let reader = Reader {
        open: &state.open,
        current: state.contents.current(),
        nonces: &state.nonces,
        amounts: &state.amounts,
    };
    let reading = reading(cx, &reader);
    Gpg::notice(&mut state.gpg, &Notice::Left, &reading)
        .and(Gpg::notice(&mut state.gpg, &Notice::Hide, &reading))
        .lift(Msg::Gpg, gpg_out)
}

/// A key of an open vault whose page was opened on the contents is shown on the GPG page (`main`
/// shows the key's page where its item is opened); the key shown before it goes with what it held.
fn open_gpg(state: &mut State, id: VaultId, record: usize, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    state.scan.forget();
    let left = put_key_away(state, cx);
    left.and(Vaults::update(
        state,
        Msg::Gpg(faraday_gpg::Msg::Show(id, record)),
        cx,
    ))
}

/// What the codes screen tells its parent: a row opens its entry; Add an entry opens the form of
/// the vault last shown; Set the time goes up to the root (`Top::SetTime`).
fn totp_out(out: faraday_totp::Out) -> Route<Msg, Out> {
    match out {
        faraday_totp::Out::OpenEntry(id, record) => Route::To(Msg::OpenEntry(id, record)),
        faraday_totp::Out::Add => Route::To(Msg::AddEntry),
        faraday_totp::Out::Scan => Route::To(Msg::ScanAsked(
            Asker::Totp,
            faraday_kernel::ScanFor::Entries,
        )),
        faraday_totp::Out::SetTime => Route::Up(Out::SetTime),
        // The device check is asked with the composite's own gate; no answer, no code.
        faraday_totp::Out::Reveal(gate) => Route::To(Msg::Asked(Asker::Totp, gate)),
    }
}

/// What the GPG keys page tells its parent: the device check is asked with the composite's own
/// gate; Set the time goes up to the root. A key restored is kept by the page itself, which asks
/// the vault owner to save it (`Change::Put`).
fn gpg_out(out: faraday_gpg::Out) -> Route<Msg, Out> {
    match out {
        faraday_gpg::Out::Reveal(gate) => Route::To(Msg::Asked(Asker::Gpg, gate)),
        faraday_gpg::Out::SetTime => Route::Up(Out::SetTime),
        // The sign sheet's Set the time: the app shows the page again when it is done (F63).
        faraday_gpg::Out::SetTimeAndBack => Route::Up(Out::SetTimeAndBack),
        // Back from the key's page: the item's page is shown again.
        faraday_gpg::Out::Back => Route::To(Msg::Contents(faraday_vault_contents::Msg::Press(
            faraday_vault_contents::Press::ItemBack,
        ))),
        // The paperkey's code is read by the camera: the composite asks with a ticket of its own.
        faraday_gpg::Out::Scan(scan) => Route::To(Msg::ScanAsked(Asker::Gpg, scan)),
        // The backup flow that made the key shown resumes where it stands.
        faraday_gpg::Out::Backup(key) => Route::Up(Out::KeyFlow(KeyFlow::GpgBackup(key))),
        // The backup flow restores the key into every vault of its plan.
        faraday_gpg::Out::Restore(file) => Route::Up(Out::KeyFlow(KeyFlow::GpgRestore(file))),
        // The public key is shown on the app's code sheet.
        faraday_gpg::Out::PublicCode(code) => Route::Up(Out::PublicCode(code)),
        // A revocation certificate goes to the app's Secret out sheet.
        faraday_gpg::Out::Secret(secret) => Route::Up(Out::SecretOffered(secret)),
    }
}

/// The codes screen is shown over every vault open, each with the name its tab carries. The
/// contents page stays as it is under it (its item, its form), with no secret held (`settle`),
/// and is as it was when the codes screen is left.
fn open_codes(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let each = state
        .open
        .each()
        .iter()
        .map(|o| (o.id, o.file.clone()))
        .collect();
    Vaults::update(state, Msg::Totp(faraday_totp::Msg::Show(each)), cx)
}

/// A row of the codes screen: the codes screen is left and the entry is shown in its vault, on its
/// own page, in the kind it is (`Show` starts at the first kind, and a record's page opens only in
/// the kind it is of).
fn open_entry(
    state: &mut State,
    id: faraday_keys::vault::VaultId,
    record: usize,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    use faraday_vault_contents::{Msg as C, Press as P};
    let left = Vaults::update(state, Msg::Totp(faraday_totp::Press::Back.into()), cx);
    [
        C::Show(id),
        C::Press(P::Kind(ENTRIES)),
        C::Press(P::Item(record)),
    ]
    .into_iter()
    .fold(left, |fx, m| {
        fx.and(Vaults::update(state, Msg::Contents(m), cx))
    })
}

/// The page of the key `key` names in open vault `id`, in its kind of the contents; that kind's
/// list where the vault does not hold it.
fn show_key(state: &mut State, id: VaultId, key: KeyMark, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_vault_contents::{Msg as C, Press as P};
    let (listed, of, mark): (usize, u8, &[u8]) = match &key {
        KeyMark::Gpg(print) => (GPG_KEYS, kind::GPG, print),
        KeyMark::SecureBoot(owner) => (SECURE_BOOT, kind::SECURE_BOOT, owner),
    };
    let record = state
        .open
        .store
        .records(id)
        .of(of)
        .find(|(_, r)| crate::put_every::known_by(*r).is_some_and(|k| k == mark))
        .map(|(at, _)| C::Press(P::Item(at)));
    [C::Show(id), C::Press(P::Kind(listed))]
        .into_iter()
        .chain(record)
        .fold(Effects::none(), |fx, m| {
            fx.and(Vaults::update(state, Msg::Contents(m), cx))
        })
}

/// Whether the entry form of the vault last shown is refused: a read-only vault, or a stick in
/// the way (Inside a vault's form).
pub(crate) fn form_refused(state: &State, cx: &Ctx<'_>) -> bool {
    use faraday_vault_contents::{Msg as C, Press as P};
    let Some(id) = state.contents.current() else {
        return true;
    };
    let reader = Reader {
        open: &state.open,
        current: state.contents.current(),
        nonces: &state.nonces,
        amounts: &state.amounts,
    };
    let reading = reading(cx, &reader);
    state.open.store.read_only(id).is_some()
        || VaultContents::refuses(
            &state.contents,
            &C::Press(P::AddKind(ENTRIES)),
            &reading.view,
        )
        .is_some()
}

/// What the camera read for the codes screen's Scan a setup code: one `otpauth://` URI opens the
/// new entry's form, filled, and the screen is the codes screen again once it is saved or
/// cancelled. Several entries are added at once; text with none says so and is wiped.
fn scanned_setup(
    state: &mut State,
    text: faraday_text::secret::SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    use faraday_vault_contents::Msg as C;
    // Several entries go into the vault last shown at once, the codes screen staying (`main`'s
    // `vault_scanned_entry`).
    if faraday_vault::entries::otpauth_names(text.as_str()).is_none() {
        return match state.contents.current() {
            Some(id) => crate::setup::add_entries(state, id, &text, cx),
            None => Effects::none(),
        };
    }
    let fx = add_entry(state, cx);
    if !state.contents.form_is_up() {
        return fx;
    }
    fx.and(Vaults::update(state, Msg::Contents(C::Setup(text)), cx))
}

/// Add an entry, on the codes screen: it is left, and the entry form of the vault last shown is up
/// (Inside a vault's form, so a stick in the way refuses it there). A save goes out as that
/// page's `Out::Edit`.
fn add_entry(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_vault_contents::{Msg as C, Press as P};
    let Some(id) = state.contents.current() else {
        return Effects::none();
    };
    // A vault that is read-only, or a stick in the way, refuses the form: the person stays on the
    // codes screen, as `main` left them.
    if form_refused(state, cx) {
        return Effects::none();
    }
    let left = Vaults::update(state, Msg::Totp(faraday_totp::Press::Back.into()), cx);
    let fx = [C::Show(id), C::Press(P::AddKind(ENTRIES))]
        .into_iter()
        .fold(left, |fx, m| {
            fx.and(Vaults::update(state, Msg::Contents(m), cx))
        });
    // Only a form that came up is the codes screen's to end.
    state.open.from_codes = state.contents.form_is_up();
    fx
}

/// The contents page's kind of entries.
pub(crate) const ENTRIES: usize = 2;
/// The contents' GPG keys kind.
const GPG_KEYS: usize = 4;
/// The contents' Secure Boot keys kind.
const SECURE_BOOT: usize = 5;

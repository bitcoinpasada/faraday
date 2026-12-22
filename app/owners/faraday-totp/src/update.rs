use faraday_crypto::work::{Compute, Work};
use faraday_kernel::Never;
use faraday_kernel::shared::Changed;
use faraday_kernel::{Carried, Ctx, Effects, FactsChanged, Feature, Notice, View, vaults};
use faraday_keys::session::{Part, Reveal};
use faraday_keys::totp::NotTotp;
use faraday_keys::vault::VaultId;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_vault::records::{field, kind};

use crate::state::{Code, Row};
use crate::{Msg, Out, Press, State, Totp};

impl Feature for Totp {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(press) => pressed(state, press, cx),
            Msg::Key(key) => {
                typed(state, key, cx);
                Effects::none()
            }
            Msg::Show(each) => shown(state, each),
            Msg::Revealed(answer) => cleared(state, answer, cx),
            Msg::Closed(id) => {
                state.place.each.retain(|e| e.0 != id);
                if state.place.each.is_empty() {
                    leave(state);
                } else {
                    rebuild(state, cx);
                }
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // The screen is no longer shown: no code is kept.
            Notice::Left => leave(state),
            // Every code comes off the screen at once; the next press brings them back.
            // The device check answers again before any is made: a device may be held now. An
            // ask out stays, since the Devices sheet that asks hides the page under it.
            Notice::Hide => {
                state.held.hide_codes();
                state.reveal.hide();
            }
            // A vault's records changed or it closed, or a lock that wrote into one stopped: the
            // codes are made again, for a row names its entry by its place.
            Notice::LockStopped
            | Notice::Shared(Changed::Vaults(
                vaults::Changed::Edited(_) | vaults::Changed::Closed(_),
            )) => {
                if state.place.up {
                    rebuild(state, cx);
                }
            }
            // Each wall second: the time left, and the codes of a period that has turned.
            Notice::Facts(FactsChanged::Time) => {
                if refresh(state, cx) {
                    return Effects::none().shown();
                }
            }
            Notice::Shared(_) | Notice::Facts(_) => {}
        }
        Effects::none()
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}

/// The screen is left: no code, nothing typed.
fn leave(state: &mut State) {
    state.held.clear();
    state.place.up = false;
    state.place.forget_query();
    state.place.typing = false;
    state.reveal.forget();
}

/// The screen is shown over these vaults: it asks the device check first (a capture or remote
/// device held shows nothing) and no code is made before it answers.
fn shown(state: &mut State, each: Vec<(VaultId, Text)>) -> Effects<Msg, Out> {
    state.held.clear();
    state.place.each = each;
    state.place.up = !state.place.each.is_empty();
    state.place.forget_query();
    state.place.typing = false;
    state.reveal.forget();
    if !state.place.up {
        return Effects::none();
    }
    ask(state)
}

/// The device check is asked for the codes, and none is made before it answers. Asked only
/// while the codes are not on show, so the reveal's press always asks; a new ask replaces one
/// nobody answered.
fn ask(state: &mut State) -> Effects<Msg, Out> {
    match state.reveal.press(()) {
        Some(gate) => Effects::none().out(Out::Reveal(gate)),
        None => Effects::none(),
    }
}

/// The device check cleared the Show: the codes are worked out once. With no clock checked this
/// power-on the person is sent to Set the time first (`main`'s `open_codes`).
fn cleared(
    state: &mut State,
    answer: faraday_kernel::reveal::Answer,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if state.reveal.answer(answer).is_none() {
        return Effects::none();
    }
    if !state.place.up {
        state.reveal.forget();
        return Effects::none();
    }
    refresh(state, cx);
    if cx.view.clock.checked().is_none() {
        return Effects::none().out(Out::SetTime);
    }
    Effects::none()
}

/// What the rows were made of changed: every row is made again.
fn rebuild(state: &mut State, cx: &Ctx<'_>) {
    state.held.rows.clear();
    state.held.versions.clear();
    refresh(state, cx);
}

fn pressed(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // A press after the codes were hidden does what it was for; the codes come back only once
    // Show the codes is answered again (the hide closed the reveal part).
    if state.held.hidden && state.place.up && !matches!(press, Press::Back | Press::SetTime) {
        state.held.hidden = false;
        refresh(state, cx);
    }
    // Show the codes asks the device check each time it is pressed while no answer holds: the new
    // gate replaces the old, so a Cancel at the Devices sheet never leaves a dead one. No code is
    // made before the answer.
    if press == Press::Show {
        return if state.place.up && !state.cleared() {
            ask(state)
        } else {
            Effects::none()
        };
    }
    pressed_on(state, press, cx)
}

fn pressed_on(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match press {
        Press::Row(i) => {
            let row = state
                .visible()
                .get(i)
                .and_then(|at| state.held.rows.get(*at));
            if let Some(row) = row {
                return Effects::none().out(Out::OpenEntry(row.vault, row.record));
            }
        }
        Press::Search => state.place.typing = true,
        Press::SearchAt(p) => {
            state.place.typing = true;
            let _ = faraday_text_field::update(
                &mut state.place.query,
                faraday_text_field::Msg::Press(p),
                cx,
            );
        }
        Press::SearchKey(t) => typed(state, t.key, cx),
        Press::SearchClear => state.place.forget_query(),
        Press::SearchAway => {
            state.place.forget_query();
            state.place.typing = false;
        }
        Press::SetTime => return Effects::none().out(Out::SetTime),
        Press::Add => return Effects::none().out(Out::Add),
        Press::Scan => return Effects::none().out(Out::Scan),
        Press::Show => {}
        Press::Back => leave(state),
    }
    Effects::none()
}

fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) {
    if !state.place.typing || !state.place.up {
        return;
    }
    match key {
        Key::Enter | Key::Escape => state.place.typing = false,
        key => {
            let _ = faraday_text_field::update(
                &mut state.place.query,
                faraday_text_field::Msg::Key(key),
                cx,
            );
        }
    }
}

/// Costs one HMAC for each entry whose period has turned or that has no code yet. Keeps the
/// rows' codes up to date: each period of each entry is worked out once, the seconds left
/// follow the clock, and a row made for a clock that was not known is made again once it is.
fn refresh(state: &mut State, cx: &Ctx<'_>) -> bool {
    if !state.place.up || !state.cleared() {
        state.held.clear();
        return false;
    }
    let now = cx.view.clock.checked();
    let store = cx.view.vaults.open();
    let versions: Vec<(VaultId, u64)> = state
        .place
        .each
        .iter()
        .map(|(id, _)| (*id, store.version(*id)))
        .collect();
    if state.held.versions != versions {
        state.held.rows.clear();
        state.held.versions = versions;
    }
    let hidden = state.held.hidden;
    let named = state.place.each.len() > 1;
    let mut old = std::mem::take(&mut state.held.rows);
    let mut rows = Vec::with_capacity(old.len());
    for (id, name) in &state.place.each {
        for (i, _) in store.records(*id).of(kind::ENTRY) {
            let kept = old
                .iter()
                .position(|o| o.vault == *id && o.record == i)
                .map(|p| old.swap_remove(p))
                .and_then(|mut o| current(&mut o, now, hidden).then_some(o));
            let row = match kept {
                Some(row) => Some(row),
                None => made(cx, cx.compute, (*id, name), i, now, hidden, named),
            };
            rows.extend(row);
        }
    }
    state.held.rows = rows;
    // The seconds left are shown.
    true
}

/// Whether the row's code is still the one to show at `now`; the seconds left are moved on.
fn current(row: &mut Row, now: Option<u64>, hidden: bool) -> bool {
    match &mut row.code {
        Code::Code {
            left,
            period,
            counter,
            ..
        } => match now {
            Some(n) if !hidden && n / (*period).max(1) == *counter => {
                *left = u32::try_from((*period).max(1) - n % (*period).max(1)).unwrap_or(0);
                true
            }
            _ => false,
        },
        Code::Hotp | Code::Unreadable => true,
        Code::NoClock => now.is_none() && !hidden,
        Code::Hidden => hidden,
    }
}

/// Costs one HMAC. The row of entry `i` of a vault, `None` where the record has no TOTP secret.
/// Nothing is worked out while the codes are hidden or with no clock.
fn made(
    cx: &Ctx<'_>,
    c: &Compute,
    (id, name): (VaultId, &Text),
    i: usize,
    now: Option<u64>,
    hidden: bool,
    named: bool,
) -> Option<Row> {
    let store = cx.view.vaults.open();
    let t = store.totp(
        id,
        i,
        if hidden { None } else { now },
        Reveal::VaultEntry(Part::Totp),
    )?;
    let r = store.records(id).get(i)?;
    let code = match t.code {
        Ok(Some(s)) => {
            // A code is one HMAC, made here and never at drawing.
            c.count(Work::TotpCode);
            Code::Code {
                counter: now.map_or(0, |n| n / s.period.max(1)),
                grouped: s.grouped,
                left: s.left,
                period: s.period,
            }
        }
        Ok(None) if hidden => Code::Hidden,
        Ok(None) => Code::NoClock,
        Err(NotTotp::Hotp) => Code::Hotp,
        Err(NotTotp::Unreadable) => Code::Unreadable,
    };
    Some(Row {
        vault: id,
        record: i,
        vault_name: if named { name.clone() } else { Text::of("") },
        title: Text::of(r.public_text(field::TITLE).unwrap_or("")),
        account: t
            .account
            .unwrap_or_else(|| Text::of(r.public_text(field::USERNAME).unwrap_or(""))),
        code,
    })
}

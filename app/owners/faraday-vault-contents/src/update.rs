use faraday_kernel::{Carried, Ctx, Effects, FactsChanged, Feature, Notice, Public, View};
use faraday_keys::session::Reveal;
use faraday_keys::vault::{VaultId, key_identity};
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::kind;

use crate::code_row;
use crate::copy;
use crate::editing;
use crate::export;
use crate::key_file;
use crate::kinds;
use crate::loading;
use crate::msg::Secret;
use crate::rekey;
use crate::saving;
use crate::state::{Found, Shown};
use crate::stick;
use crate::{Msg, Out, Press, State, VaultContents};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The self-test has not passed.
    NoSelfTest,
    /// Practice restores no key: Restore from a paperkey is dimmed (`docs/DEMO.md` §4).
    Practice,
    /// Change passphrase's Save, or Enter in its boxes: nothing typed, or two that differ.
    Rekey(crate::rekey::Refused),
}

impl Feature for VaultContents {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        // A press after the codes were hidden brings the entry's code back, and does what it is
        // for.
        if matches!(msg, Msg::Press(_)) {
            state.codes.hidden = false;
        }
        let fx = updated(state, msg, cx);
        crate::code_row::refresh(state, cx, cx.compute);
        saving::refresh(state, cx);
        export::settle(state);
        fx.and(say_lost(state))
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        let fx = noticed(state, notice, cx);
        export::settle(state);
        // Each wall second moves the seconds left on, and a turned period makes the code again.
        crate::code_row::refresh(state, cx, cx.compute);
        saving::refresh(state, cx);
        fx.and(say_lost(state))
    }

    /// Loading a key is allowed only once the self-test has passed: before it the buttons that load
    /// are drawn as refused. With a stick in they are pressed, and wait (`waits_for_the_stick`).
    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        refused(state, msg, view)
    }
}

/// A form that went with something typed in it is said to have gone, once.
fn say_lost(state: &mut State) -> Effects<Msg, Out> {
    if std::mem::take(&mut state.forms.lost) {
        Effects::none().note(crate::said::Said::TypedLost)
    } else {
        Effects::none()
    }
}

fn updated(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    {
        match msg {
            Msg::Press(press) => return pressed(state, press, cx),
            Msg::Key(key) => return typed(state, key, faraday_pass_field::By::Hardware, cx),
            Msg::Answered(answer) => return answered(state, answer, cx),
            Msg::Memory(free) => {
                if let Some(m) = state.forms.form.as_mut().and_then(|f| f.memory.as_mut()) {
                    m.free = free;
                }
            }
            Msg::CopyFree(free) => copy::rows_free(state, free),
            Msg::CopyShort(said, free) => return copy::short_said(*said, free),
            Msg::Open(id, name) => {
                let shown = opened(state, id, name, cx);
                // An item waiting for this vault goes to it, before the Load sheet is offered.
                let fx = shown.and(copy::unlocked(state, id, cx));
                find(state, cx);
                return fx;
            }
            Msg::OpenAside(id, name) => {
                let _ = tab(state, id, name);
            }
            Msg::Made(vault_id) => copy::made(state, vault_id),
            // The screen the item waited at ended with no vault: nothing is copied later, from
            // an unlock or a creation made for another reason.
            Msg::Ended => state.copy.wait = None,
            Msg::Show(id) => {
                // The vault the item waited for is not the one shown.
                state.copy.wait = None;
                if let Some(at) = state.place.each.iter().position(|e| e.0 == id) {
                    let fx = shown(state, at, cx);
                    find(state, cx);
                    return fx;
                }
            }
            Msg::Older(id, mine, seen, plan) => {
                state.place.older.retain(|o| o.0 != id);
                state.place.older.push((id, mine, seen, plan));
            }
            Msg::Closed(id) => {
                state.place.older.retain(|o| o.0 != id);
                copy::closed(state, id);
                closed(state, id);
                find(state, cx);
            }
            Msg::Refresh => find(state, cx),
            // A sheet the copy put up is not covered by the Load sheet an unlock offers.
            Msg::Offer(_) | Msg::OfferImported(_) | Msg::OfferHere(_)
                if state.copy.sheet.is_some() || state.copy.hold.is_some() => {}
            Msg::Setup(code) => {
                if let Some(form) = state.forms.form.as_mut().filter(|f| f.record.is_none()) {
                    form.fill_setup(code, cx);
                }
            }
            Msg::Cover(covered) => {
                state.place.covered = covered;
                if covered {
                    state.hide_secrets();
                }
            }
            Msg::Offer(id) => {
                state.hide_secrets();
                return loading::offer(state, id, cx);
            }
            Msg::OfferImported(id) => {
                state.hide_secrets();
                return loading::offer_imported(state, id, cx);
            }
            Msg::OfferHere(id) => {
                state.hide_secrets();
                loading::offer_here(state, id, cx);
            }
            Msg::PassSeeds(wallet) => return loading::offer_seeds(state, wallet, cx),
            Msg::Worked(n, loaded) => return loading::worked(state, n, *loaded, cx),
            Msg::Added(n, done) => return loading::added(state, n, done, cx),
            Msg::Kept(n, name, done) => return loading::kept(state, n, name, done, cx),
            Msg::StickPut(done) => return stick::put(state, done, cx),
            Msg::StickMade(made) => stick::made(state, *made),
            Msg::ExportDrew(ticket, drew) => return export::drew(state, ticket, drew, cx),
            Msg::ExportMade(ticket, made) => return export::made(state, ticket, *made),
            Msg::ExportPut(ticket, done) => return export::put(state, ticket, done, cx),
            Msg::ExportFree(ticket, free) => return export::free(state, ticket, free, cx),
            Msg::ExportChecked(ticket, stretched) => {
                return export::checked(state, ticket, *stretched);
            }
            Msg::KeyDrew(ticket, drew) => return key_file::drew(state, ticket, drew),
            Msg::KeyRead(ticket, got) => return key_file::read(state, ticket, got),
            Msg::KeyPut(ticket, done) => return key_file::put(state, ticket, done),
            Msg::KeyApplied(ticket, done) => {
                let fx = if state.key.undoing(ticket) {
                    key_file::undone(state, ticket)
                } else {
                    key_file::applied(state, ticket, done, cx)
                };
                // A key file is a change of the vault that moves no record: what was read at the
                // version before it (a passphrase typed for a load) goes on at the new one.
                find(state, cx);
                return fx;
            }
            Msg::StepRoom(free) => return rekey::room(state, free, cx),
            Msg::MemoryFree(free) => rekey::free(state, free),
            Msg::Rekeyed(id, done) => {
                rekey::answered(state, id, done);
                find(state, cx);
            }
            Msg::Keep(save) => saving::ask(state, *save, cx),
            Msg::Edited(id, done) => {
                let fx = match copy::answered(state, id, &done, cx) {
                    Some(fx) => fx,
                    None => editing::edited(state, id, done, cx),
                };
                find(state, cx);
                return fx;
            }
        }
        Effects::none()
    }
}

fn noticed(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    {
        match notice {
            // The page is no longer shown: the place goes back to the vault's list; a form and
            // what was typed in it stay until a lock (A13), and the runtime's Hide that follows
            // takes them off the screen.
            Notice::Left => leave(state),
            // Secrets come off the screen at once; what was typed stays.
            Notice::Hide => {
                state.hide_shown();
                faraday_kernel::AtLock::hide(&mut state.forms);
                // A sheet over the copy's is its Cancel.
                state.copy.drop_sheets();
                state.saving.ask = None;
                state.stick.close();
                state.key.more = None;
                // Change passphrase or Memory put away: Cancel, what was typed dropped.
                state.rekey.close();
                // A passphrase typed for a load stays, its eye closed (A13).
                faraday_kernel::AtLock::hide(&mut state.loads);
                state.export.hide();
                // Notes is the page up: its first lines wait for the device check again.
                if state.is_up() && state.place.category == 3 && state.place.item.is_none() {
                    return ask_notes(state);
                }
            }
            // A stick arriving empties a passphrase typed for a load, as Unlock's.
            Notice::Facts(FactsChanged::Sticks) => {
                if !loading::may_load(&cx.view) {
                    // No field of an entry or a note keeps what was typed with a stick in: the
                    // form is given up whole, never left half empty to be saved over the record.
                    if state.forms.form.as_ref().is_some_and(|f| f.holds_secrets()) {
                        state.drop_form(Some(cx));
                    }
                }
            }
            Notice::LockStopped => stopped(state, cx),
            Notice::Shared(_) | Notice::Facts(_) => {}
        }
        Effects::none()
    }
}

/// Loading a key is allowed only once the self-test has passed: before it the buttons that load
/// are drawn as refused. With a stick in they are pressed, and wait (`waits_for_the_stick`).
fn refused(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
    {
        // Change passphrase's Save, by its button or by Enter in its boxes, is refused at the
        // press while nothing is typed or the two differ: the reason stands at the dialog's foot.
        let saves = match msg {
            Msg::Press(Press::RekeySave) => true,
            Msg::Press(Press::RekeyKey(t)) => {
                matches!(t.key, Key::Enter)
                    && state
                        .rekey
                        .pass()
                        .is_some_and(faraday_pass_field::State::on_again)
            }
            _ => false,
        };
        if let Some(why) = saves.then(|| crate::rekey::refusal(state)).flatten() {
            return Some(Refusal::Rekey(why));
        }
        // Practice restores no GPG key: both ways to the restore sheet are dimmed.
        if matches!(msg, Msg::Press(Press::RestoreGpg)) {
            return view.mode.practice.then_some(Refusal::Practice);
        }
        let loads = matches!(
            msg,
            Msg::Press(
                Press::LoadTicked
                    | Press::Load
                    | Press::LoadRow(..)
                    | Press::LoadWithPassphrase
                    | Press::PassLoad
                    | Press::ExportGo
                    | Press::OpenWallet
            )
        );
        // With a stick in such a press waits under the Pull sheet (`waits_for_the_stick`), so it is
        // not refused for one here.
        (loads && !matches!(view.facts.selftest, faraday_kernel::SelfTest::Passed))
            .then_some(Refusal::NoSelfTest)
    }
}

/// Whether `msg` needs every stick out, so waits under the Pull sheet with one in: a press that
/// loads a key, exports the vault, or opens an entry's or a note's form, which holds its secrets.
#[must_use]
pub fn waits_for_the_stick(state: &State, msg: &Msg) -> bool {
    let Msg::Press(press) = msg else {
        return false;
    };
    match press {
        Press::LoadTicked
        | Press::Load
        | Press::LoadRow(..)
        | Press::LoadWithPassphrase
        | Press::PassLoad
        | Press::ExportGo
        | Press::OpenWallet
        | Press::Edit
        | Press::AddKind(2 | 3) => true,
        Press::Add => matches!(state.place.category, 2 | 3),
        _ => false,
    }
}

/// The page is left: no secret on show, nothing chosen; a form being typed is kept, off the
/// screen, until a lock (A13).
fn leave(state: &mut State) {
    state.hide_secrets();
    // What was asked on the record left goes with it: the Load sheet, the sheet of seeds with no
    // passphrase and a load under way. A passphrase typed for a key's load is kept, off the
    // screen, until a lock (A13): keys go to it only on that key's own page (`prompt_shown`).
    state.loads.leave();
    state.forms.trim = None;
    // The record waiting at its dialog (wiped) and the wait for an unlock or a creation go: the
    // person presses the row again. The Hide that follows closes the sheets.
    state.copy.wait = None;
    state.copy.sent = None;
    // The key file's ⋮ menu and a put asked for: no secret is held there.
    state.key.drop_all();
    state.rekey.close();
    state.place.saving = false;
    state.saving.ask = None;
    state.secrets.notes.hide();
    // A form kept stays put over the item, so no secret of the record shows beside it on return.
    let form_kept = state.forms.form.is_some();
    let p = &mut state.place;
    p.up = std::mem::take(&mut p.away) && p.up;
    p.item = None;
    p.forget_query();
    p.typing = false;
    p.aside = form_kept;
}

/// A vault was kept: its tab, and its page.
fn opened(state: &mut State, id: VaultId, name: Text, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let at = tab(state, id, name);
    shown(state, at, cx)
}

/// The vault's tab among the open ones, added where it has none: its place.
fn tab(state: &mut State, id: VaultId, name: Text) -> usize {
    let p = &mut state.place;
    match p.each.iter().position(|e| e.0 == id) {
        Some(at) => {
            p.each[at].1 = name;
            at
        }
        None => {
            p.each.push((id, name));
            p.each.len() - 1
        }
    }
}

/// The `at`th vault's page is up, at its first kind, with nothing chosen; or on the form of that
/// vault kept when the page was left (A13), where it was opened. A form filled from a record names
/// it by its place, so it is kept only while the vault is as it was; where something was typed in
/// it, its going is said, and so is that of another vault's form.
fn shown(state: &mut State, at: usize, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    state.hide_secrets();
    state.loads.put_aside();
    let id = state.place.each.get(at).map(|e| e.0);
    let form = state.forms.form.as_ref().filter(|f| Some(f.vault) == id);
    let stale = form.is_some_and(|f| f.stale(cx.view.vaults.open()));
    let changed = stale && form.is_some_and(|f| f.typed);
    let kept = form
        .filter(|_| !stale)
        .map(|f| (kinds::kind_of(f.kind), f.record));
    if stale {
        state.end_form(None);
    } else if kept.is_none() {
        state.drop_form(None);
    }
    state.forms.trim = None;
    state.secrets.notes.hide();
    // A name's form is over the list; an entry's or a note's over its record.
    let (category, item) = match kept {
        Some((Some(k), record)) => (k, record),
        _ => (0, None),
    };
    let p = &mut state.place;
    p.at = at;
    p.up = true;
    p.category = category;
    p.item = item;
    p.forget_query();
    p.typing = false;
    p.aside = kept.is_some();
    if changed {
        Effects::none().note(crate::said::Said::SaveChanged)
    } else {
        Effects::none()
    }
}

fn closed(state: &mut State, id: VaultId) {
    let was = state.current();
    if state.stick.save.as_ref().is_some_and(|s| s.vault == id) {
        state.stick.close();
    }
    state.key.drop_vault(id);
    if state
        .saving
        .ask
        .as_ref()
        .is_some_and(|a| a.save.vault == id)
    {
        state.saving.ask = None;
    }
    if state.rekey.up.as_ref().is_some_and(|u| u.vault == id) {
        state.rekey.close();
    }
    state.hide_secrets();
    // The Load sheet and the sheet of seeds that name a record of the vault closed, a load of it
    // and a passphrase typed for a key of it go with it; another vault's are kept (A13).
    state.loads.drop_vault(id);
    state.loads.put_aside();
    // So does the KeePass export's prompt for one of its entries.
    state.export.drop_vault(id);
    if state.forms.form.as_ref().is_some_and(|f| f.vault == id) {
        state.drop_form(None);
    }
    if state.forms.trim.as_ref().is_some_and(|t| t.vault == id) {
        state.forms.trim = None;
    }
    let p = &mut state.place;
    p.each.retain(|e| e.0 != id);
    if p.each.is_empty() {
        leave(state);
        state.place.at = 0;
        return;
    }
    // The vault shown stays shown where it is still open, at its new place; else the first.
    p.at = was
        .filter(|w| *w != id)
        .and_then(|w| p.each.iter().position(|e| e.0 == w))
        .unwrap_or(0);
    p.item = None;
    p.category = 0;
}

/// The fingerprint and word count of each key record of the vault shown, worked out once for
/// each version of the vault: a PBKDF2 and two curve multiplications a key.
fn find(state: &mut State, cx: &Ctx<'_>) {
    let Some(id) = state.current() else {
        state.place.found = Found::default();
        return;
    };
    let store = cx.view.vaults.open();
    let version = store.version(id);
    if state.place.found.vault == Some((id, version)) {
        return;
    }
    let mut keys = Vec::new();
    let mut with_wallet = Vec::new();
    let mut seedqr = Vec::new();
    // The vault's wallets, parsed once for this version of the vault: what each is, to tell one
    // the session holds, and the fingerprints they name.
    let policies: Vec<_> = store
        .records(id)
        .of(kind::WALLET)
        .filter_map(|(i, w)| Some((i, w.public_text(faraday_vault::records::field::WALLET)?)))
        .filter_map(|(i, t)| Some((i, faraday_intake::wallet::read_wallet(cx.compute, t).ok()?)))
        .collect();
    let wallets: Vec<_> = policies
        .iter()
        .flat_map(|(_, p)| {
            p.keys()
                .iter()
                .filter_map(|k| k.fingerprint())
                .collect::<Vec<_>>()
        })
        .collect();
    let same = policies.iter().map(|(i, p)| (*i, p.same_text())).collect();
    for (i, r) in store.records(id).of(kind::KEY) {
        let Some((fp, master)) = key_identity(cx.compute, cx.view.mode.network, r) else {
            continue;
        };
        if wallets.contains(&fp) {
            with_wallet.push(i);
        }
        let words = store.record_word_count(cx.compute, r);
        if matches!(words, Some(12 | 24))
            && store.record_language(cx.compute, r) == Some(faraday_bip::bip39::Language::English)
        {
            seedqr.push(i);
        }
        keys.push((i, Text::formatted(format_args!("{fp}")), words, master));
    }
    // Two Ed25519 public keys each, so once for each version of the vault.
    let gpg = store
        .records(id)
        .of(kind::GPG)
        .filter_map(|(i, r)| {
            let facts = faraday_keys::vault::gpg_facts(r)?;
            let end = u64::from(facts.created) + u64::from(facts.expiry);
            Some((i, (facts.expiry > 0).then_some(end)))
        })
        .collect();
    state.place.found = Found {
        vault: Some((id, version)),
        keys,
        with_wallet,
        seedqr,
        gpg,
        same,
    };
    follow(state, id, cx);
}

/// Costs what [`find`] costs. A lock stopped: what it wrote into the vault shown before it sealed
/// anything (the nonce history) may have moved the records. The page is read again, and a record's
/// page goes back to the list, or on with its key where a passphrase is typed for that key.
fn stopped(state: &mut State, cx: &Ctx<'_>) {
    let read = state.place.found.vault;
    let asked = state.prompt_shown();
    find(state, cx);
    if state.place.found.vault == read {
        return;
    }
    state.hide_secrets();
    let prompt = state.loads.prompt.as_ref();
    state.place.item = prompt.filter(|p| asked && !p.for_wallet).map(|p| p.record);
}

/// The vault shown was read at a new version: a passphrase kept off the screen for one of its
/// records (A13) names it by its place, which may have moved. A key's goes on to where the key
/// is now, and goes where it is no more; the KeePass export's goes where another entry stands.
fn follow(state: &mut State, id: VaultId, cx: &Ctx<'_>) {
    let found = &state.place.found;
    let version = cx.view.vaults.open().version(id);
    if let Some((p, key)) = state
        .loads
        .prompt
        .as_mut()
        .filter(|p| p.vault == id)
        .and_then(|p| p.key.map(|key| (p, key)))
    {
        // A record of the key with no words loads nothing: the passphrase is never given to it.
        match found.keys.iter().find(|k| k.3 == key && k.2.is_some()) {
            Some(k) => (p.record, p.version) = (k.0, version),
            None => state.loads.prompt = None,
        }
    }
    let records = cx.view.vaults.open().records(id);
    if state.export.prompt.as_ref().is_some_and(|p| {
        p.vault == id && export::title_of(records.get(p.record)).as_ref() != Some(&p.title)
    }) {
        state.export.drop_vault(id);
    }
}

fn pressed(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // Any press on the page means it was reached another way than the unlock or creation an item
    // waited for.
    state.copy.wait = None;
    match press {
        Press::Tab(i) => {
            state.rekey.close();
            if i < state.place.each.len() {
                let fx = shown(state, i, cx);
                find(state, cx);
                return fx;
            }
        }
        Press::Kind(k) => {
            if k < kinds::KINDS.len() {
                state.drop_form(Some(cx));
                state.hide_secrets();
                state.loads.put_aside();
                state.place.category = k;
                state.place.item = None;
                state.place.typing = false;
                if k == 3 {
                    return ask_notes(state);
                }
            }
        }
        Press::Item(i) => {
            if let Some((vault, record)) = choose(state, i, cx) {
                return Effects::none().out(Out::OpenGpg(vault, record));
            }
            if let Some((vault, owner)) = secure_boot_chosen(state, i, cx) {
                return Effects::none().out(Out::OpenSecureBoot(vault, owner));
            }
            // A record's page opens at its top, whichever record was open last; its list keeps
            // its own place under it.
            if state.place.item == Some(i) {
                return Effects::none().view(faraday_kernel::ViewOrder::Top(crate::ITEM_SCROLL));
            }
        }
        Press::ItemBack => {
            state.drop_form(Some(cx));
            state.hide_secrets();
            state.loads.put_aside();
            state.place.item = None;
        }
        Press::Eye(which) => return eye(state, which),
        Press::SeedQr => return crate::seedqr::press(state, cx),
        Press::SetTime => return Effects::none().out(Out::SetTime),
        // The app's Lock: the product's root sends the press to the power feature.
        Press::Lock => {}
        Press::OpenCodes => return Effects::none().out(Out::OpenCodes),
        Press::RestoreGpg => return Effects::none().out(Out::RestoreGpg),
        Press::Search => {
            if kinds::searchable(state.place.category) {
                state.place.typing = true;
            }
        }
        Press::SearchAt(p) => {
            if kinds::searchable(state.place.category) {
                state.place.typing = true;
                let _ = faraday_text_field::update(
                    &mut state.place.query,
                    faraday_text_field::Msg::Press(p),
                    cx,
                );
            }
        }
        Press::SearchKey(t) | Press::FormKey(t) | Press::PassKey(t) => {
            return typed(state, t.key, t.by.into(), cx);
        }
        away @ (Press::SearchClear | Press::SearchAway) => {
            if away == Press::SearchAway {
                state.place.typing = false;
            }
            state.place.forget_query();
            state.place.item = None;
            state.hide_secrets();
            state.loads.put_aside();
        }
        Press::Back => leave(state),
        Press::SaveKey(key, fp, with) => return saving::key(state, (key, fp, with), cx),
        Press::SaveWallet(wallet) => return saving::wallet(state, wallet),
        Press::KeepTick(k) => saving::tick(state, k),
        Press::KeepSave => return saving::go(state),
        Press::KeepCancel => state.saving.ask = None,
        Press::CopyTo | Press::MoveTo => {
            copy::open(state, matches!(press, Press::MoveTo), cx);
            return copy::rows_short(state);
        }
        Press::CopyPick(n) => return copy::pick(state, n, cx),
        Press::CopyKeep(k) => {
            copy::keep(state, k, cx);
            return copy::rows_short(state);
        }
        Press::CopyGo => return copy::go(state, cx),
        Press::CopyCancel => copy::close(state),
        Press::SaveAlsoContinue => return copy::save_also(state, true, cx),
        Press::SaveAlsoCancel => return copy::save_also(state, false, cx),
        Press::SaveToStick => {
            if let Some(said) = stick::withheld(state, cx) {
                return Effects::none().note(said);
            }
            return stick::open(state, cx);
        }
        Press::SaveTick(k) => stick::tick(state, k),
        Press::SaveGo => return stick::go(state, cx),
        Press::SaveHold => {
            if state.stick.save.as_ref().is_some_and(|s| s.asking) {
                return stick::write(state, cx);
            }
        }
        Press::SaveCancel => state.stick.close(),
        Press::More => key_file::ask(state, cx),
        Press::KeyAsk => key_file::key_ask(state, cx),
        Press::KeyMake => return key_file::make(state, cx),
        Press::KeyHold => return key_file::hold(state, cx),
        Press::KeyChoose => key_file::choose(state, cx),
        Press::KeyRemove => return key_file::remove(state, cx),
        Press::KeyCancel => key_file::cancel(state),
        Press::KeyPick(file, name) => return key_file::pick(state, file, name, cx),
        Press::ExportKdbx => export::open(state, cx),
        // The prompt takes a press only on its entry's own page, where it is drawn (A13).
        Press::ExportGo | Press::ExportCancel if !state.export_shown() => {}
        Press::ExportGo => return export::go(state, cx),
        Press::ExportCancel => export::cancel(state),
        Press::ChangePassphrase => rekey::ask_passphrase(state, cx),
        Press::MemoryAsk => return rekey::ask_memory(state, cx),
        Press::RekeyPass(p) => rekey::pass(state, p, cx),
        Press::RekeyKey(t) => return rekey::typed(state, t.key, t.by.into(), cx),
        Press::RekeySave => return rekey::save(state, cx),
        Press::RekeyCancel => state.rekey.close(),
        Press::MemoryStep(k) => return rekey::step(state, k),
        Press::MemoryHere => rekey::tick(state, None),
        Press::MemoryMachine(k) => rekey::tick(state, Some(k)),
        // The typed passphrase of the export is the prompt's; any other is a load's.
        Press::Pass(p) if state.export_shown() => export::pass(state, p, cx),
        Press::Add
        | Press::AddKind(_)
        | Press::Edit
        | Press::Rename
        | Press::FormFocus(_)
        | Press::FormName(..)
        | Press::FormEye
        | Press::FormSave
        | Press::FormCancel
        | Press::HoldDelete
        | Press::ToggleLoad
        | Press::TrimAsk(_)
        | Press::TrimGo
        | Press::TrimCancel => return editing::pressed(state, press, cx),
        Press::LoadTick(_)
        | Press::LoadPassphrase(..)
        | Press::LoadTickAll
        | Press::LoadTicked
        | Press::LoadNotNow
        | Press::Load
        | Press::LoadRow(..)
        | Press::LoadWithPassphrase
        | Press::Pass(_)
        | Press::PassLoad
        | Press::PassCancel
        | Press::PassOther
        | Press::SeedPick(_)
        | Press::OpenKey
        | Press::BackUp
        | Press::Convert
        | Press::OpenWallet => {
            // Something is put over the page: no secret stays on show under it.
            state.hide_secrets();
            return loading::pressed(state, press, cx);
        }
    }
    Effects::none()
}

/// Notes is up: the first line of each note waits for the device check, as the eye does.
fn ask_notes(state: &mut State) -> Effects<Msg, Out> {
    let notes = &mut state.secrets.notes;
    if notes.is_open(()) || notes.asked(()) {
        return Effects::none();
    }
    match notes.press(()) {
        Some(gate) => Effects::none().out(Out::Reveal(gate)),
        None => Effects::none(),
    }
}

/// A record's page, only for a record of the kind shown. Returns the vault and record when the
/// page opened is a GPG key's, whose own page the parent shows (`Out::OpenGpg`).
fn choose(state: &mut State, i: usize, cx: &Ctx<'_>) -> Option<(VaultId, usize)> {
    let id = state.current()?;
    let store = cx.view.vaults.open();
    let fits = store
        .records(id)
        .get(i)
        .and_then(|r| kinds::kind_of(r.kind()))
        == Some(state.place.category);
    if !fits {
        return None;
    }
    // Another record's page: nothing of the last is kept on show.
    state.hide_secrets();
    state.loads.put_aside();
    state.drop_form(Some(cx));
    state.place.item = Some(i);
    state.place.typing = false;
    let is_key = store
        .records(id)
        .get(i)
        .is_some_and(|r| r.kind() == faraday_vault::records::kind::GPG);
    is_key.then_some((id, i))
}

/// The vault and owner GUID of the Secure Boot record whose page `choose` just opened at `i`, for
/// the sheet that comes over it (`main`'s `secure_boot_rows`, drawn on the record's page).
fn secure_boot_chosen(state: &State, i: usize, cx: &Ctx<'_>) -> Option<(VaultId, [u8; 16])> {
    let id = state.current()?;
    if state.place.item != Some(i) {
        return None;
    }
    let store = cx.view.vaults.open();
    let records = store.records(id);
    let r = records.get(i)?;
    if r.kind() != faraday_vault::records::kind::SECURE_BOOT {
        return None;
    }
    let owner = r.public(faraday_keys::vault::sb_field::OWNER)?;
    Some((id, owner.try_into().ok()?))
}

/// The eye of one secret: hidden at once where it is on show; otherwise the press waits for the
/// device check (a capture or remote device held shows nothing, `main`'s `device_holds`), and the
/// secret comes on the answer to that ask. It opens only on the selected record's own page, and
/// never while a
/// form, a prompt, saving or signing is up.
fn eye(state: &mut State, which: Secret) -> Effects<Msg, Out> {
    let (Some(id), Some(i)) = (state.current(), state.place.item) else {
        return Effects::none();
    };
    if !state.secrets_allowed(i) {
        return Effects::none();
    }
    let k = (id, i, which);
    if state.secrets.is_shown(id, i, which) || state.secrets.eyes.is_open(k) {
        state.secrets.shut(k);
        return Effects::none();
    }
    match state.secrets.eyes.press(k) {
        Some(gate) => Effects::none().out(Out::Reveal(gate)),
        None => Effects::none(),
    }
}

/// The device check's answer, handed to the part whose ask it answers (each mints gates in its
/// own slot, so at most one opens): an eye, the notes' first lines, the form's eye or Show
/// SeedQR.
fn answered(
    state: &mut State,
    answer: faraday_kernel::reveal::Answer,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if let Some(k) = state.secrets.eyes.answer(answer) {
        let fx = revealed(state, k, cx);
        // Where nothing came on show (the page moved on, the field is gone), the eye shuts again.
        if !state.secrets.is_shown(k.0, k.1, k.2) {
            state.secrets.shut(k);
        }
        return fx;
    }
    if state.secrets.notes.answer(answer).is_some() {
        if !(state.is_up() && state.place.category == 3) {
            state.secrets.notes.forget();
        }
        return Effects::none();
    }
    if state.secrets.form.answer(answer).is_some() {
        let up = state.is_up();
        match state.forms.form.as_mut().filter(|f| up && !f.eye_open()) {
            Some(f) => f.toggle_eye(cx),
            None => state.secrets.form.forget(),
        }
        return Effects::none();
    }
    crate::seedqr::answered(state, answer, cx)
}

/// The secret of an eye the device check answered put on show, if the page is still where the
/// press was.
fn revealed(
    state: &mut State,
    (vault, record, which): (VaultId, usize, Secret),
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    struct Asked {
        vault: VaultId,
        record: usize,
        which: Secret,
    }
    let w = Asked {
        vault,
        record,
        which,
    };
    if state.current() != Some(w.vault) || !state.secrets_allowed(w.record) {
        return Effects::none();
    }
    let store = cx.view.vaults.open();
    let Some(r) = store.records(w.vault).get(w.record) else {
        return Effects::none();
    };
    let Some((number, part)) = w.which.of(r.kind()) else {
        return Effects::none();
    };
    if w.which == Secret::TotpQr {
        return code_row::show_as_qr(state, (w.vault, w.record), cx);
    }
    // A key's words cost a parse and are worked out once and held while shown; every other
    // secret is a flag, its text lent from the vault each frame it is drawn.
    let made = if w.which == Secret::Words {
        let words = store.reveal(
            cx.compute,
            w.vault,
            w.record,
            number,
            Reveal::VaultEntry(part),
        );
        let text: &str = &words;
        if text.is_empty() {
            return Effects::none();
        }
        Some(SecretText::of(text))
    } else {
        if store
            .lend(w.vault, w.record, number, Reveal::VaultLent(part))
            .is_empty()
        {
            return Effects::none();
        }
        None
    };
    state.secrets.shown.push(Shown {
        vault: w.vault,
        record: w.record,
        which: w.which,
        made,
    });
    Effects::none()
}

/// A key typed in the search box. Every change to the query drops the chosen item.
fn typed(
    state: &mut State,
    key: Key,
    by: faraday_pass_field::By,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    // Change passphrase or Memory up over the page takes every key.
    if state.is_up() && state.rekey.up.is_some() {
        return rekey::typed(state, key, by, cx);
    }
    // A form up over the page takes every key.
    if state.is_up() && state.forms.form.is_some() {
        return editing::typed(state, key, cx);
    }
    // The export's passphrase takes the keys, by its own rule; Enter goes on.
    if state.export_shown() {
        return export::typed(state, key, by, cx);
    }
    // A passphrase being typed for a load takes the keys, by its own rule; Enter loads.
    if (state.is_up() || state.seeds_asked()) && state.prompt_shown() {
        if key == Key::Enter {
            return loading::pressed(state, Press::PassLoad, cx);
        }
        if let Some(prompt) = state.loads.prompt.as_mut() {
            let first = faraday_pass_field::Msg::Press(faraday_pass_field::Press::Box(
                faraday_pass_field::Which::First,
            ));
            let _ = faraday_pass_field::update(&mut prompt.pass, first, cx);
            let _ = faraday_pass_field::update(
                &mut prompt.pass,
                faraday_pass_field::Msg::Key(key, by),
                cx,
            );
        }
        return Effects::none();
    }
    if !state.place.typing || !state.is_up() {
        return Effects::none();
    }
    let changed = match key {
        Key::Enter | Key::Escape => {
            state.place.typing = false;
            false
        }
        key => {
            let _ = faraday_text_field::update(
                &mut state.place.query,
                faraday_text_field::Msg::Key(key),
                cx,
            );
            state.place.query.last() == faraday_text_field::Last::Typed
        }
    };
    if changed {
        state.place.item = None;
        state.hide_secrets();
    }
    Effects::none()
}

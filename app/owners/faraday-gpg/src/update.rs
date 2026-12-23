use faraday_codec::qr::{Ecc, Payload, encode};
use faraday_crypto::Zeroizing;
use faraday_kernel::session::{Admit, Draw, NoRandomness, PublicFile, PutOutbox};
use faraday_kernel::shared::session::ReadFile;
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::vaults::{GpgChange, GpgEdit, GpgRefusal, Put, PutRefusal};
use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, FileId, Notice, Public, ScanFor, Ticket, View,
    vaults,
};
use faraday_keys::session::{Part, Reveal};
use faraday_keys::vault::{IntoRecord, VaultId, gpg_facts, gpg_field};
use faraday_pgp::{Armor, Reason, armor};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_vault::records::kind;

use crate::make::{self, DRAW_LEN, Making, On};
use crate::msg::{Offer, Which};
use crate::rules::{self, Unusable};
use crate::sheet::Sheet;
use crate::sign::{self, Page, Run, Written};
use crate::state::{Paperkey, Revoking};
use crate::told::Told;
use crate::{Gpg, Msg, Out, Press, State};
use faraday_paperkey::Fault;
use faraday_paperkey::Live;

/// Why a message is refused before `update` sees it. Public: no key, no line.
#[derive(Public, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing to restore: no public key was chosen first.
    NoRestore,
    /// A key is needed and none is shown.
    NoKey,
    /// Practice makes no secrets: no key is restored in it (`main`'s `steps.rs:2384`).
    Practice,
    /// The self-test has not passed.
    SelfTest,
    /// This computer's clock is not known: no signature is made without it.
    NoClock,
    /// Renew needs the new term chosen first.
    ChooseTerm,
    /// The clock is before the key's last signature (GnuPG's "Time conflict").
    TimeConflict,
    /// The key was revoked at this time: it renews nothing.
    Revoked(u32),
    /// Practice and the Demo make no key: they keep no real secret.
    MakesNoKey,
    /// Make the key with neither a name nor an email: GnuPG refuses an empty user ID (F32).
    NoName,
    /// The key shown was made here and waits for its backup: it neither signs, renews nor shows
    /// its paperkey until the backup flow has written it (F32).
    WaitsForBackup,
}

impl Feature for Gpg {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(press) => pressed(state, press, cx),
            Msg::Show(vault, record) => {
                show(state, vault, record, cx);
                Effects::none()
            }
            Msg::Revealed(answer) => cleared(state, answer, cx),
            Msg::Key(key) => {
                typed(state, key, cx);
                Effects::none()
            }
            Msg::Begin(file, names) => {
                begin(state, &file, names);
                Effects::none()
            }
            // Only the scan this feature asked for is answered; another, or a late one, is not.
            Msg::Code(text) => {
                if let Some(live) = state.restore.as_mut()
                    && live.code_asked()
                {
                    live.code(text.as_str().as_bytes());
                }
                Effects::none()
            }
            Msg::Choose(id, names) => choose(state, id, names),
            Msg::Chosen(ticket, names, read) => {
                if !state.begins.take(ticket) {
                    return Effects::none();
                }
                match read {
                    Ok(file) => begin(state, file.expose(), names),
                    Err(()) => {
                        end_restore(state);
                        state.names = names;
                        state.begin_fault = Some(Fault::FileGone);
                    }
                }
                Effects::none()
            }
            Msg::Sheet(names) => open_sheet(state, names, cx),
            Msg::Peeked(ticket, id, read) => {
                if let Some(sheet) = state.sheet.as_mut()
                    && sheet.listing == ticket
                    && sheet.pending.contains(&id)
                {
                    match read {
                        Ok(bytes) => sheet.read(id, bytes.expose(), cx.view.session.inbox()),
                        Err(()) => sheet.pending.retain(|p| *p != id),
                    }
                }
                Effects::none()
            }
            Msg::Kept(ticket, done) => kept(state, ticket, done),
            Msg::Edited(which, done) => edited(state, which, done, cx),
            Msg::Placed(Offer { name, renewed }, done) => {
                let medium = cx.view.facts.medium;
                Effects::none().note(match done {
                    Ok(_) if renewed => Told::Renewed(name, medium),
                    Ok(_) => Told::Waits(name, medium),
                    Err(why) => Told::NotOut(why),
                })
            }
            Msg::Listed(ticket, id, read) => listed(state, ticket, id, read, cx),
            Msg::Read(ticket, name, hash, read) => signed_read(state, ticket, name, hash, read, cx),
            Msg::Put(ticket, at, went) => put(state, ticket, at, went, cx),
            Msg::TimeBack => time_back(state),
            Msg::Backups(backups) => {
                state.backups = backups;
                Effects::none()
            }
            Msg::Make(names) => {
                open_make(state, names);
                Effects::none()
            }
            Msg::Drew(ticket, drew) => drew_for_key(state, ticket, drew, cx),
            Msg::Stored(ticket, done) => stored(state, ticket, done, cx),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // The page is no longer shown: no key shown (the runtime's Hide that follows takes
            // the paperkey off); the lines typed for a restore are kept until a lock (A13). The trip to Set the time that **Sign with
            // {key}** asked keeps the key shown and its sheet (F63); any other leaving, and the
            // next one, ends them.
            Notice::Left => {
                let away = std::mem::take(&mut state.away);
                // An answer to an eye asked before the page was left opens nothing.
                state.reveal.forget();
                state.begins.forget();
                state.term = None;
                state.revoking = None;
                close_sheet(state);
                state.kept = None;
                // A save of the restored key asked and not answered is given up with the page:
                // its answer is dropped, and the lines stay for the next press.
                state.keeps.forget();
                state.keeping = None;
                // Make a key's form stays, as a restore's lines do; the randomness asked for it
                // is given up, so no key is made while the page is not shown. A save asked goes
                // on: its answer tells the key made apart.
                state.draws.forget();
                if !(away && set_aside(state)) {
                    end_sign(state);
                    state.shown = None;
                }
            }
            // Secrets off the screen now; what was typed stays (the lines are held for the
            // person, not shown).
            // An ask out stays: the Devices sheet that asks hides the page under it.
            Notice::Hide => {
                *state.paperkey = None;
                state.reveal.hide();
                if let Some(page) = state.sign.as_mut() {
                    page.shown.clear();
                }
            }
            // A vault's records changed or it closed: the places in it may have moved.
            Notice::Shared(Changed::Vaults(
                vaults::Changed::Edited(id) | vaults::Changed::Closed(id),
            )) => {
                if state.shown.is_some_and(|(v, _)| v == *id) {
                    *state.paperkey = None;
                    state.reveal.forget();
                    // The place the page was opened for may have moved: it is opened again.
                    end_sign(state);
                    if matches!(
                        notice,
                        Notice::Shared(Changed::Vaults(vaults::Changed::Closed(_)))
                    ) {
                        state.shown = None;
                        state.term = None;
                        state.revoking = None;
                    }
                }
            }
            // A file came to the Inbox or went from it: the signing page lists it, or forgets it.
            Notice::Shared(Changed::Session(session::Changed::FileCame(id))) => {
                return file_came(state, *id, cx);
            }
            Notice::Shared(Changed::Session(session::Changed::FileGone(id))) => {
                if let Some(page) = state.sign.as_mut() {
                    page.gone(*id);
                    page.listed_all(cx.view.session.inbox());
                }
            }
            Notice::Shared(_) | Notice::Facts(FactsChanged::Time) | Notice::Facts(_) => {}
            Notice::LockStopped => return stopped(state, cx),
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::Eye) => {
                if state.shown.is_none() {
                    Some(Refusal::NoKey)
                } else if waits_for_backup(state, view) {
                    Some(Refusal::WaitsForBackup)
                } else {
                    None
                }
            }
            Msg::Press(Press::Sign) => {
                if state.shown.is_none() {
                    Some(Refusal::NoKey)
                } else if waits(state, view) {
                    Some(Refusal::WaitsForBackup)
                } else if view.clock.known().is_none() {
                    Some(Refusal::NoClock)
                } else {
                    None
                }
            }
            Msg::Press(Press::Term(_)) => state.shown.is_none().then_some(Refusal::NoKey),
            Msg::Press(Press::KeepRevocation) => state.shown.is_none().then_some(Refusal::NoKey),
            // A key that keeps no revocation has one made first, which needs a clock.
            Msg::Press(Press::ExportRevocation) => match shown_key(state, view) {
                None => Some(Refusal::NoKey),
                Some((_, _, r))
                    if !r.has(gpg_field::REVOCATION) && view.clock.known().is_none() =>
                {
                    Some(Refusal::NoClock)
                }
                Some(_) => None,
            },
            // Enter in the description makes the revocation as the button does.
            Msg::Press(Press::Key(t))
                if matches!(t.key, Key::Enter) && state.revoking.is_some() =>
            {
                if state.shown.is_none() {
                    Some(Refusal::NoKey)
                } else if view.clock.known().is_none() {
                    Some(Refusal::NoClock)
                } else {
                    None
                }
            }
            Msg::Press(Press::MakeRevocation | Press::MakeTheRevocation) => {
                if state.shown.is_none() {
                    Some(Refusal::NoKey)
                } else if view.clock.known().is_none() {
                    Some(Refusal::NoClock)
                } else {
                    None
                }
            }
            Msg::Press(Press::MarkRevoked) => {
                if state.shown.is_none() {
                    Some(Refusal::NoKey)
                } else if view.clock.known().is_none() {
                    Some(Refusal::NoClock)
                } else {
                    None
                }
            }
            Msg::Press(Press::Renew) => renew_refusal(state, view),
            Msg::Press(Press::Scan) => {
                if view.mode.practice {
                    Some(Refusal::Practice)
                } else if state.restore.is_none() {
                    Some(Refusal::NoRestore)
                } else {
                    None
                }
            }
            Msg::Press(Press::Next | Press::Again(_) | Press::Restore) => {
                if state.restore.is_none() {
                    Some(Refusal::NoRestore)
                } else if matches!(msg, Msg::Press(Press::Restore)) && !self_tested(view) {
                    Some(Refusal::SelfTest)
                } else {
                    None
                }
            }
            Msg::Begin(..) | Msg::Choose(..) | Msg::Press(Press::Pick(_) | Press::ScanPublic) => {
                view.mode.practice.then_some(Refusal::Practice)
            }
            Msg::Make(_) => make_refusal(None, view),
            Msg::Press(Press::MakeKey) => make_refusal(state.making.as_ref(), view),
            // Enter in the name or the email makes the key as the button does.
            Msg::Press(Press::NameKey(t) | Press::EmailKey(t))
                if matches!(t.key, Key::Enter) && state.making.is_some() =>
            {
                make_refusal(state.making.as_ref(), view)
            }
            Msg::Press(
                Press::Back
                | Press::PickCancel
                | Press::Tick(_)
                | Press::TickAll
                | Press::ShowText(_)
                | Press::SignSheet
                | Press::SignCancel
                | Press::SignHold
                | Press::SetTime
                | Press::Reason(_)
                | Press::RevocationCancel
                | Press::Key(_)
                | Press::Line
                | Press::LineKey(_)
                | Press::LineAt(_)
                | Press::Name
                | Press::NameKey(_)
                | Press::NameAt(_)
                | Press::Email
                | Press::EmailKey(_)
                | Press::EmailAt(_)
                | Press::MakeTerm(_)
                | Press::MakeCancel
                | Press::ExportPublic
                | Press::PublicCode
                | Press::Backup
                | Press::SignatureCode(_),
            ) => None,
            Msg::Show(..)
            | Msg::Revealed(_)
            | Msg::Key(_)
            | Msg::Code(_)
            | Msg::Edited(..)
            | Msg::Placed(..)
            | Msg::Chosen(..)
            | Msg::Listed(..)
            | Msg::Read(..)
            | Msg::Put(..)
            | Msg::Sheet(_)
            | Msg::Peeked(..)
            | Msg::Kept(..)
            | Msg::TimeBack
            | Msg::Backups(_)
            | Msg::Drew(..)
            | Msg::Stored(..) => None,
        }
    }
}

/// Costs two Ed25519 public keys, and as much for each GPG key of the vault where the one shown
/// moved. A lock stopped: what it wrote into the vault before it sealed anything (the nonce
/// history) may have moved the records. The key shown is found again by its fingerprint, with the
/// term or the reason given for it; one no longer there takes its page with it, which is said.
fn stopped(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((vault, record)) = state.shown else {
        return Effects::none();
    };
    let records = cx.view.vaults.open().records(vault);
    let is = |r| gpg_facts(r).is_some_and(|f| Some(f.fingerprint) == state.key);
    if records.get(record).is_some_and(is) {
        return Effects::none();
    }
    let now = records.of(kind::GPG).find(|(_, r)| is(*r)).map(|(i, _)| i);
    end_sign(state);
    *state.paperkey = None;
    state.reveal.forget();
    state.shown = now.map(|i| (vault, i));
    if now.is_some() {
        return Effects::none();
    }
    state.term = None;
    state.revoking = None;
    Effects::none().note(Told::Refused(GpgRefusal::NoRecord))
}

/// Costs two Ed25519 public keys. A key is shown: a paperkey made for another key goes.
fn show(state: &mut State, vault: VaultId, record: usize, cx: &Ctx<'_>) {
    let records = cx.view.vaults.open().records(vault);
    let Some(r) = records.get(record).filter(|r| r.kind() == kind::GPG) else {
        return;
    };
    let key = gpg_facts(r).map(|f| f.fingerprint);
    if state.shown != Some((vault, record)) {
        end_sign(state);
        *state.paperkey = None;
        state.reveal.forget();
        state.term = None;
        state.revoking = None;
    }
    state.shown = Some((vault, record));
    state.key = key;
}

/// `edit` of the key shown, by its place and its fingerprint as its page was opened.
fn edit_of(state: &State, edit: GpgChange) -> Option<GpgEdit> {
    let (vault, record) = state.shown?;
    Some(GpgEdit {
        vault,
        record,
        fingerprint: state.key?,
        edit,
    })
}

fn pressed(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // Only Set the time on the sheet makes the next leaving a trip there and back.
    state.away = false;
    match press {
        Press::Back => {
            // As leaving the page: no paperkey, no signing page, no lines typed. A key's page
            // goes back to its item's; a restore with no key shown only ends.
            let was_key = state.shown.is_some();
            *state.paperkey = None;
            end_sign(state);
            state.begins.forget();
            state.shown = None;
            state.reveal.forget();
            state.term = None;
            state.revoking = None;
            end_restore(state);
            close_sheet(state);
            state.kept = None;
            end_make(state);
            if was_key {
                Effects::none().out(Out::Back)
            } else {
                Effects::none()
            }
        }
        Press::Pick(k) => {
            let inbox = cx.view.session.inbox();
            let Some(id) = state.sheet.as_ref().and_then(|sh| sh.file(k, inbox)) else {
                return Effects::none();
            };
            close_sheet(state);
            Effects::none().out(Out::Restore(id))
        }
        Press::PickCancel => {
            close_sheet(state);
            Effects::none()
        }
        Press::ScanPublic => {
            close_sheet(state);
            Effects::none().out(Out::Scan(ScanFor::GpgPublic))
        }
        Press::Eye => {
            // On show, the eye closes it and asks nothing. Otherwise the device check is asked
            // each time; the new ask replaces the old, so a cancelled check never leaves a dead
            // one. Nothing is made before the answer.
            match state.reveal.press(()) {
                Some(gate) => Effects::none().out(Out::Reveal(gate)),
                None => {
                    *state.paperkey = None;
                    Effects::none()
                }
            }
        }
        Press::Sign => sign(state, cx),
        Press::Tick(k) => {
            if let Some(page) = state.sign.as_mut() {
                page.tick(k as usize, cx.view.session.inbox());
            }
            Effects::none()
        }
        Press::TickAll => {
            if let Some(page) = state.sign.as_mut() {
                page.tick_all(cx.view.session.inbox());
            }
            Effects::none()
        }
        Press::ShowText(k) => {
            if let Some(page) = state.sign.as_mut() {
                page.toggle_text(k as usize, cx.view.session.inbox());
            }
            Effects::none()
        }
        Press::SignSheet => {
            sign_sheet(state, cx);
            Effects::none()
        }
        Press::SignCancel => {
            if let Some(page) = state.sign.as_mut() {
                page.sheet = false;
            }
            Effects::none()
        }
        Press::SignHold => sign_hold(state, cx),
        Press::SetTime => {
            state.away = true;
            Effects::none().out(Out::SetTimeAndBack)
        }
        Press::Next => {
            if let Some(live) = state.restore.as_mut() {
                live.hand_in(false);
            }
            Effects::none()
        }
        Press::Again(n) => {
            if let Some(live) = state.restore.as_mut() {
                live.again(n);
            }
            Effects::none()
        }
        Press::Restore => restore(state, cx),
        Press::Scan => {
            if let Some(live) = state.restore.as_mut() {
                live.ask_code();
            }
            Effects::none().out(Out::Scan(ScanFor::Paperkey))
        }
        Press::Term(years) => {
            state.term = Some(years);
            Effects::none()
        }
        Press::Renew => renew(state, cx),
        Press::MarkRevoked => mark_revoked(state, cx),
        Press::KeepRevocation => keep_revocation(state, cx),
        Press::ExportRevocation => export_revocation(state, cx),
        Press::MakeRevocation => {
            state.revoking = Some(Revoking {
                reason: 0,
                text: faraday_port::Text::new(),
            });
            Effects::none()
        }
        Press::Reason(n) => {
            if let Some(r) = state.revoking.as_mut().filter(|_| n <= 3) {
                r.reason = n;
            }
            Effects::none()
        }
        Press::MakeTheRevocation => make_revocation(state, cx),
        Press::RevocationCancel => {
            state.revoking = None;
            Effects::none()
        }
        Press::Key(t) => typed_revoking(state, t.key, cx),
        Press::Line => Effects::none(),
        Press::LineKey(t) => {
            typed(state, t.key, cx);
            Effects::none()
        }
        Press::LineAt(p) => {
            if let Some(live) = state.restore.as_mut() {
                live.place(p, cx);
            }
            Effects::none()
        }
        Press::Name => focus(state, On::Name),
        Press::Email => focus(state, On::Email),
        Press::NameKey(t) => typed_making(state, On::Name, t.key, cx),
        Press::EmailKey(t) => typed_making(state, On::Email, t.key, cx),
        Press::NameAt(p) => placed(state, On::Name, p, cx),
        Press::EmailAt(p) => placed(state, On::Email, p, cx),
        Press::MakeTerm(years) => {
            if let Some(form) = state.making.as_mut() {
                form.years = years;
            }
            Effects::none()
        }
        Press::MakeKey => make_key(state, cx),
        Press::MakeCancel => {
            end_make(state);
            Effects::none()
        }
        Press::ExportPublic => export_public(state, cx),
        Press::PublicCode => public_code(state, cx),
        Press::Backup => match state.backup(&cx.view) {
            Some(backup) => Effects::none().out(Out::Backup(backup.fingerprint)),
            None => Effects::none(),
        },
        Press::SignatureCode(k) => {
            signature_code(state, k as usize, cx);
            Effects::none()
        }
    }
}

/// The stick gate (`docs/KEYS.md`, SECURITY-MODEL): a key is restored or made only where the
/// self-test passed and no stick is in the way. The one place this feature asks it.
fn keys_may_load(view: &View<'_>) -> bool {
    view.facts.may_load_keys()
}

/// The self-test has passed.
fn self_tested(view: &View<'_>) -> bool {
    matches!(view.facts.selftest, faraday_kernel::SelfTest::Passed)
}

/// Whether `msg` needs every stick out, so waits under the Pull sheet with one in: a paperkey's
/// scan, and a key restored or made, by its button or by Enter in the form. One refused for another reason says it first.
#[must_use]
pub fn waits_for_the_stick(state: &State, msg: &Msg, view: &View<'_>) -> bool {
    let needs = match msg {
        Msg::Make(_) | Msg::Press(Press::Scan | Press::Restore | Press::MakeKey) => true,
        Msg::Press(Press::NameKey(t) | Press::EmailKey(t)) => {
            matches!(t.key, Key::Enter) && state.making.is_some()
        }
        _ => false,
    };
    needs && <Gpg as Feature>::refuses(state, msg, view).is_none()
}

/// Why **Make a key** or **Make the key** is refused: in Practice and the Demo, which make no
/// key; before the self-test has passed; and, for the form `form`, with neither a name nor an email.
fn make_refusal(form: Option<&Making>, view: &View<'_>) -> Option<Refusal> {
    if view.mode.practice {
        Some(Refusal::MakesNoKey)
    } else if !self_tested(view) {
        Some(Refusal::SelfTest)
    } else if form.is_some_and(|f| f.user_id().is_empty()) {
        Some(Refusal::NoName)
    } else {
        None
    }
}

/// Costs two Ed25519 public keys, and only while a key made here waits. The key shown was made
/// here since the last lock and waits for its backup (F32).
fn waits_for_backup(state: &State, view: &View<'_>) -> bool {
    if state.unbacked.is_empty() {
        return false;
    }
    shown_key(state, view)
        .and_then(|(_, _, r)| gpg_facts(r))
        .is_some_and(|f| state.unbacked.contains(&f.fingerprint))
}

/// The key shown waits for its backup, so it neither signs nor renews (`main`'s `selected_waits`):
/// the flow that made it has a place not written, or it was made here since the last lock.
fn waits(state: &State, view: &View<'_>) -> bool {
    state.backup(view).is_some_and(|b| !b.all) || waits_for_backup(state, view)
}

/// The key shown's public file: its name, `{name}-{fp8}.asc`, and its armoured certificate.
fn public_file(state: &State, view: &View<'_>) -> Option<(faraday_port::Text, faraday_port::Text)> {
    let (_, _, r) = shown_key(state, view)?;
    let facts = gpg_facts(r)?;
    let cert = r.public(gpg_field::CERTIFICATE)?;
    let id = facts.user_ids.first().map_or("", |u| u.as_str());
    Some((
        faraday_pgp::public_file_name(id, &facts.fingerprint),
        faraday_port::Text::of(armor(Armor::PublicKey, cert).as_str()),
    ))
}

/// **Export public key**: the public key goes to the Outbox, unless a file of another kind has
/// its name, which is said (`main`'s `gpg_export`).
fn export_public(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((name, text)) = public_file(state, &cx.view) else {
        return Effects::none();
    };
    let taken = cx.view.session.outbox().iter().any(|f| {
        f.kind != session::FileKind::Gpg && f.name.as_str().eq_ignore_ascii_case(name.as_str())
    });
    if taken {
        return Effects::none().note(Told::Exists(name));
    }
    offer_public(name, &text, false)
}

/// The key's public file offered to the Outbox: the person is told of it when the Outbox answers.
fn offer_public(name: faraday_port::Text, text: &str, renewed: bool) -> Effects<Msg, Out> {
    let put = PutOutbox {
        name: name.clone(),
        bytes: Bytes::new(text.as_bytes().to_vec()),
        admit: Admit::Public(PublicFile::Gpg),
    };
    Effects::none().change(put, Offer { name, renewed }, Msg::Placed)
}

/// **Show as QR** for the key shown: its public key on the app's code sheet (`code.rs`).
fn public_code(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((file, text)) = public_file(state, &cx.view) else {
        return Effects::none();
    };
    let Some(facts) = shown_key(state, &cx.view).and_then(|(_, _, r)| gpg_facts(r)) else {
        return Effects::none();
    };
    let code = crate::code::public_key(&facts, &file, text);
    Effects::none().out(Out::PublicCode(Box::new(code)))
}

/// **Make a key** opens its form, empty, with GnuPG's term: the key shown, its signing page and a
/// restore are put away, as the page shows one of them at a time.
fn open_make(state: &mut State, names: Vec<(VaultId, faraday_port::Text)>) {
    *state.paperkey = None;
    state.reveal.forget();
    end_sign(state);
    state.shown = None;
    state.term = None;
    state.revoking = None;
    end_restore(state);
    close_sheet(state);
    state.kept = None;
    end_make(state);
    state.making = Some(Making::new(names));
}

/// The form goes, its fields wiped as they drop, and the randomness asked for it is given up: an
/// answer to it makes nothing.
fn end_make(state: &mut State) {
    state.making = None;
    state.draws.forget();
}

fn focus(state: &mut State, on: On) -> Effects<Msg, Out> {
    if let Some(form) = state.making.as_mut() {
        form.on = on;
    }
    Effects::none()
}

/// A key typed in the form's field `on`; Enter makes the key as the button does.
fn typed_making(state: &mut State, on: On, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let enter = state
        .making
        .as_mut()
        .is_some_and(|form| form.key(on, key, cx));
    if enter {
        make_key(state, cx)
    } else {
        Effects::none()
    }
}

/// A press on the words of the form's field `on`: typing goes to it, the caret where it landed.
fn placed(
    state: &mut State,
    on: On,
    press: faraday_text_field::Press,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if let Some(form) = state.making.as_mut() {
        form.on = on;
        let _ =
            faraday_text_field::update(form.field(on), faraday_text_field::Msg::Press(press), cx);
    }
    Effects::none()
}

/// **Make the key**: with the clock checked this power-on, the session is asked for the two
/// seeds' randomness, and the key is made when it answers (`drew_for_key`). With the clock not
/// checked, Set the time opens instead and the form stays: the key's dates are the clock's.
/// Nothing while a draw or a save is out, in Practice, with a stick in the way, or with an empty
/// user ID, which is said under the button.
fn make_key(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.draws.live() || state.makes.live() {
        return Effects::none();
    }
    let Some(form) = state.making.as_mut() else {
        return Effects::none();
    };
    if cx.view.mode.practice || !keys_may_load(&cx.view) {
        return Effects::none();
    }
    if form.user_id().is_empty() {
        form.fault = Some(Fault::NoName);
        return Effects::none();
    }
    if cx.view.clock.checked().is_none() {
        return Effects::none().out(Out::SetTime);
    }
    form.fault = None;
    let ticket = state.draws.begin();
    Effects::none().change(
        Draw {
            what: "gpg key",
            n: DRAW_LEN,
        },
        ticket,
        Msg::Drew,
    )
}

/// Costs what `gpg::create` costs: two Ed25519 public keys and the self-signatures, the subkey's
/// binding and back signature and the kept revocation, each an Ed25519 signature. The session's
/// randomness came for the key being made: the key is made of it at the checked clock's time,
/// with the form's user ID and term, and asked of the vault owner to be kept in the vault shown,
/// else the first open one. The seeds live only in this call: they go into the key made and the
/// key goes to the vault owner. An answer of an ask given up (Cancel, the page left, a lock) makes
/// nothing, and so does one that comes with a stick in the way or in Practice.
fn drew_for_key(
    state: &mut State,
    ticket: faraday_kernel::Ticket,
    drew: Result<Bytes, NoRandomness>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if !state.draws.take(ticket) {
        return Effects::none();
    }
    let Some(form) = state.making.as_mut() else {
        return Effects::none();
    };
    if cx.view.mode.practice {
        return Effects::none();
    }
    if !keys_may_load(&cx.view) {
        form.fault = Some(Fault::RemoveFirst);
        return Effects::none();
    }
    let bytes = match drew {
        Ok(bytes) if bytes.expose().len() >= DRAW_LEN => bytes,
        _ => {
            form.fault = Some(Fault::NoRandomness);
            return Effects::none();
        }
    };
    let Some(now) = cx.view.clock.checked().and_then(|t| rules::clock(Some(t))) else {
        return Effects::none().out(Out::SetTime);
    };
    let user_id = form.user_id();
    if user_id.is_empty() {
        form.fault = Some(Fault::NoName);
        return Effects::none();
    }
    let store = cx.view.vaults.open();
    let Some(vault) = cx
        .view
        .vaults
        .current()
        .filter(|v| store.ids().any(|id| id == *v))
        .or_else(|| store.ids().next())
    else {
        form.fault = Some(Fault::NoVault);
        return Effects::none();
    };
    let seeds = bytes.expose();
    let mut primary = Zeroizing::new([0u8; 32]);
    primary.copy_from_slice(&seeds[..32]);
    let mut subkey = Zeroizing::new([0u8; 32]);
    subkey.copy_from_slice(&seeds[32..DRAW_LEN]);
    let made = faraday_keys::gpg::create(&primary, &subkey, now, user_id, make::expiry(form.years));
    #[expect(
        clippy::disallowed_methods,
        reason = "the key made leaves its guard here, once, for the vault owner's Put into the vault it is made in: the copy each vault takes of a key made (docs/GPG-PAPERKEY.md §6)"
    )]
    let record = (&made.key).into_record();
    let ticket = state.makes.begin();
    state.storing = Some((vault, made.facts.fingerprint));
    Effects::none().change(
        Put {
            vault: Some(vault),
            record,
            also: false,
        },
        ticket,
        Msg::Stored,
    )
}

/// The vault owner answered the save of the key made. Kept: the form goes, the key's page shows
/// the key, the person is told where it is kept, and the key waits for its backup (F32). Not
/// kept: the form stays with why under its button; nothing of the key is held, and the next
/// press makes another. An answer of another ticket is dropped.
fn stored(
    state: &mut State,
    ticket: faraday_kernel::Ticket,
    done: Result<(), PutRefusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if !state.makes.take(ticket) {
        return Effects::none();
    }
    let Some((vault, fingerprint)) = state.storing.take() else {
        return Effects::none();
    };
    match done {
        Ok(()) => {
            if !state.unbacked.contains(&fingerprint) {
                state.unbacked.push(fingerprint);
            }
            let name = state
                .making
                .as_ref()
                .and_then(|m| m.names.iter().find(|(v, _)| *v == vault))
                .map(|(_, n)| n.clone())
                .unwrap_or_default();
            end_make(state);
            let store = cx.view.vaults.open();
            let at = store.records(vault).of(kind::GPG).find_map(|(at, r)| {
                gpg_facts(r)
                    .filter(|f| f.fingerprint == fingerprint)
                    .map(|_| at)
            });
            if let Some(at) = at {
                show(state, vault, at, cx);
            }
            Effects::none().note(Told::Made(name))
        }
        Err(why) => {
            if let Some(form) = state.making.as_mut() {
                form.fault = Some(Fault::NotKept(why, vault));
            }
            Effects::none()
        }
    }
}

/// Costs a QR encoding. **Show as QR** for the signature at place `k` of the last signing: its
/// armoured text as one code on the page, or the code put away where it is the one shown.
fn signature_code(state: &mut State, k: usize, cx: &Ctx<'_>) {
    let Some(page) = state.sign.as_mut() else {
        return;
    };
    if page.code.as_ref().is_some_and(|(at, _)| *at == k) {
        page.code = None;
        return;
    }
    page.code = page
        .written
        .get(k)
        .and_then(|w| {
            encode(
                cx.compute,
                Payload::Bytes(w.armored.as_str().as_bytes()),
                Ecc::Low,
            )
            .ok()
        })
        .map(|code| (k, code));
}

/// The record shown and what it says of itself, as the open vaults hold it now.
fn shown_key<'a>(
    state: &State,
    view: &'a View<'_>,
) -> Option<(VaultId, usize, faraday_keys::vault::RecordView<'a>)> {
    let (vault, record) = state.shown?;
    let r = view.vaults.open().records(vault).get(record)?;
    (r.kind() == kind::GPG).then_some((vault, record, r))
}

/// Why Renew is refused before it asks anything, in `main`'s order (`gpg_renew`): a clock not yet
/// checked is no refusal here (it opens Set the time instead, `time_asked`).
fn renew_refusal(state: &State, view: &View<'_>) -> Option<Refusal> {
    let Some((_, _, r)) = shown_key(state, view) else {
        return Some(Refusal::NoKey);
    };
    if waits(state, view) {
        return Some(Refusal::WaitsForBackup);
    }
    view.clock.checked()?;
    let Some(_) = state.term else {
        return Some(Refusal::ChooseTerm);
    };
    let Some(now) = rules::clock(view.clock.known()) else {
        return Some(Refusal::NoClock);
    };
    if let Some(t) = rules::revoked_at(r) {
        return Some(Refusal::Revoked(t));
    }
    let facts = gpg_facts(r)?;
    let last = rules::certified_at(r).unwrap_or(facts.created);
    (last > now && last - now >= rules::SKEW).then_some(Refusal::TimeConflict)
}

/// Renew: new self-signatures with the term chosen, counted from now as `gpg --quick-set-expire`
/// counts it (`main`'s `gpg_renew`). With the clock not checked, Set the time opens instead.
fn renew(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if cx.view.clock.checked().is_none() {
        return Effects::none().out(Out::SetTime);
    }
    let (Some((_, _, r)), Some(years), Some(now)) = (
        shown_key(state, &cx.view),
        state.term,
        rules::clock(cx.view.clock.known()),
    ) else {
        return Effects::none();
    };
    let Some(facts) = gpg_facts(r) else {
        return Effects::none();
    };
    // GnuPG signs one second after the last signature when the clock is within 4 seconds of it.
    let last = rules::certified_at(r).unwrap_or(facts.created);
    let at = now.max(last.saturating_add(1));
    let expiry = match years {
        0 => 0,
        y => now
            .saturating_sub(facts.created)
            .saturating_add(y.saturating_mul(rules::YEAR)),
    };
    let Some(edit) = edit_of(state, GpgChange::Renew { at, expiry }) else {
        return Effects::none();
    };
    Effects::none().change(edit, Which::Renew(years), Msg::Edited)
}

/// The key is marked revoked, as importing its own revocation certificate marks it in GnuPG.
fn mark_revoked(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let now = rules::clock(cx.view.clock.known());
    let Some(edit) = now.and_then(|now| edit_of(state, GpgChange::MarkRevoked(now))) else {
        return Effects::none();
    };
    Effects::none().change(edit, Which::Revoke, Msg::Edited)
}

/// Makes the revocation certificate a record lacks, with the clock as it is: nothing is made
/// while the clock is not checked or the record keeps one (`main`'s `gpg_keep_revocation`).
fn keep_revocation(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((_, _, r)) = shown_key(state, &cx.view) else {
        return Effects::none();
    };
    let Some(now) = cx.view.clock.checked().and_then(|t| rules::clock(Some(t))) else {
        return Effects::none();
    };
    if r.has(gpg_field::REVOCATION) {
        return Effects::none();
    }
    let Some(edit) = edit_of(state, GpgChange::KeepRevocation(now)) else {
        return Effects::none();
    };
    Effects::none().change(edit, Which::Keep, Msg::Edited)
}

/// The vault owner answered an edit: what the person is told, and for a renewal the key's public
/// file offered to the Outbox, unless a file of that name waits there (GnuPG's batch mode does
/// not overwrite either).
fn edited(
    state: &mut State,
    which: Which,
    done: Result<(), GpgRefusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if let Err(why) = done {
        return Effects::none().note(Told::Refused(why));
    }
    match which {
        Which::Keep => Effects::none(),
        // The certificate made for Export is kept: it is exported now.
        Which::KeepAndExport => export_kept(state, cx),
        Which::Revoke => Effects::none().note(Told::MarkedRevoked),
        Which::Renew(_) => {
            state.term = None;
            let Some((name, text)) = public_file(state, &cx.view) else {
                return Effects::none();
            };
            let taken = cx
                .view
                .session
                .outbox()
                .iter()
                .any(|f| f.name.as_str().eq_ignore_ascii_case(name.as_str()));
            if taken {
                return Effects::none().note(Told::Exists(name));
            }
            offer_public(name, &text, true)
        }
    }
}

/// The device check cleared the eye: the paperkey is made, once, for the key still shown.
fn cleared(
    state: &mut State,
    answer: faraday_kernel::reveal::Answer,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if state.reveal.answer(answer).is_none() {
        return Effects::none();
    }
    let Some((vault, record)) = state.shown else {
        state.reveal.forget();
        return Effects::none();
    };
    let store = cx.view.vaults.open();
    let text = store
        .records(vault)
        .get(record)
        .and_then(|r| store.gpg_paperkey(r, Reveal::GpgPaperkey));
    match text {
        Some(text) => {
            *state.paperkey = Some(Paperkey {
                vault,
                record,
                text,
            });
        }
        None => state.reveal.forget(),
    }
    Effects::none()
}

/// Sign a file: the key must be usable at the time the clock gives (`main`'s `gpg_sign_ticked`);
/// the page lists the Inbox's files, each read through its handle and hashed once.
fn sign(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((vault, record)) = state.shown else {
        return Effects::none();
    };
    let now = rules::clock(cx.view.clock.known());
    let store = cx.view.vaults.open();
    let Some(view) = store.records(vault).get(record) else {
        return Effects::none();
    };
    let Some(facts) = gpg_facts(view) else {
        return Effects::none();
    };
    match rules::usable(&facts, rules::revoked_at(view), now) {
        Ok(()) if now.is_some() => {
            let listing = state.reads.begin();
            let ids: Vec<FileId> = sign::signable(cx.view.session.inbox())
                .map(|f| f.id)
                .collect();
            *state.sign = Some(Page::new(
                vault,
                record,
                facts.fingerprint,
                listing,
                ids.clone(),
            ));
            ids.into_iter()
                .fold(Effects::none(), |fx, id| fx.and(read_listed(listing, id)))
        }
        Ok(()) => Effects::none().note(Unusable::NoClock),
        Err(why) => Effects::none().note(why),
    }
}

/// The session is asked for the bytes of an Inbox file, for the page's list.
fn read_listed(listing: Ticket, id: FileId) -> Effects<Msg, Out> {
    Effects::none().change(ReadFile(id), (listing, id), |(listing, id), done| {
        Msg::Listed(listing, id, done.map_err(|_| ()))
    })
}

/// **Sign with {key}** goes to Set the time and back (F63): the key, its files by name and
/// hash, the ticks and the sheet stay; the files' text and the text shown go, and the files still
/// being read are kept by handle alone, to be asked for again on the way back (`time_back`).
/// False, and nothing kept, where there is no sheet up or a signing is under way.
fn set_aside(state: &mut State) -> bool {
    let Some(page) = state.sign.as_mut() else {
        return false;
    };
    if !page.sheet || page.run.is_some() {
        return false;
    }
    for file in &mut page.files {
        file.text = None;
    }
    page.shown.clear();
    for id in std::mem::take(&mut page.pending) {
        if !page.dropped.contains(&id) {
            page.dropped.push(id);
        }
    }
    // The ticks made stay: no default tick replaces them on the way back.
    page.defaults = false;
    state.reads.forget();
    true
}

/// The way back from Set the time (F63): each file whose read the trip dropped is asked for
/// again, as a file newly come to the Inbox is, so it is listed with the ticks unchanged. Nothing
/// where the trip ended the page.
fn time_back(state: &mut State) -> Effects<Msg, Out> {
    let Some(page) = state.sign.as_mut() else {
        return Effects::none();
    };
    let listing = page.listing;
    std::mem::take(&mut page.dropped)
        .into_iter()
        .fold(Effects::none(), |fx, id| {
            if page.pending.contains(&id) || page.files.iter().any(|f| f.id == id) {
                return fx;
            }
            page.pending.push(id);
            fx.and(read_listed(listing, id))
        })
}

fn end_sign(state: &mut State) {
    *state.sign = None;
    state.reads.forget();
    state.signs.forget();
}

/// A file came to the Inbox while the page is up: it is listed too, unless it is a signature.
fn file_came(state: &mut State, id: FileId, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(page) = state.sign.as_mut() else {
        return Effects::none();
    };
    let signable = sign::signable(cx.view.session.inbox()).any(|f| f.id == id);
    if !signable || page.pending.contains(&id) || page.files.iter().any(|f| f.id == id) {
        return Effects::none();
    }
    page.pending.push(id);
    read_listed(page.listing, id)
}

/// A file of the list was read: hashed, and its text kept when it is small. An answer of another
/// ticket, or for a file not asked for, is dropped.
fn listed(
    state: &mut State,
    ticket: Ticket,
    id: FileId,
    read: Result<Bytes, ()>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(page) = state.sign.as_mut() else {
        return Effects::none();
    };
    if page.listing != ticket || !page.pending.contains(&id) {
        return Effects::none();
    }
    page.pending.retain(|p| *p != id);
    let inbox = cx.view.session.inbox();
    if let (Ok(bytes), Some(file)) = (read, inbox.iter().find(|f| f.id == id)) {
        let bytes = bytes.expose();
        page.files.push(sign::Listed {
            id,
            name: file.name.clone(),
            size: bytes.len(),
            hash: faraday_crypto::sha256_whole(cx.compute, bytes),
            text: rules::small_text(bytes),
        });
    }
    page.listed_all(inbox);
    Effects::none()
}

/// **Sign** on the page: opens **Sign with {key}** when the page is this key's and a listed file is
/// ticked. Signs nothing and asks nothing (`main`'s `gpg_sign_sheet_open`).
fn sign_sheet(state: &mut State, cx: &Ctx<'_>) {
    let key = shown_key(state, &cx.view).and_then(|(_, _, r)| gpg_facts(r));
    let Some(page) = state.sign.as_mut() else {
        return;
    };
    if key.is_none_or(|k| k.fingerprint != page.key)
        || page.chosen(cx.view.session.inbox()).is_empty()
    {
        return;
    }
    page.sheet = true;
}

/// The hold on **Sign with {key}**: each ticked file is read again, and signed once its bytes are
/// those that were ticked (`main`'s `gpg_sign_ticked`). Nothing signs with no sheet up or with the
/// clock not known.
fn sign_hold(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(now) = rules::clock(cx.view.clock.known()) else {
        return Effects::none();
    };
    if !state.sign.as_ref().is_some_and(|p| p.sheet) {
        return Effects::none();
    }
    // The page was opened for another key: nothing is signed (`main`'s `gpg_page_reset`).
    let Some((_, _, r)) = shown_key(state, &cx.view) else {
        end_sign(state);
        return Effects::none();
    };
    let Some(facts) = gpg_facts(r) else {
        return Effects::none();
    };
    if state
        .sign
        .as_ref()
        .is_some_and(|p| p.key != facts.fingerprint)
    {
        end_sign(state);
        return Effects::none();
    }
    if let Err(why) = rules::usable(&facts, rules::revoked_at(r), Some(now)) {
        if let Some(page) = state.sign.as_mut() {
            page.sheet = false;
        }
        return Effects::none().note(why);
    }
    let ticket = state.signs.begin();
    let Some(page) = state.sign.as_mut() else {
        return Effects::none();
    };
    page.sheet = false;
    // The signatures of the signing before, and the code of one, go: this signing's replace them.
    page.written.clear();
    page.code = None;
    let ticked = std::mem::take(&mut page.ticks);
    let mut run = Run {
        ticket,
        now,
        waiting: Vec::new(),
        placing: 0,
        offered: Vec::new(),
        written: 0,
        failure: None,
    };
    let mut fx = Effects::none();
    for (name, hash) in ticked {
        let found = cx
            .view
            .session
            .inbox()
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.id);
        let Some(id) = found else {
            run.failure
                .get_or_insert_with(|| Told::Changed(name.clone()));
            continue;
        };
        run.waiting.push((name.clone(), hash));
        fx = fx.and(Effects::none().change(
            ReadFile(id),
            (ticket, name, hash),
            |(ticket, name, hash), done| Msg::Read(ticket, name, hash, done.map_err(|_| ())),
        ));
    }
    let ended = run.done();
    page.run = Some(run);
    if ended {
        fx = fx.and(finish(state, cx));
    }
    fx
}

/// A ticked file was read again: signed when its bytes still hash as ticked and no file of the
/// signature's name waits in the Outbox. An answer of another ticket or for a file not waited for
/// is dropped.
fn signed_read(
    state: &mut State,
    ticket: Ticket,
    name: faraday_port::Text,
    hash: [u8; 32],
    read: Result<Bytes, ()>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(page) = state.sign.as_mut() else {
        return Effects::none();
    };
    let (vault, record) = (page.vault, page.record);
    let Some(run) = page.run.as_mut().filter(|r| r.ticket == ticket) else {
        return Effects::none();
    };
    let Some(at) = run.waiting.iter().position(|w| w.0 == name && w.1 == hash) else {
        return Effects::none();
    };
    run.waiting.remove(at);
    let mut fx = Effects::none();
    let unchanged = read
        .as_ref()
        .is_ok_and(|b| faraday_crypto::sha256_whole(cx.compute, b.expose()) == hash);
    let out = faraday_port::Text::fill("{}.asc", &[name.as_str()]);
    let exists = cx
        .view
        .session
        .outbox()
        .iter()
        .any(|f| f.name.as_str().eq_ignore_ascii_case(out.as_str()));
    match read {
        Ok(bytes) if unchanged && !exists => {
            if let Some(sig) =
                cx.view
                    .vaults
                    .open()
                    .gpg_sign_armored(vault, record, bytes.expose(), run.now)
            {
                run.placing += 1;
                let at = u32::try_from(run.offered.len()).unwrap_or(u32::MAX);
                let put = PutOutbox {
                    name: out,
                    bytes: Bytes::new(sig.as_str().as_bytes().to_vec()),
                    admit: Admit::Public(PublicFile::Gpg),
                };
                run.offered.push(Some(Written {
                    file: name.clone(),
                    armored: sig,
                }));
                fx = Effects::none().change(put, (ticket, at), |(ticket, at), done| {
                    Msg::Put(ticket, at, done.is_ok())
                });
            }
        }
        _ if !unchanged => {
            run.failure.get_or_insert(Told::Changed(name));
        }
        _ => {
            run.failure.get_or_insert(Told::Exists(out));
        }
    }
    if run.done() {
        fx = fx.and(finish(state, cx));
    }
    fx
}

/// The signature offered at place `at` was answered: counted once it went in, and kept on the page
/// for its code.
fn put(state: &mut State, ticket: Ticket, at: u32, went: bool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(page) = state.sign.as_mut() else {
        return Effects::none();
    };
    let Some(run) = page
        .run
        .as_mut()
        .filter(|r| r.ticket == ticket && r.placing > 0)
    else {
        return Effects::none();
    };
    run.placing -= 1;
    run.written += usize::from(went);
    let offered = run.offered.get_mut(at as usize).and_then(Option::take);
    let done = run.done();
    if let Some(signature) = offered.filter(|_| went) {
        page.written.push(signature);
    }
    if done {
        return finish(state, cx);
    }
    Effects::none()
}

/// What the person is told once every ticked file is answered: how many signatures wait, or why
/// the first file was not signed.
fn finish(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(run) = state.sign.as_mut().and_then(|p| p.run.take()) else {
        return Effects::none();
    };
    let medium = cx.view.facts.medium;
    match (run.written, run.failure) {
        (0, Some(why)) => Effects::none().note(why),
        (0, None) => Effects::none(),
        (n, _) => Effects::none().note(Told::Signed(n, medium)),
    }
}

/// A public key's file of Files was chosen: it is read, and the restore begins from it.
fn choose(
    state: &mut State,
    id: FileId,
    names: Vec<(VaultId, faraday_port::Text)>,
) -> Effects<Msg, Out> {
    let ticket = state.begins.begin();
    Effects::none().change(ReadFile(id), (ticket, names), |(ticket, names), done| {
        Msg::Chosen(ticket, names, done.map_err(|_| ()))
    })
}

/// **Restore from a paperkey**: the sheet of Files' public keys comes up, each file Files reads
/// as a GPG file read for it; a restore under way is left as it is until one is picked.
fn open_sheet(
    state: &mut State,
    names: Vec<(VaultId, faraday_port::Text)>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    state.names = names;
    state.kept = None;
    let listing = state.peeks.begin();
    let pending: Vec<FileId> = Sheet::files(cx.view.session.inbox()).collect();
    let fx = pending.iter().fold(Effects::none(), |fx, id| {
        fx.and(
            Effects::none().change(ReadFile(*id), (listing, *id), |(listing, id), done| {
                Msg::Peeked(listing, id, done.map_err(|_| ()))
            }),
        )
    });
    state.sheet = Some(Sheet {
        listing,
        pending,
        rows: Vec::new(),
    });
    fx
}

fn close_sheet(state: &mut State) {
    state.sheet = None;
    state.peeks.forget();
}

/// A public key was chosen: the restore of its key begins, or why not.
fn begin(state: &mut State, file: &[u8], names: Vec<(VaultId, faraday_port::Text)>) {
    end_restore(state);
    state.kept = None;
    state.names = names;
    match Live::new(file) {
        Ok(live) => state.restore = Some(live),
        Err(fault) => state.begin_fault = Some(fault),
    }
}

fn end_restore(state: &mut State) {
    if let Some(live) = state.restore.as_mut() {
        live.wipe();
    }
    state.restore = None;
    state.begin_fault = None;
    // A save asked and not answered is no longer this restore's: its answer is dropped.
    state.keeps.forget();
    state.keeping = None;
}

/// The vault owner answered the save of the key restored. Kept: the lines are wiped and the
/// restore ends, as `main` wiped them once the key was saved (`steps.rs:2427`), so a second
/// press makes nothing. Not kept: the lines stay, and why is said under the button. An answer
/// of another ticket (a restore ended or begun again since) is dropped.
fn kept(state: &mut State, ticket: Ticket, done: Result<(), PutRefusal>) -> Effects<Msg, Out> {
    if !state.keeps.take(ticket) {
        return Effects::none();
    }
    let Some(vault) = state.keeping.take() else {
        return Effects::none();
    };
    match done {
        Ok(()) => {
            let set_aside = state.restore.as_ref().map_or(0, |l| l.set_aside());
            end_restore(state);
            state.kept = Some((vault, set_aside));
        }
        Err(why) => {
            if let Some(live) = state.restore.as_mut() {
                live.refuse(Fault::NotKept(why, vault));
            }
        }
    }
    Effects::none()
}

fn typed_revoking(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(r) = state.revoking.as_mut() else {
        return Effects::none();
    };
    // The description of a revocation: one line of text, as GnuPG takes it.
    match key {
        Key::Char(c) if !c.is_control() && r.text.chars().count() < DESCRIPTION_MAX => {
            r.text.push(c);
        }
        Key::Backspace => {
            r.text.pop();
        }
        Key::Enter => return make_revocation(state, cx),
        _ => {}
    }
    Effects::none()
}

fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) {
    if let Some(live) = state.restore.as_mut() {
        live.key(key, cx);
    }
}

/// The longest description a revocation takes, in characters.
const DESCRIPTION_MAX: usize = 200;

/// **Export the kept revocation**: the certificate the record keeps, offered to the Secret out
/// sheet. A record that keeps none has one made at the checked clock and kept first, then
/// exported (F32); with the clock not checked, Set the time opens instead.
fn export_revocation(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((_, _, r)) = shown_key(state, &cx.view) else {
        return Effects::none();
    };
    if !r.has(gpg_field::REVOCATION) {
        let Some(now) = cx.view.clock.checked().and_then(|t| rules::clock(Some(t))) else {
            return Effects::none().out(Out::SetTime);
        };
        let Some(edit) = edit_of(state, GpgChange::KeepRevocation(now)) else {
            return Effects::none();
        };
        return Effects::none().change(edit, Which::KeepAndExport, Msg::Edited);
    }
    export_kept(state, cx)
}

/// The certificate the record keeps, offered to the Secret out sheet; nothing for a record that
/// keeps none (no second keep is asked, so a write that kept nothing ends here).
fn export_kept(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((vault, record, r)) = shown_key(state, &cx.view) else {
        return Effects::none();
    };
    let Some(facts) = gpg_facts(r) else {
        return Effects::none();
    };
    let why = Reveal::OutboxFile(Part::Revocation);
    let Some(file) = cx
        .view
        .vaults
        .open()
        .gpg_revocation_file(vault, record, why)
    else {
        return Effects::none();
    };
    let id = facts.user_ids.first().map_or("", |u| u.as_str());
    Effects::none().out(Out::Secret(rules::revocation_out(
        id,
        &facts.fingerprint,
        file.as_str(),
    )))
}

/// **Make the revocation**: a new certificate for the reason and description given, signed at the
/// checked clock's time (`gpg --generate-revocation`), offered to the Secret out sheet. The one
/// kept is not replaced. With the clock not checked this power-on, Set the time opens instead and
/// the form stays (docs/TOTP.md §1.3).
fn make_revocation(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(now) = cx.view.clock.checked().and_then(|t| rules::clock(Some(t))) else {
        return Effects::none().out(Out::SetTime);
    };
    let Some(form) = state.revoking.as_ref() else {
        return Effects::none();
    };
    let Some(reason) = Reason::from_menu(form.reason) else {
        return Effects::none();
    };
    let Some((vault, record, r)) = shown_key(state, &cx.view) else {
        return Effects::none();
    };
    // The reason given is for the key shown: no other's certificate is made with it.
    let Some(facts) = gpg_facts(r).filter(|f| Some(f.fingerprint) == state.key) else {
        return Effects::none();
    };
    let why = Reveal::OutboxFile(Part::Revocation);
    let Some(file) = cx.view.vaults.open().gpg_new_revocation_file(
        vault,
        record,
        now,
        reason,
        form.text.trim(),
        why,
    ) else {
        return Effects::none();
    };
    let id = facts.user_ids.first().map_or("", |u| u.as_str());
    let out = rules::revocation_out(id, &facts.fingerprint, file.as_str());
    state.revoking = None;
    Effects::none().out(Out::Secret(out))
}

/// Costs two Ed25519 public keys of each GPG record in the open vaults, and what
/// `Restore::finish` costs. **Restore the key**: refused where an open vault holds the key
/// already, saying which; else the key made from the lines, or why not, said under the button.
fn restore(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // A save asked and not answered: a second press makes nothing.
    if state.keeps.live() {
        return Effects::none();
    }
    let Some(live) = state.restore.as_mut() else {
        return Effects::none();
    };
    let store = cx.view.vaults.open();
    let held = store.ids().find(|id| {
        store
            .records(*id)
            .of(kind::GPG)
            .any(|(_, r)| gpg_facts(r).is_some_and(|f| f.fingerprint == *live.fingerprint()))
    });
    if let Some(id) = held {
        live.refuse(Fault::InVault(id));
        return Effects::none();
    }
    // Kept in the vault shown, else the first open one; with none open nothing is made.
    let Some(vault) = cx
        .view
        .vaults
        .current()
        .filter(|v| store.ids().any(|id| id == *v))
        .or_else(|| store.ids().next())
    else {
        live.refuse(Fault::NoVault);
        return Effects::none();
    };
    match live.finish(|set| set.finish(cx.compute)) {
        // The key is made and asked to be kept; the lines stay until the vault owner answers.
        Some(restored) => {
            #[expect(
                clippy::disallowed_methods,
                reason = "the key restored leaves its guard here, once, for the vault owner's Put into the vault it is restored into: the copy each vault takes of a key made (docs/GPG-PAPERKEY.md §6)"
            )]
            let record = (&restored.made.key).into_record();
            let ticket = state.keeps.begin();
            state.keeping = Some(vault);
            Effects::none().change(
                Put {
                    vault: Some(vault),
                    record,
                    also: false,
                },
                ticket,
                Msg::Kept,
            )
        }
        None => Effects::none(),
    }
}

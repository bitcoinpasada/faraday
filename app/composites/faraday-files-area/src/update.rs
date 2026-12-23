use faraday_kernel::session::FileView;
use faraday_kernel::shared::session::{
    Arrival, Landed, PutInbox, ReadFile, RemoveFile, RenameFile,
};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, FileId, Notice, Public, Route, Ticket, Underway,
    View, route,
};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_zeroing::Zeroing;

use crate::names;
use crate::potential;
use crate::rename;
use crate::state::{Detailing, Menus, Renaming};
use crate::{Files, FilesPress, Msg, Out, Press, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The file the press is for is not held any more, or is not one of the kind the press is
    /// for (a press drawn before the file left; Rename of a file that is not waiting for the
    /// stick): `main`'s menu refused when the file at the place was another.
    Gone,
    /// The file is the `.keyx` of a made key still pending on a vault whose seal is under way:
    /// it stays listed (`main`'s `outbox_may_remove`).
    KeyPending,
    /// Practice restores no key: Restore from its paperkey is dimmed (`docs/DEMO.md` §4).
    Practice,
    /// The session did not remove the file, and why in words.
    NotRemoved(Text),
    /// The session did not keep a file that came in, and why in words.
    NotKept(Text),
    /// A file that came in took another name, as the Inbox had a different file under its own
    /// (the name it came with, the name it was kept under): said to the person (`main`'s
    /// `inbox_name_for`).
    KeptAs(Text, Text),
    /// A code scanned is in Files under this name (`main`'s `scan_landed`).
    InFiles(Text),
    /// What the boot import brought in, said (`main`'s `import_toast`).
    Imported {
        /// How many wallets came in.
        wallets: usize,
        /// How many keys came in.
        keys: usize,
        /// How many files came in.
        files: usize,
        /// How many items failed.
        failed: usize,
        /// Why the import stopped short, if it did.
        why: Option<faraday_boot_import::Short>,
        /// The names of files kept under another name.
        renamed: Vec<Text>,
    },
    /// The stick visit's own refusal (no stick in, a secret held).
    StickVisit(<faraday_stick_visit::StickVisit as Feature>::Refusal),
    /// Import on the stick's card (copy in) while the boot import's list is up: nothing of the
    /// stick is read until Later, or until the import's reads are over (`main`'s `visit_act`).
    ImportListing,
    /// A stick file the boot import still reads keeps its name and is not hashed: Rename and
    /// Details wait (`main`'s "Being imported").
    BeingImported,
    /// The boot import's own refusal.
    BootImport(<faraday_boot_import::BootImport as Feature>::Refusal),
    /// Delete files or zeroing's own refusal: a file the boot import still reads, or a hold that
    /// a tap does not give.
    Zeroing(<Zeroing as Feature>::Refusal),
    /// No key loads now (the self-test not passed, a stick in the way): the Found panel's Load of
    /// a seed several files make waits, as Add a key does.
    Keys(faraday_present::session_press::SessionRefusal),
    /// That seed loaded, by the name the panel lists it under, and the key that came: said.
    TogetherLoaded(Text, Option<faraday_bip::keys::Fingerprint>),
    /// That seed did not load: a file of it could not be read or the session refused the key, why
    /// in words where they are known.
    TogetherNotLoaded(Option<Text>),
    /// A key or a wallet the Inbox's loader read did not load: its name and why, in words (a
    /// file not read, a file that reads as no wallet, the session's refusal).
    NotLoaded(Text, Text),
    /// The key of this fingerprint loaded, and the wallets here that name it.
    KeyWithWallet(Text),
    /// A wallet was made of a seed or an account key, by its name.
    IsAWallet(Text),
    /// The two passphrases on the sheet that makes a wallet of a seed differ.
    PassphrasesDiffer,
    /// That sheet has nothing to make yet: its seed is not read, the key the passphrase makes is
    /// not worked out, or a passphrase a hardware keyboard typed was not shown once.
    NothingToMake,
    /// A file's Load loaded the key of this fingerprint.
    KeyAdded(Text),
    /// A wallet held back for its sheet was added by the hold, outside an import's toast: its
    /// name.
    WalletAdded(Text, usize),
}

/// What the boot import asks of the composite: nothing is answered yet. The frame owns what the
/// import shows (its sheet, the files it brought and the pulled stick's load), and the page's tile
/// follows `tile_up`.
fn boot_out(out: faraday_boot_import::Out) -> Route<Msg, Out> {
    use faraday_boot_import::Out as B;
    match out {
        B::Listed => Route::To(Msg::ImportListed),
        B::Later => Route::Up(Out::Home),
        B::Ended => Route::Drop,
        B::Landed => Route::To(Msg::ImportLanded),
        B::Unlock(unlock) => Route::To(Msg::Unlock(unlock)),
        B::Stop => Route::To(Msg::UnlockStop),
        B::Brought(brought) => Route::To(Msg::Brought(brought)),
        B::LoadAfterPull(names) => Route::To(Msg::AfterPull(names)),
    }
}

/// What the stick visit asks of the composite: what it asks to show, lock or end goes up to the
/// parent, which owns the page, the Lock sheet and the lock. The visit asks no scan (it has no
/// answer to take one), so a scan it asked would be dropped.
fn visit_out(out: faraday_stick_visit::Out) -> Route<Msg, Out> {
    use faraday_stick_visit::Out as V;
    match out {
        V::DeleteFiles(stick, chosen) => {
            Route::To(Msg::Zeroing(faraday_zeroing::Msg::Open { stick, chosen }))
        }
        // A file In Faraday's ⋮ on the visit's card opens the file's own menu, Files'.
        V::FileMenu(id) => Route::To(Msg::Press(Press::Files(FilesPress::Menu(id)))),
        V::FileFirst(id) => Route::To(Msg::First(id)),
        V::Wrote(stick, name) => Route::To(Msg::BootImport(faraday_boot_import::Msg::Dropped(
            stick, name,
        ))),
        V::Show => Route::Up(Out::Show),
        V::LockFirst => Route::Up(Out::LockFirst),
        V::Asked => Route::Up(Out::Asked),
        V::Pulled { load, for_key } => Route::To(Msg::VisitPulled { load, for_key }),
        // Import and sign: the PSBT the visit copied is in the Inbox, and Sign's review opens on
        // it as the file's own menu opens it.
        V::Sign(file, stick) => Route::Up(Out::SignFrom(file, stick)),
        // Files kept for the self-test load now: the loader as a pull runs it, with no "Stick
        // removed" said again.
        V::Load(load) => Route::To(Msg::VisitLoad(load)),
        // Write with the settings file's row ticked: the settings owner holds the text, so the
        // parent asks it and answers through `Msg::StickVisit`.
        V::Settings => Route::Up(Out::SettingsText),
        // The boot stick holds the settings file as written: the settings owner is told.
        V::SettingsWritten => Route::Up(Out::SettingsWritten),
        V::Lock => Route::Up(Out::Lock),
        V::Files => Route::Up(Out::Files),
        V::PowerOff => Route::Up(Out::PowerOff),
        V::Resume => Route::Up(Out::Resume),
        V::PullGivenUp => Route::Up(Out::PullGivenUp),
    }
}

/// What delete and zeroing tell the composite. A file deleted leaves the boot import's list at
/// once, and the visit's chosen files, and goes up for the backup flow; its log takes zeroing's
/// lines. The whole partition's emptying goes up for the backup flow alone.
fn zeroing_out(out: faraday_zeroing::Out) -> Route<Msg, Out> {
    use faraday_zeroing::Out as Z;
    match out {
        Z::Deleted {
            stick,
            label,
            serial,
            name,
            ..
        } => Route::To(Msg::ZeroingDeleted {
            stick,
            label,
            serial,
            name,
        }),
        Z::Log(said, _) => Route::To(Msg::StickVisit(faraday_stick_visit::Msg::Said(logged(
            said,
        )))),
        Z::Emptied {
            stick,
            label,
            serial,
        } => Route::Up(Out::Emptied {
            stick,
            label,
            serial,
        }),
    }
}

/// The files the boot import still reads, told to zeroing as they stand: it refuses to delete or
/// zero them.
fn tell_reading(state: &mut State, cx: &Ctx<'_>) {
    let reading = state.boot_import.reading();
    let _ = route::<Zeroing>(
        &mut state.zeroing,
        faraday_zeroing::Msg::Reading(reading),
        cx,
    );
}

/// Whether the visit's message is refused: Import and Import and load (`Copy`, `CopyLoad`)
/// while the boot import's list is up (`main`'s `import_tile_up`: from the list's coming up
/// until Later, another stick or the end of its reads, in a clean process), else the visit's
/// own refusals.
fn visit_refuses(
    state: &State,
    msg: &faraday_stick_visit::Msg,
    view: &View<'_>,
) -> Option<Refusal> {
    let copy = matches!(
        msg,
        faraday_stick_visit::Msg::Press(
            faraday_stick_visit::Press::Copy(_) | faraday_stick_visit::Press::CopyLoad(_)
        )
    );
    // `main` hid the tile while a key or secret was kept (`holds_secret()` reads `kept` alone): the
    // visit's own gate speaks then. The import's own read files are `typed` and never hide it.
    let secret = view.facts.holds.kept;
    if copy && state.boot_import.tile_up() && !secret {
        return Some(Refusal::ImportListing);
    }
    // A file the import still reads keeps its name and is not hashed, whatever step the import is
    // at: its Rename, the popup's Rename (the button and Enter) and its Details (`main`'s
    // `file_rename_go`).
    use faraday_stick_visit::{Msg as V, Press as P};
    // A bare Enter renames only from the visit's Rename popup: with its file menu alone up it
    // does nothing, and is not refused.
    let acts = match msg {
        V::Press(P::Rename | P::RenameGo | P::Details) => true,
        V::Key(Key::Enter) => state.stick_visit.renaming(),
        _ => false,
    };
    if acts
        && let Some((stick, name)) = state.stick_visit.file_in_play()
        && state.boot_import.reads(stick, Some(name.as_str()))
    {
        return Some(Refusal::BeingImported);
    }
    faraday_stick_visit::StickVisit::refuses(&state.stick_visit, msg, view).map(Refusal::StickVisit)
}

/// The file `id` of the Inbox or the Outbox, whichever holds it.
pub(crate) fn held<'a>(view: &View<'a>, id: FileId) -> Option<(bool, &'a FileView)> {
    let out = view.session.outbox().iter().find(|f| f.id == id);
    out.map(|f| (true, f)).or_else(|| {
        view.session
            .inbox()
            .iter()
            .find(|f| f.id == id)
            .map(|f| (false, f))
    })
}

/// What removing an Outbox file loses that no stick holds (`main`'s `Loss`).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Loss {
    /// Every byte: no stick has been written it.
    All,
    /// What changed since the stick of this label was written it.
    Since(Text),
}

/// What removing the file `id` loses that no stick holds (`main`'s `outbox_loss`): an Outbox vault,
/// or a file held as a secret, unless the last write wrote these bytes under its name
/// ([`as_written`]) or, for a vault, they came unchanged from a stick. `None` for any other file.
pub(crate) fn loss(state: &State, view: &View<'_>, id: FileId) -> Option<Loss> {
    let (true, file) = held(view, id)? else {
        return None;
    };
    let vault = file.kind == faraday_kernel::session::FileKind::Vault;
    if !(vault || file.secret) || state.menus.as_written == Some(id) {
        return None;
    }
    if let Some((label, _)) = state.stick_visit.wrote_as(file.name.as_str()) {
        return Some(Loss::Since(label.clone()));
    }
    (!(vault && view.vaults.file_on_stick(id).is_some())).then_some(Loss::All)
}

/// As its menu opens, an Outbox file the last write wrote the name of is compared with what was
/// written: the session is asked whether its bytes are those. Until it answers they are taken as
/// changed, so a removal asks first.
fn as_written(state: &State, view: &View<'_>, id: FileId) -> Effects<Msg, Out> {
    let written = held(view, id)
        .filter(|(out, _)| *out)
        .and_then(|(_, f)| state.stick_visit.wrote_as(f.name.as_str()));
    // A secret's receipt keeps no hash to compare: it counts as changed.
    let Some((_, Some(sha))) = written else {
        return Effects::none();
    };
    Effects::none().change(
        session::HeldIsDigest {
            file: id,
            kind: session::HeldHash::Sha256,
            digest: sha.0.to_vec(),
        },
        id,
        Msg::AsWritten,
    )
}

/// The offers the menu of file `id` draws: its per-kind lines that a feature built here takes.
/// Check an address reads a list of addresses, so a wallet's own file is not offered it: the page
/// refuses a descriptor.
pub(crate) fn offered(view: &View<'_>, id: FileId) -> Vec<crate::Offer> {
    use faraday_kernel::session::FileKind;
    let (all, kind) = match held(view, id) {
        Some((true, f)) => (
            crate::offers::outbox(f, view.session.file_len(id), view.session.file_keys(id)),
            Some(f.kind),
        ),
        Some((false, f)) => (crate::offers::inbox(view, f), Some(f.kind)),
        None => (Vec::new(), None),
    };
    let wallet = matches!(kind, Some(FileKind::Wallet | FileKind::SecretWallet));
    all.into_iter()
        .filter(|o| o.routed() && !(wallet && matches!(o, crate::Offer::CheckAddress(_))))
        .collect()
}

/// [`offered`], with Add to signatures for a copy of the open spend, and for a public key read as its menu opened, Restore from its paperkey, where
/// Faraday restores its key.
pub(crate) fn offered_in(menus: &Menus, view: &View<'_>, id: FileId) -> Vec<crate::Offer> {
    let restores = menus.restores == Some(id);
    let all = offered(view, id);
    let all = match held(view, id) {
        Some((false, f)) => {
            crate::offers::beside_spend(all, menus.spend.as_ref(), f, view.session.found())
        }
        _ => all,
    };
    all.into_iter()
        .chain(restores.then_some(crate::Offer::RestoreGpg(id)))
        .collect()
}

/// The GPG file `id` of the Inbox, whose menu opens, is read for [`offered_in`]; nothing for any
/// other file.
fn gpg_read(view: &View<'_>, id: FileId) -> Effects<Msg, Out> {
    let gpg = held(view, id)
        .is_some_and(|(out, f)| !out && f.kind == session::FileKind::Gpg && !f.secret);
    if !gpg {
        return Effects::none();
    }
    Effects::none().change(session::ReadFile(id), id, |id, done| {
        Msg::GpgRead(id, done.map_err(|_| ()))
    })
}

impl Feature for Files {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::start(carried, cx), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::ZeroingDeleted {
                stick,
                label,
                serial,
                name,
            } => Effects::none()
                .then(Msg::BootImport(faraday_boot_import::Msg::Dropped(
                    stick.clone(),
                    name.clone(),
                )))
                .then(Msg::StickVisit(faraday_stick_visit::Msg::Deleted {
                    stick: stick.clone(),
                    name: name.clone(),
                }))
                .out(Out::Deleted {
                    stick,
                    label,
                    serial,
                    name,
                }),
            Msg::Zeroing(m) => {
                route::<Zeroing>(&mut state.zeroing, m, cx).lift(Msg::Zeroing, zeroing_out)
            }
            Msg::BootImport(m) => {
                let fx = route::<faraday_boot_import::BootImport>(&mut state.boot_import, m, cx)
                    .lift(Msg::BootImport, boot_out);
                tell_reading(state, cx);
                fx
            }
            Msg::StickVisit(m) => {
                route::<faraday_stick_visit::StickVisit>(&mut state.stick_visit, m, cx)
                    .lift(Msg::StickVisit, visit_out)
            }
            Msg::Press(press) => Self::update(state, Msg::from(press), cx),
            Msg::File(press) => file(state, press, cx),
            // The list of the boot stick's files comes up on Files, On the stick (F328): Files is
            // shown for it, from the first look and from the stick's return, in a clean process
            // alone (a lock first is the visit's).
            Msg::ImportListed => {
                state.stick_tab = true;
                if cx.view.facts.clean {
                    Effects::none().out(Out::Show)
                } else {
                    Effects::none()
                }
            }
            Msg::Key(key) => typed(state, key, cx),
            Msg::Renamed {
                ticket,
                from,
                to,
                done,
            } => {
                let told = done
                    .is_ok()
                    .then(|| Msg::StickVisit(faraday_stick_visit::Msg::OutRenamed { from, to }));
                renamed(state, ticket, done);
                told.map_or_else(Effects::none, |msg| Effects::none().then(msg))
            }
            Msg::Read(ticket, id, answer) => read(state, ticket, id, answer, cx),
            Msg::AsWritten(id, held) => {
                if held == session::HeldDigest::Whole && state.menus.is_for(id) {
                    state.menus.as_written = Some(id);
                }
                Effects::none()
            }
            Msg::GpgRead(id, answer) => {
                if state.menus.is_for(id)
                    && answer.is_ok_and(|b| faraday_paperkey::RestoreFrom::read(b.expose()).is_ok())
                {
                    state.menus.restores = Some(id);
                }
                Effects::none()
            }
            Msg::Spending(open) => {
                state.menus.spend = open;
                Effects::none()
            }
            Msg::Brought(brought) => {
                let held = cx.view.session.wallets().iter().map(|w| w.id);
                state.wallets_before = (!brought.vaults.is_empty()).then(|| held.collect());
                state.loader.brought(brought)
            }
            Msg::ImportLanded => landed(state, cx),
            Msg::AfterPull(names) => state.loader.after_pull(&names, &cx.view),
            Msg::VisitPulled { load, for_key } => {
                let for_key = for_key.then(|| std::mem::take(&mut state.key_for));
                let loads = state.loader.visit_pulled(&load, for_key, &cx.view);
                Effects::none().out(Out::Pulled).and(loads)
            }
            Msg::ForKey(key_for) => {
                state.key_for = key_for;
                Self::update(state, Msg::StickVisit(faraday_stick_visit::Msg::ForKey), cx)
            }
            Msg::VisitLoad(load) => state.loader.visit_loaded(&load, &cx.view),
            Msg::First(id) => {
                let files = cx.view.session.inbox();
                let first = files.iter().find(|f| f.id == id);
                match first
                    .and_then(|f| crate::offers::button(&cx.view, f, state.menus.spend.as_ref()))
                {
                    Some(offer) => {
                        let press = Press::Files(FilesPress::Offer(offer));
                        Self::update(state, Msg::Press(press), cx)
                    }
                    None => Effects::none(),
                }
            }
            Msg::Unlock(unlock) => state.loader.unlock(unlock),
            Msg::UnlockStop => state.loader.unlock_stop(),
            Msg::UnlockAnswered(ticket, answer) => state.loader.answered(ticket, answer),
            Msg::Put(asked, kind, answer) => state.loader.put(asked, kind, answer, &cx.view),
            Msg::Fetched(ticket, answer) => state.loader.fetched(ticket, answer, cx),
            Msg::Loaded(ticket, done) => state.loader.loaded(ticket, done, &cx.view),
            Msg::WalletAdded(ticket, done) => state.loader.wallet_added(ticket, done, cx),
            Msg::WalletConfirmed(ticket, done) => state.loader.confirmed(ticket, done, cx),
            Msg::Described(text, by) => state.loader.described(&text, by, cx),
            Msg::TakeScanned(name, bytes) => {
                let asked = name.clone();
                Effects::none().change(
                    PutInbox {
                        name,
                        bytes,
                        scanned: true,
                    },
                    asked,
                    |asked, done| {
                        Msg::ScannedPut(
                            asked,
                            done.map_err(|r| r.file_text().unwrap_or_else(rename::no_such_file)),
                        )
                    },
                )
            }
            Msg::KeepScanned(name, bytes) => Effects::none().change(
                PutInbox {
                    name,
                    bytes,
                    scanned: true,
                },
                (),
                |(), done| {
                    Msg::ScannedKept(
                        done.map(|arrived| arrived.name)
                            .map_err(|r| r.file_text().unwrap_or_else(rename::no_such_file)),
                    )
                },
            ),
            Msg::ScannedKept(Ok(name)) => Effects::none().note(Refusal::InFiles(name)),
            Msg::ScannedKept(Err(why)) => Effects::none().note(Refusal::NotKept(why)),
            Msg::ScannedPut(asked, Ok(arrived)) => {
                let fx = Effects::none().out(Out::Landed(Landed::File(arrived.file)));
                // A GPG file has no row on Home to be marked, so where it went is said.
                let gpg = held(&cx.view, arrived.file)
                    .is_some_and(|(_, f)| f.kind == session::FileKind::Gpg);
                if arrived.how == Arrival::Renamed {
                    fx.note(Refusal::KeptAs(asked, arrived.name))
                } else if gpg {
                    fx.note(Refusal::InFiles(arrived.name))
                } else {
                    fx
                }
            }
            Msg::TakeFor(name, bytes, offer) => {
                let asked = name.clone();
                Effects::none().change(
                    PutInbox {
                        name,
                        bytes,
                        scanned: true,
                    },
                    (asked, offer),
                    |(asked, offer), done| {
                        Msg::TakenFor(
                            asked,
                            offer,
                            done.map_err(|r| r.file_text().unwrap_or_else(rename::no_such_file)),
                        )
                    },
                )
            }
            Msg::TakenFor(asked, offer, Ok(arrived)) => {
                let fx = Effects::none().out(Out::Open(offer.offer(arrived.file)));
                if arrived.how == Arrival::Renamed {
                    fx.note(Refusal::KeptAs(asked, arrived.name))
                } else {
                    fx
                }
            }
            Msg::ScannedPut(_, Err(why))
            | Msg::PublicKeyPut(_, Err(why))
            | Msg::TakenFor(_, _, Err(why)) => Effects::none().note(Refusal::NotKept(why)),
            Msg::TakePublicKey(name, bytes) => {
                let asked = name.clone();
                Effects::none().change(
                    PutInbox {
                        name,
                        bytes,
                        scanned: true,
                    },
                    asked,
                    |asked, done| {
                        Msg::PublicKeyPut(
                            asked,
                            done.map_err(|r| r.file_text().unwrap_or_else(rename::no_such_file)),
                        )
                    },
                )
            }
            Msg::PublicKeyPut(asked, Ok(arrived)) => {
                let fx = Effects::none().out(Out::PublicKeyFiled(arrived.file));
                if arrived.how == Arrival::Renamed {
                    fx.note(Refusal::KeptAs(asked, arrived.name))
                } else {
                    fx
                }
            }
            Msg::LoadKey(id) => state.loader.load_key(id, &cx.view),
            Msg::MakeWallet(id, of) => potential::open_seed(state, id, of, &cx.view),
            Msg::MakeWatchOnly(id) => {
                potential::open_account(state, id, &cx.view);
                Effects::none()
            }
            Msg::PotentialRead(ticket, answer) => potential::read(state, ticket, answer),
            Msg::PotentialWorked(ticket, made) => potential::worked(state, ticket, made),
            Msg::PotentialKey(ticket, done) => potential::key_added(state, ticket, done, cx),
            Msg::PotentialWallet(ticket, done) => potential::wallet_added(state, ticket, done, cx),
            Msg::LoadTogether(of) => state.together.start(of, &cx.view),
            Msg::TogetherRead(ticket, answer) => state.together.read(ticket, answer),
            Msg::TogetherAdded(ticket, answer) => state.together.added(ticket, answer, &cx.view),
            // A page of the area was left: each built child hears it, and then a hide, the one
            // place what a page left showed comes off the screen; what it holds stays (03 A13).
            Msg::Left => {
                Self::notice(state, &Notice::Left, cx).and(Self::notice(state, &Notice::Hide, cx))
            }
            Msg::Removed(Ok(())) => Effects::none(),
            Msg::Removed(Err(why)) => Effects::none().note(Refusal::NotRemoved(why)),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // Another page is shown or a lock is under way: nothing of the popups stays, and a
            // rename answered later is dropped.
            Notice::Left => state.menus.close(),
            // Only a change of the sticks moves the tab: the clock's tick, the display and the
            // other facts leave the person's choice alone.
            Notice::Facts(FactsChanged::Sticks) => {
                let came = state.follow_sticks(&cx.view);
                // No seed and no passphrase stands beside a stick.
                let of_seed = |p: &potential::Potential| p.of_seed();
                if came && state.menus.potential.as_ref().is_some_and(of_seed) {
                    state.menus.close();
                }
            }
            Notice::Facts(_) => {}
            Notice::Hide | Notice::LockStopped => {}
            Notice::Shared(Changed::Session(session::Changed::FileGone(id))) => {
                if state.menus.is_for(*id) {
                    state.menus.close();
                }
            }
            Notice::Shared(
                Changed::Session(
                    session::Changed::KeyCame(_)
                    | session::Changed::KeyGone(_)
                    | session::Changed::WalletCame(_)
                    | session::Changed::WalletGone(_)
                    | session::Changed::FileCame(_)
                    | session::Changed::Held(_)
                    | session::Changed::Renamed
                    | session::Changed::HeldReleased(_)
                    | session::Changed::HeldByFlow(_)
                    | session::Changed::Network(_),
                )
                | Changed::Vaults(_)
                | Changed::Settings(_),
            ) => {}
        }
        // The boot import, the visit and zeroing hear every notice: a stick arriving or going is a
        // fact they read.
        let import = <faraday_boot_import::BootImport as Feature>::notice(
            &mut state.boot_import,
            notice,
            cx,
        )
        .lift(Msg::BootImport, boot_out);
        tell_reading(state, cx);
        import
            .and(
                <Zeroing as Feature>::notice(&mut state.zeroing, notice, cx)
                    .lift(Msg::Zeroing, zeroing_out),
            )
            .and(
                <faraday_stick_visit::StickVisit as Feature>::notice(
                    &mut state.stick_visit,
                    notice,
                    cx,
                )
                .lift(Msg::StickVisit, visit_out),
            )
    }

    fn carry(state: &mut State, into: &mut Carried) {
        <faraday_boot_import::BootImport as Feature>::carry(&mut state.boot_import, into);
        <faraday_stick_visit::StickVisit as Feature>::carry(&mut state.stick_visit, into);
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(crate::Press::Files(press)) | Msg::File(press) => match press {
                FilesPress::Menu(id) | FilesPress::Details(id) => {
                    held(view, *id).is_none().then_some(Refusal::Gone)
                }
                FilesPress::Remove(id) => match held(view, *id) {
                    None => Some(Refusal::Gone),
                    Some(_) => view
                        .vaults
                        .key_file_pending(*id)
                        .then_some(Refusal::KeyPending),
                },
                // Only a file waiting for the stick has Rename in its menu.
                FilesPress::Rename(id) => {
                    (!held(view, *id).is_some_and(|(out, _)| out)).then_some(Refusal::Gone)
                }
                // A line the file's menu does not draw is refused, as is a share set with no
                // share file.
                FilesPress::Offer(offer) => match offer.file() {
                    Some(id) if !offered_in(&state.menus, view, id).contains(offer) => {
                        Some(Refusal::Gone)
                    }
                    // Practice restores no GPG key: the line is dimmed, as in a vault's contents.
                    Some(_) => (matches!(offer, crate::Offer::RestoreGpg(_)) && view.mode.practice)
                        .then_some(Refusal::Practice),
                    None => (crate::offers::share_files(view) == 0).then_some(Refusal::Gone),
                },
                // A row the panel does not draw is refused.
                FilesPress::Found(offer) => {
                    let rows = crate::panel::rows(view);
                    let drawn = rows.iter().any(|r| r.offer == Some(*offer));
                    (!drawn).then_some(Refusal::Gone)
                }
                // The row of a vault open now, from a file still in the lists.
                FilesPress::Vault(id) => (held(view, *id).is_none()
                    || !matches!(
                        view.vaults.file_is(*id),
                        faraday_kernel::vaults::FileIs::Open { .. }
                    ))
                .then_some(Refusal::Gone),
                FilesPress::DeleteHold => match state.menus.deleting {
                    Some(id) if held(view, id).is_some() => view
                        .vaults
                        .key_file_pending(id)
                        .then_some(Refusal::KeyPending),
                    _ => Some(Refusal::Gone),
                },
                // Add to vault's sheet is up for a file the menu still offers it for.
                FilesPress::AddGo => match state.menus.adding {
                    Some(id) if offered(view, id).contains(&crate::Offer::AddToVault(id)) => None,
                    _ => Some(Refusal::Gone),
                },
                FilesPress::Kind(_)
                | FilesPress::Pass(_)
                | FilesPress::PassKey(_)
                | FilesPress::UseFaraday => {
                    state.menus.potential.is_none().then_some(Refusal::Gone)
                }
                FilesPress::LoadAlone => match &state.menus.potential {
                    Some(p) if p.loads_alone() => keys_wait(view),
                    Some(_) => Some(Refusal::NothingToMake),
                    None => Some(Refusal::Gone),
                },
                FilesPress::Make => match &state.menus.potential {
                    None => Some(Refusal::Gone),
                    Some(p) => p
                        .of_seed()
                        .then(|| keys_wait(view))
                        .flatten()
                        .or_else(|| p.differs().then_some(Refusal::PassphrasesDiffer))
                        .or_else(|| p.waits().then_some(Refusal::NothingToMake)),
                },
                FilesPress::Close
                | FilesPress::Field
                | FilesPress::Name(_)
                | FilesPress::NameKey(_)
                | FilesPress::RenameGo
                | FilesPress::Tab(_) => None,
                // The confirmation sheet's hold and Cancel act on the wallet whose sheet is up.
                FilesPress::WalletHold | FilesPress::WalletCancel | FilesPress::WalletTick(_) => {
                    state.loader.sheet().is_none().then_some(Refusal::Gone)
                }
                // The account sheet's choices and Cancel act on the export whose sheet is up.
                FilesPress::Account(_) | FilesPress::AccountCancel => state
                    .loader
                    .account_sheet()
                    .is_none()
                    .then_some(Refusal::Gone),
            },
            Msg::Press(crate::Press::StickVisit(p)) => {
                visit_refuses(state, &faraday_stick_visit::Msg::from(p.clone()), view)
            }
            Msg::StickVisit(m) => visit_refuses(state, m, view),
            // The boot import's passphrase and the sheet that makes a wallet stand over every popup:
            // a key their fields did not take goes to none under them.
            Msg::Key(_) if state.boot_import.passphrase_up() || state.menus.potential.is_some() => {
                None
            }
            // A key with no popup of Files' own goes to the visit's: Enter renames there.
            Msg::Key(key) if state.menus.rename.is_none() => {
                visit_refuses(state, &faraday_stick_visit::Msg::Key(*key), view)
            }
            Msg::Press(crate::Press::BootImport(p)) => faraday_boot_import::BootImport::refuses(
                &state.boot_import,
                &faraday_boot_import::Msg::from(p.clone()),
                view,
            )
            .map(Refusal::BootImport),
            Msg::BootImport(m) => {
                faraday_boot_import::BootImport::refuses(&state.boot_import, m, view)
                    .map(Refusal::BootImport)
            }
            Msg::Press(crate::Press::Zeroing(p)) => {
                Zeroing::refuses(&state.zeroing, &faraday_zeroing::Msg::from(p.clone()), view)
                    .map(Refusal::Zeroing)
            }
            Msg::Zeroing(m) => Zeroing::refuses(&state.zeroing, m, view).map(Refusal::Zeroing),
            Msg::ZeroingDeleted { .. }
            | Msg::Key(_)
            | Msg::Renamed { .. }
            | Msg::Read(..)
            | Msg::AsWritten(..)
            | Msg::GpgRead(..)
            | Msg::Brought(_)
            | Msg::AfterPull(_)
            | Msg::VisitPulled { .. }
            | Msg::ForKey(_)
            | Msg::VisitLoad(_)
            | Msg::First(_)
            | Msg::ImportListed
            | Msg::ImportLanded
            | Msg::Unlock(_)
            | Msg::UnlockStop
            | Msg::UnlockAnswered(..)
            | Msg::Put(..)
            | Msg::Fetched(..)
            | Msg::Loaded(..)
            | Msg::WalletAdded(..)
            | Msg::WalletConfirmed(..)
            | Msg::Described(..)
            | Msg::TakeScanned(..)
            | Msg::ScannedPut(..)
            | Msg::KeepScanned(..)
            | Msg::ScannedKept(_)
            | Msg::Spending(_)
            | Msg::TakePublicKey(..)
            | Msg::TakeFor(..)
            | Msg::TakenFor(..)
            | Msg::PublicKeyPut(..)
            | Msg::TogetherRead(..)
            | Msg::TogetherAdded(..)
            | Msg::PotentialRead(..)
            | Msg::PotentialWorked(..)
            | Msg::PotentialKey(..)
            | Msg::PotentialWallet(..)
            | Msg::Removed(_)
            | Msg::Left => None,
            Msg::LoadKey(id) => match held(view, *id) {
                Some((false, _)) => keys_wait(view),
                _ => Some(Refusal::Gone),
            },
            Msg::MakeWallet(id, of) => {
                if potential::has_seed(view, *id, *of) {
                    keys_wait(view)
                } else {
                    Some(Refusal::Gone)
                }
            }
            // A watch-only wallet holds nothing secret: a stick may stay in.
            Msg::MakeWatchOnly(id) => (!potential::has_account(view, *id)).then_some(Refusal::Gone),
            // The seed is no longer listed with several files and not loaded, or keys cannot load.
            Msg::LoadTogether(of) => match crate::together_load::seed_of(view, *of) {
                None => Some(Refusal::Gone),
                Some(_) => keys_wait(view),
            },
        }
    }
}

/// Why no key can load now (the self-test not passed, a stick in the way), as the session pane's
/// Add a key is refused: the session would refuse the key, so the files are not read for it.
pub(crate) fn keys_wait(view: &View<'_>) -> Option<Refusal> {
    faraday_present::keys_wait(view).map(Refusal::Keys)
}

/// A press on the Files page.
fn file(state: &mut State, press: FilesPress, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let menus = &mut state.menus;
    match press {
        FilesPress::Menu(id) => {
            menus.close();
            menus.menu = Some(id);
            menus.as_written = None;
            menus.restores = None;
            return as_written(state, &cx.view, id).and(gpg_read(&cx.view, id));
        }
        FilesPress::Close => menus.close(),
        FilesPress::Rename(id) => {
            let Some((true, file)) = held(&cx.view, id) else {
                return Effects::none();
            };
            let (stem, ext) = names::split(file.name.as_str());
            let stem = faraday_text_field::Plain::filled(faraday_text_field::Rules::public(), stem);
            let ext = Text::of(ext);
            menus.close();
            menus.rename = Some(Renaming {
                file: id,
                stem,
                ext,
                refused: None,
                underway: Underway,
            });
        }
        FilesPress::Field => {}
        FilesPress::Name(p) => {
            if let Some(r) = menus.rename.as_mut() {
                let _ =
                    faraday_text_field::update(&mut r.stem, faraday_text_field::Msg::Press(p), cx);
            }
        }
        FilesPress::NameKey(t) => return typed(state, t.key, cx),
        FilesPress::Tab(stick) => state.stick_tab = stick,
        FilesPress::WalletHold => return state.loader.hold(),
        FilesPress::WalletCancel => return state.loader.cancel(),
        FilesPress::WalletTick(key) => state.loader.tick(key),
        FilesPress::Account(account) => return state.loader.account(account),
        FilesPress::AccountCancel => return state.loader.account_cancel(),
        FilesPress::RenameGo => return rename_go(state, cx),
        FilesPress::Kind(kind) => potential::kind(state, kind),
        FilesPress::Pass(p) => return potential::pressed(state, p, cx),
        FilesPress::PassKey(t) => return potential::typed(state, t, cx),
        FilesPress::UseFaraday => return potential::sample(state, cx),
        FilesPress::Make => return potential::make(state, cx),
        FilesPress::LoadAlone => return potential::load_alone(state),
        FilesPress::Details(id) => {
            menus.close();
            menus.details = Some(Detailing {
                file: id,
                size: None,
                sha: None,
                why: None,
            });
            let ticket = menus.reading.begin();
            return Effects::none().change(ReadFile(id), (ticket, id), |(ticket, id), done| {
                Msg::Read(
                    ticket,
                    id,
                    done.map_err(|r| r.file_text().unwrap_or_else(rename::no_such_file)),
                )
            });
        }
        FilesPress::Remove(id) => {
            menus.close();
            if loss(state, &cx.view, id).is_some() {
                state.menus.deleting = Some(id);
                return Effects::none();
            }
            return remove(id);
        }
        FilesPress::DeleteHold => {
            let Some(id) = menus.deleting.take() else {
                return Effects::none();
            };
            return remove(id);
        }
        // Add to vault asks first, on its own sheet (owner, 2026-12-02).
        FilesPress::Offer(crate::Offer::AddToVault(id)) => {
            menus.close();
            menus.adding = Some(id);
        }
        FilesPress::AddGo => {
            let Some(id) = menus.adding.take() else {
                return Effects::none();
            };
            return Effects::none().out(Out::Open(crate::Offer::AddToVault(id)));
        }
        FilesPress::Vault(id) => {
            return Effects::none().out(Out::Open(crate::Offer::ViewContents(id)));
        }
        FilesPress::Offer(offer) | FilesPress::Found(offer) => {
            menus.close();
            return Effects::none().out(Out::Open(offer));
        }
    }
    Effects::none()
}

/// The session is asked to remove file `id`.
fn remove(id: FileId) -> Effects<Msg, Out> {
    Effects::none().change(RemoveFile(id), 0u8, |_, done| {
        Msg::Removed(done.map_err(|r| r.file_text().unwrap_or_else(rename::no_such_file)))
    })
}

/// The popup's Rename: the name checked, then asked of the session under a new ticket. A name
/// that is not used, or is the file's own, does nothing and the popup stays.
fn rename_go(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(r) = state.menus.rename.as_ref() else {
        return Effects::none();
    };
    let file = r.file;
    let outbox = cx.view.session.outbox();
    let (Ok(Some(to)), Some(from)) = (
        rename::check(r, outbox),
        outbox.iter().find(|f| f.id == file).map(|f| f.name.clone()),
    ) else {
        return Effects::none();
    };
    let ticket = state.menus.waiting.begin();
    let rename = RenameFile {
        file,
        name: to.clone(),
    };
    Effects::none().change(rename, (ticket, from, to), |(ticket, from, to), done| {
        Msg::Renamed {
            ticket,
            from,
            to,
            done: done.map_err(|r| r.file_text().unwrap_or_else(rename::no_such_file)),
        }
    })
}

/// The session's answer to a rename: only the one the popup asked last is taken.
fn renamed(state: &mut State, ticket: Ticket, answer: Result<(), Text>) {
    if !state.menus.waiting.take(ticket) {
        return;
    }
    match answer {
        Ok(()) => state.menus.rename = None,
        Err(words) => {
            if let Some(r) = state.menus.rename.as_mut() {
                r.refused = Some(words);
            }
        }
    }
}

/// The session's answer to a read for Details: only the last one asked, for the file the sheet is
/// up for, is taken. The size and the SHA-256 are kept; the bytes drop here.
fn read(
    state: &mut State,
    ticket: Ticket,
    id: FileId,
    answer: Result<Bytes, Text>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if !state.menus.reading.take(ticket) {
        return Effects::none();
    }
    let Some(d) = state.menus.details.as_mut().filter(|d| d.file == id) else {
        return Effects::none();
    };
    match answer {
        Ok(bytes) => {
            let bytes = bytes.expose();
            d.size = Some(bytes.len() as u64);
            d.sha = Some(faraday_crypto::sha256_whole(cx.compute, bytes));
        }
        Err(words) => d.why = Some(words),
    }
    Effects::none()
}

/// The import is over with its last vault open: the wallets page comes up on the first wallet it
/// loaded that a key held signs for, else the first it loaded (`main`'s `unlock_landed`). With none
/// loaded, or a wallet's own sheet up, the page stays.
fn landed(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(before) = state.wallets_before.take() else {
        return Effects::none();
    };
    if state.loader.sheet().is_some() {
        return Effects::none();
    }
    let session = cx.view.session;
    let signs = |w: &&faraday_kernel::shared::session::WalletView| {
        let mut prints = w.policy.keys().iter().filter_map(|k| k.fingerprint());
        prints.any(|f| session.keys().position_of(f.0).is_some())
    };
    let loaded = || {
        let all = session.wallets().iter();
        all.filter(|w| !before.contains(&w.id))
    };
    match loaded().find(signs).or_else(|| loaded().next()) {
        Some(wallet) => Effects::none()
            .out(Out::WalletMade(wallet.id))
            .out(Out::KeyLoaded),
        None => Effects::none(),
    }
}

/// A key while the Rename popup is up: its characters go into the name, Enter renames, Escape
/// closes. With no popup of the page's own it goes to the stick visit, whose Rename popup of a stick's file takes it the same way.
fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // The boot import's passphrase sheet stands over every popup of the page: its field takes its
    // keys by its own route, and one it did not take goes to no popup under it.
    if state.boot_import.passphrase_up() {
        return Effects::none();
    }
    if state.menus.potential.is_some() {
        let by = faraday_port::event::KeyBy::Hardware;
        return potential::typed(state, faraday_port::event::Typed { key, by }, cx);
    }
    if state.menus.rename.is_none() {
        return Effects::none().then(Msg::StickVisit(faraday_stick_visit::Msg::Key(key)));
    }
    match key {
        Key::Enter => return rename_go(state, cx),
        Key::Escape => state.menus.close(),
        // Every other key is the name field's: its characters at the caret, the caret's moves,
        // Backspace and Delete. The session's words for the last try go with a changed name.
        key => {
            if let Some(r) = state.menus.rename.as_mut() {
                let _ =
                    faraday_text_field::update(&mut r.stem, faraday_text_field::Msg::Key(key), cx);
                if r.stem.last() == faraday_text_field::Last::Typed {
                    r.refused = None;
                }
            }
        }
    }
    Effects::none()
}

/// What zeroing said, as the visit's log keeps it: the same facts, as the visit words them.
fn logged(said: faraday_zeroing::Said) -> faraday_stick_visit::Logged {
    use faraday_stick_visit::Logged as L;
    use faraday_zeroing::{Said as Z, Why};
    match said {
        Z::Deleted(name) => L::Deleted(name),
        Z::NameOnly(name) => L::NameOnly(name),
        Z::NotDeleted(name, kind) => L::NotDeleted(name, kind.failure()),
        Z::FreeZeroed(label) => L::FreeZeroed(label),
        Z::PartitionZeroed(label) => L::PartitionZeroed(label),
        Z::PartitionPasses(label, passes) => L::PartitionPasses(label, passes),
        Z::Stopped(percent) => L::Stopped(percent),
        Z::StoppedBy(percent, Why::Pulled(pulled)) => L::StoppedPulled(percent, pulled.into()),
        Z::StoppedBy(percent, Why::Failed(kind)) => L::StoppedFailed(percent, kind.failure()),
    }
}

use faraday_kernel::session::FileKind;
use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, Notice, Public, ScanFor, SelfTest, View,
};
use faraday_pass_field as pass;
use faraday_port::ask::Memory as AskMemory;
use faraday_port::bytes::Bytes;
use faraday_port::event::Typed;
use faraday_port::storage::{Codes, Read, ReadCodes, StickId, StickInfo};
use faraday_port::values::Medium;
use faraday_port::{Failure, Text};
use faraday_scan_part::Fed;

use crate::kind::{is_png, stem};
use crate::state::{Ask, Contents, Held, Import, Said, Staged, State, Unread, Why};
use crate::{BootImport, Brought, Declined, Found, Msg, Out, Press, Reading, Short, Unlock};

type Fx = Effects<Msg, Out>;

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The boot stick is out: Import reads it; the medium the machine started from.
    StickOut(Medium),
    /// A secret was held or typed since the start: Import is off.
    NotClean,
    /// Import was pressed already: the ticks are fixed and the files are the import's.
    Asked,
    /// The stick holds files other than the ones listed.
    Listing,
    /// No file that Import reads is ticked.
    NothingTicked,
    /// A kind of file Faraday does not read, of this size: it cannot be ticked.
    NotKind(u64),
    /// No vault waits for its passphrase.
    NoVault,
    /// The self-test has not passed: a vault's keys load once it has.
    SelfTest,
    /// A stick is in: the vault is unlocked once it is pulled; the medium the machine started from.
    PullStick(Medium),
}

/// The listing of the import's stick, while it is in.
fn listing<'v>(import: &Import, view: &'v View<'_>) -> Option<&'v StickInfo> {
    view.facts
        .sticks
        .listed
        .iter()
        .find(|s| s.id == import.stick)
}

/// Whether Import can be pressed (`main`'s `import_may_go`): the stick is in, the process is
/// clean, Import was not pressed, the listing is held and still the stick's, and some enabled
/// file is ticked.
fn go_refusal(state: &State, view: &View<'_>) -> Option<Refusal> {
    let Some(import) = state.import.as_ref() else {
        return Some(Refusal::NothingTicked);
    };
    let Some(stick) = listing(import, view) else {
        return Some(Refusal::StickOut(view.facts.medium));
    };
    if !view.facts.clean {
        return Some(Refusal::NotClean);
    }
    if import.asked {
        return Some(Refusal::Asked);
    }
    if !import.lists(stick) {
        return Some(Refusal::Listing);
    }
    (!import.some_ticked()).then_some(Refusal::NothingTicked)
}

/// Whether the vault offered may be unlocked: a vault waits and keys may load.
fn submit_refusal(state: &State, view: &View<'_>) -> Option<Refusal> {
    if state.asked_for().is_none() {
        return Some(Refusal::NoVault);
    }
    if !matches!(view.facts.selftest, SelfTest::Passed) {
        return Some(Refusal::SelfTest);
    }
    (!view.facts.may_load_keys()).then_some(Refusal::PullStick(view.facts.medium))
}

impl Feature for BootImport {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Fx) {
        let mut state = State::new();
        state.looked = carried.take::<crate::Looked>(crate::LOOKED).is_some();
        let fx = look(&mut state, cx);
        (state, fx)
    }

    /// The look at the boot stick is not repeated after a lock (F328 point 6, "A lock").
    fn carry(state: &mut State, into: &mut Carried) {
        if state.looked {
            into.put(crate::LOOKED, &crate::Looked);
        }
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Fx {
        match msg {
            Msg::Press(press) => pressed(state, press, cx),
            Msg::Key(key) => typed(state, key, cx),
            Msg::Read(reading, answer) => read(state, &reading, answer, cx),
            Msg::Codes(reading, answer) => codes(state, &reading, answer, cx),
            Msg::Unlocked(name) => {
                let was = state.open();
                let fx = unlocked(state, &name);
                if was && !state.open() {
                    fx.out(Out::Landed)
                } else {
                    fx
                }
            }
            Msg::Asks(name) => asks(state, &name),
            Msg::NotUnlocked(name, why) => not_unlocked(state, &name, why),
            Msg::Memory(reading, free) => memory(state, &reading, free, cx),
            Msg::Dropped(stick, name) => dropped(state, &stick, &name, cx),
            // The list stands again while the stick is in; with it out the list comes back with
            // the stick (`update` of the sticks).
            Msg::Reopen => {
                let here = state
                    .import
                    .as_ref()
                    .is_some_and(|i| cx.view.facts.sticks.listed.iter().any(|s| s.id == i.stick));
                if here {
                    state.tile = true;
                    Effects::none().out(Out::Listed)
                } else {
                    Effects::none()
                }
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        match notice {
            // The list, the offered vault and what was typed for it stay until a lock (A13); the
            // codes that waited for Load or Leave are given up, as `main` gives them up when the
            // sheet is not the one shown: no words, the picture left as a file.
            Notice::Left => {
                if state.asks.is_empty() {
                    Effects::none()
                } else {
                    state.asks.clear();
                    finish(state, cx)
                }
            }
            Notice::Hide => {
                faraday_kernel::AtLock::hide(&mut state.pass);
                Effects::none()
            }
            Notice::Shared(_) | Notice::LockStopped => Effects::none(),
            Notice::Facts(FactsChanged::Sticks) => sticks(state, cx),
            // The self-test's outcome comes with no notice of its own: the names kept for the
            // pull go out with the first fact after keys may load, the clock's tick at the latest.
            Notice::Facts(
                FactsChanged::Display
                | FactsChanged::Cameras
                | FactsChanged::Time
                | FactsChanged::Downloads
                | FactsChanged::System,
            ) => release(state, &cx.view),
        }
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::Go) => go_refusal(state, view),
            Msg::Press(Press::Tick(id)) => tick_refusal(state, *id),
            Msg::Press(Press::All) => state
                .import
                .as_ref()
                .filter(|i| i.asked)
                .map(|_| Refusal::Asked),
            Msg::Press(Press::Submit) => submit_refusal(state, view),
            Msg::Press(
                Press::Later
                | Press::Cancel
                | Press::Pass(_)
                | Press::PassKey(_)
                | Press::Load
                | Press::Leave,
            )
            | Msg::Key(_)
            | Msg::Read(..)
            | Msg::Codes(..)
            | Msg::Memory(..)
            | Msg::Dropped(..)
            | Msg::Reopen
            | Msg::Unlocked(_)
            | Msg::Asks(_)
            | Msg::NotUnlocked(..) => None,
        }
    }
}

/// A tick names its file, not its place: one that is no longer listed is left alone, one Faraday
/// does not read or one Import has asked for cannot be ticked.
fn tick_refusal(state: &State, id: u32) -> Option<Refusal> {
    let import = state.import.as_ref()?;
    let file = import.files.get(import.place(id)?)?;
    if import.asked {
        Some(Refusal::Asked)
    } else if file.state == Staged::NotRead {
        Some(Refusal::NotKind(file.size))
    } else {
        None
    }
}

fn clear_pass(state: &mut State, cx: &Ctx<'_>) {
    let _ = pass::update(&mut state.pass, pass::Msg::Clear, cx);
}

/// The first look at the boot stick this power-on: with files on it other than the settings
/// file, in a clean process, they are listed by name and size, none read (F130).
fn look(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let Some(boot) = cx.view.facts.sticks.listed.iter().find(|s| s.boot) else {
        return Effects::none();
    };
    // A process that is not clean takes no stick: the look waits for the one after the lock.
    if state.looked || !cx.view.facts.clean {
        return Effects::none();
    }
    state.looked = true;
    if state.import.is_some() || crate::state::own_files(boot).next().is_none() {
        return Effects::none();
    }
    state.import = Some(Import::listed(boot));
    state.tile = true;
    Effects::none().out(Out::Listed)
}

/// Ends the import: nothing waits, and nothing typed for it stays.
fn end(state: &mut State, cx: &Ctx<'_>) -> Fx {
    state.import = None;
    state.tile = false;
    state.asks.clear();
    clear_pass(state, cx);
    Effects::none().out(Out::Ended)
}

/// The sticks changed: the list follows the stick that stays in, comes back with the stick that
/// returns with its listing, and ends with any other; a stick pulled fails the reads it had not
/// answered, and loads what waited for the pull.
fn sticks(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let view = &cx.view;
    let mut fx = Effects::none();
    // The list comes back only when every stick in is a boot stick; with another in, the stick
    // is visited and the import waits (`main`'s `import_keeps_home`).
    let boots = view.facts.sticks.listed.iter().all(|s| s.boot);
    // Any other stick arriving takes the list down; only the import's stick coming back puts it
    // up again (`main`'s `stick_arrived`).
    if state
        .import
        .as_ref()
        .is_some_and(|i| view.facts.sticks.listed.iter().any(|s| s.id != i.stick))
    {
        state.tile = false;
    }
    let mut pulled = false;
    if state.import.is_none() {
        fx = look(state, cx);
    } else if let Some(import) = state.import.as_mut() {
        let here = view
            .facts
            .sticks
            .listed
            .iter()
            .find(|s| s.id == import.stick);
        let boot = view.facts.sticks.listed.iter().find(|s| s.boot);
        match (here, import.in_stick) {
            // Stayed in: a file deleted or written leaves the list; new files never join.
            (Some(stick), true) => {
                if !import.asked {
                    import.follow(stick);
                    if import.files.is_empty() {
                        return end(state, cx);
                    }
                }
            }
            // Came back by its own id: the same listing resumes, any other ends the import.
            (Some(stick), false) => {
                if import.asked {
                    import.in_stick = true;
                } else if !boots {
                    // Visited with the other stick; the list waits for it to be pulled.
                } else if stick.boot && import.lists(stick) {
                    import.in_stick = true;
                    state.tile = true;
                    fx = fx.out(Out::Listed);
                } else {
                    return end(state, cx);
                }
            }
            // Pulled: what was not answered never will be.
            (None, true) => {
                import.in_stick = false;
                import.memory = false;
                for f in import
                    .files
                    .iter_mut()
                    .filter(|f| f.state == Staged::Reading)
                {
                    f.state = Staged::Failed(Why::Gone);
                }
                clear_pass(state, cx);
                pulled = true;
            }
            // The boot stick back under another id, with the listing the list shows.
            (None, false) => {
                if let Some(b) = boot.filter(|_| !import.asked && boots) {
                    if import.lists(b) {
                        import.stick = b.id.clone();
                        import.in_stick = true;
                        state.tile = true;
                        fx = fx.out(Out::Listed);
                    } else {
                        return end(state, cx);
                    }
                }
            }
        }
    }
    // What waited for the pull is finished with it, a vault that came too or not.
    if pulled {
        fx = fx.and(finish(state, cx));
    }
    fx.and(release(state, view))
}

/// The names kept for the pull go out once keys may load (the self-test passed, no stick in).
fn release(state: &mut State, view: &View<'_>) -> Fx {
    if view.facts.may_load_keys() && !state.load_after.is_empty() {
        let names = core::mem::take(&mut state.load_after);
        return Effects::none().out(Out::LoadAfterPull(names));
    }
    Effects::none()
}

fn pressed(state: &mut State, press: Press, cx: &Ctx<'_>) -> Fx {
    match press {
        Press::Tick(id) => {
            if let Some(import) = state.import.as_mut()
                && let Some(at) = import.place(id)
                && import.enabled(&import.files[at])
            {
                let name = import.files[at].name.clone();
                if let Some(i) = import.skip.iter().position(|n| *n == name) {
                    import.skip.remove(i);
                } else {
                    import.skip.push(name);
                }
            }
            Effects::none()
        }
        Press::All => {
            if let Some(import) = state.import.as_mut() {
                let enabled: Vec<Text> = import
                    .files
                    .iter()
                    .filter(|f| import.enabled(f))
                    .map(|f| f.name.clone())
                    .collect();
                if enabled.is_empty() {
                    return Effects::none();
                }
                if enabled.iter().any(|n| !import.skip.contains(n)) {
                    for name in enabled {
                        if !import.skip.contains(&name) {
                            import.skip.push(name);
                        }
                    }
                } else {
                    import.skip.clear();
                }
            }
            Effects::none()
        }
        Press::Go => go(state),
        Press::Later => {
            // The list gives Files back; the import waits.
            state.tile = false;
            clear_pass(state, cx);
            Effects::none().out(Out::Later)
        }
        Press::Submit => submit(state),
        Press::Cancel => {
            clear_pass(state, cx);
            let Some(name) = state.asked_for().cloned() else {
                return Effects::none();
            };
            // An unlock under way is stopped: the vault skipped opens nothing later.
            let fx = if state.trying() {
                Effects::none().out(Out::Stop)
            } else {
                Effects::none()
            };
            fx.and(unlocked(state, &name))
        }
        Press::Pass(press) => {
            let _ = pass::update(&mut state.pass, pass::Msg::Press(press), cx);
            Effects::none()
        }
        Press::PassKey(t) => typed(state, t, cx),
        Press::Load => answer(state, true, cx),
        Press::Leave => answer(state, false, cx),
    }
}

/// Import pressed: the ticked files, and those alone, are asked of the stick; once every one is
/// answered, what they held is handed on. A ticked vault file waits for what this computer has
/// free first, and is not read where it does not fit (`main`'s `import_go`).
fn go(state: &mut State) -> Fx {
    state.round = state.round.wrapping_add(1);
    let round = state.round;
    let Some(import) = state.import.as_mut() else {
        return Effects::none();
    };
    import.asked = true;
    import.round = round;
    let skip = import.skip.clone();
    let mut vault = false;
    for f in import.files.iter_mut() {
        if f.state == Staged::Listed && !skip.contains(&f.name) {
            f.state = Staged::Reading;
            vault |= f.vault;
        }
    }
    if vault {
        import.memory = true;
        return Effects::none().ask(
            AskMemory,
            Reading {
                round,
                name: Text::default(),
            },
            Msg::Memory,
        );
    }
    reads(import)
}

/// Asks the stick for every file waiting to be read.
fn reads(import: &Import) -> Fx {
    let mut fx = Effects::none();
    for f in import.files.iter().filter(|f| f.state == Staged::Reading) {
        let reading = Reading {
            round: import.round,
            name: f.name.clone(),
        };
        let stick = import.stick.clone();
        let name = f.name.clone();
        fx = if is_png(&f.name) {
            fx.ask(ReadCodes { stick, name }, reading, Msg::Codes)
        } else {
            fx.ask(Read { stick, name }, reading, Msg::Read)
        };
    }
    fx
}

/// Why a vault file of `size` bytes is not read, by what is free (`main`'s `read_refusal`): the
/// file and a copy beside it must fit; not knowing, a file over 4 MiB is not read.
fn short(size: u64, free: Option<u32>) -> Option<Why> {
    const MIB: u64 = 1024 * 1024;
    match free {
        Some(free) => {
            let need = u32::try_from(size.saturating_mul(2).div_ceil(MIB)).unwrap_or(u32::MAX);
            (need > free).then_some(Why::Memory { need, free })
        }
        None => (size > 4 * MIB).then_some(Why::MemoryUnknown),
    }
}

/// What this computer has free, for the pressing that asked: the vault files that do not fit are
/// not read, the rest are asked for. Any other answer is dropped.
fn memory(state: &mut State, reading: &Reading, free: Option<u32>, cx: &Ctx<'_>) -> Fx {
    let Some(import) = state.import.as_mut() else {
        return Effects::none();
    };
    if !import.memory || !import.asked || import.round != reading.round {
        return Effects::none();
    }
    import.memory = false;
    for f in import
        .files
        .iter_mut()
        .filter(|f| f.state == Staged::Reading && f.vault)
    {
        if let Some(why) = short(f.size, free) {
            f.state = Staged::Failed(why);
        }
    }
    let fx = reads(import);
    fx.and(finish(state, cx))
}

/// A file of the import's stick was deleted or written over by Faraday: the list drops it at
/// once, and the import ends with none left.
fn dropped(state: &mut State, stick: &StickId, name: &str, cx: &Ctx<'_>) -> Fx {
    let Some(import) = state.import.as_mut().filter(|i| i.stick == *stick) else {
        return Effects::none();
    };
    import.drop_name(name);
    if import.files.is_empty() {
        end(state, cx)
    } else {
        Effects::none()
    }
}

/// An answer for the file this reading names, while the import waits for it: any other is
/// dropped.
fn waiting(state: &State, reading: &Reading) -> Option<usize> {
    let import = state.import.as_ref()?;
    if import.round != reading.round || !import.asked {
        return None;
    }
    import.waiting(&reading.name)
}

fn read(state: &mut State, reading: &Reading, answer: Result<Bytes, Failure>, cx: &Ctx<'_>) -> Fx {
    let Some(at) = waiting(state, reading) else {
        return Effects::none();
    };
    if let Some(import) = state.import.as_mut() {
        match answer {
            Ok(bytes) => {
                // What it is comes from what it holds, whatever its name or the listing's mark.
                let kind =
                    faraday_secrets::classify(cx.compute, reading.name.as_str(), bytes.expose());
                let file = &mut import.files[at];
                file.state = if kind == FileKind::Vault {
                    Staged::Vault
                } else {
                    Staged::Read(kind)
                };
                let from = file.id;
                import.push_plain(Held {
                    name: reading.name.clone(),
                    bytes,
                    from,
                    words: false,
                    kind: Contents(kind),
                });
            }
            Err(failure) => import.files[at].state = Staged::Failed(why(failure)),
        }
    }
    finish(state, cx)
}

fn why(failure: Failure) -> Why {
    match failure {
        Failure::Gone => Why::Gone,
        other => Why::Failed(other),
    }
}

/// A picture's codes, read as the camera reads them (`main`'s `import_codes`): a seed's digits
/// become its words, 16 or 32 bytes of text that read as a seed too wait for the person's answer,
/// and every other code goes through a scan of this picture's own, so that a transfer in parts
/// started elsewhere is not mixed in. A code read whole comes in as the file it holds; one of no
/// kind Files takes does not, and a secret the scan names is refused.
fn codes(state: &mut State, reading: &Reading, answer: Result<Codes, Failure>, cx: &Ctx<'_>) -> Fx {
    let Some(at) = waiting(state, reading) else {
        return Effects::none();
    };
    let State { import, asks, .. } = state;
    if let Some(import) = import.as_mut() {
        match answer {
            Ok(found) => {
                let from = import.files[at].id;
                let mut said = Said {
                    codes: found.codes.len(),
                    ..Said::default()
                };
                let mut scan = faraday_scan_part::State::new();
                // The picture itself is not kept: what its codes hold is imported.
                for code in &found.codes {
                    let code = code.expose();
                    // 16 or 32 bytes of text that read as a CompactSeedQR: loaded only on the
                    // person's word.
                    if faraday_intake::is_compact_text(code) {
                        asks.push(Ask {
                            name: reading.name.clone(),
                            code: Bytes::new(code.clone()),
                            from,
                        });
                    } else if let Some(text) = faraday_intake::seedqr_words(code) {
                        import.push_words(
                            &reading.name,
                            from,
                            Bytes::new(text.as_bytes().to_vec()),
                        );
                        said.kinds.push(FileKind::Words);
                    } else if let Fed::Whole(whole) = scan.feed(cx.compute, ScanFor::File, code) {
                        let name = whole.named().cloned().unwrap_or_else(|| {
                            Text::fill("{}.{}", &[stem(&reading.name), whole.ext()])
                        });
                        let kind =
                            faraday_secrets::classify(cx.compute, name.as_str(), whole.bytes());
                        if kind == FileKind::Other {
                            said.why = Some(Unread::NotAPsbt);
                        } else {
                            let bytes = Bytes::new(whole.bytes().to_vec());
                            import.push_code(&name, from, bytes, kind);
                            said.kinds.push(kind);
                        }
                    }
                }
                if said.why.is_none() {
                    said.why = scan.note().cloned().map(Unread::Noted);
                }
                import.files[at].state = Staged::Codes(said);
            }
            Err(failure) => import.files[at].state = Staged::Failed(why(failure)),
        }
    }
    finish(state, cx)
}

/// The answer to the first code waiting: Load puts its words in as a file, Leave loads nothing.
fn answer(state: &mut State, load: bool, cx: &Ctx<'_>) -> Fx {
    if state.asks.is_empty() {
        return Effects::none();
    }
    let ask = state.asks.remove(0);
    if load
        && let Some(text) = faraday_intake::seedqr_words(ask.code.expose())
        && let Some(import) = state.import.as_mut()
    {
        import.push_words(&ask.name, ask.from, Bytes::new(text.as_bytes().to_vec()));
        if let Some(at) = import.place(ask.from)
            && let Staged::Codes(said) = &mut import.files[at].state
        {
            said.kinds.push(FileKind::Words);
        }
    }
    finish(state, cx)
}

/// Once every file Import asked for is answered, and no code waits for its answer, what they held
/// is handed on: the files, with the wallets and keys in them, to the Inbox's loader, and the
/// vaults into Files, locked, each then offered its Unlock.
fn finish(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let State {
        import,
        asks,
        load_after,
        tile,
        ..
    } = state;
    let Some(imp) = import.as_mut() else {
        return Effects::none();
    };
    if !imp.asked || imp.unlocking.is_some() || imp.reading() || !asks.is_empty() {
        return Effects::none();
    }
    // The reads are over: the list step is over with them.
    *tile = false;
    let not_read = imp
        .files
        .iter()
        .filter(|f| matches!(f.state, Staged::Failed(_)))
        .count();
    let why = imp.files.iter().find_map(|f| match &f.state {
        Staged::Failed(Why::Memory { need, free }) => Some(Short::Needs {
            need: *need,
            free: *free,
        }),
        Staged::Failed(Why::MemoryUnknown) => Some(Short::Unknown),
        Staged::Failed(Why::Gone | Why::Failed(_))
        | Staged::Listed
        | Staged::NotRead
        | Staged::Reading
        | Staged::Vault
        | Staged::Read(_)
        | Staged::Codes(_) => None,
    });
    let keys_wait = !cx.view.facts.may_load_keys();
    let mut files = Vec::new();
    let mut vaults = Vec::new();
    let mut secrets: Vec<Text> = Vec::new();
    for held in core::mem::take(&mut imp.items) {
        let place = imp.place(held.from);
        let file = place.map(|p| &imp.files[p]);
        let from = file.map_or_else(Text::default, |f| f.name.clone());
        let kind = held.kind.0;
        let vault = kind == FileKind::Vault;
        let secret = faraday_secrets::exposure(kind) == faraday_secrets::Exposure::Secret;
        // With keys waiting, every file but a vault and a file of one key line (to be opened,
        // a hex one may be a hash) is held for the pull, whatever its name says (`main`).
        if keys_wait && !vault && kind != FileKind::KeyLine {
            load_after.push(held.name.clone());
        }
        if secret && !secrets.contains(&from) {
            secrets.push(from.clone());
        }
        let found = Found {
            name: held.name.clone(),
            bytes: held.bytes,
            from,
            words: held.words,
            kind,
            secret,
        };
        if vault {
            vaults.push(found);
        } else {
            files.push(found);
        }
    }
    let names: Vec<Text> = vaults.iter().map(|v| v.name.clone()).collect();
    let brought = Brought {
        label: imp.label.clone(),
        stick: imp.stick.clone(),
        files,
        vaults,
        secrets,
        keys_wait,
        not_read,
        why,
    };
    if names.is_empty() {
        *import = None;
    } else {
        imp.unlocking = Some(names);
    }
    let ended = import.is_none();
    let fx = Effects::none().out(Out::Brought(brought));
    if ended { fx.out(Out::Ended) } else { fx }
}

/// The vault offered is unlocked with the passphrase typed.
fn submit(state: &mut State) -> Fx {
    let Some(vault) = state.asked_for().cloned() else {
        return Effects::none();
    };
    let Some(import) = state.import.as_mut() else {
        return Effects::none();
    };
    // One try at a time: the answer of the one under way ends it.
    if import.trying {
        return Effects::none();
    }
    import.trying = true;
    import.error = None;
    // The text moves out whole and the field is left empty: it is wiped on the answer, whatever it is.
    let passphrase = state.pass.take();
    Effects::none().out(Out::Unlock(Unlock { vault, passphrase }))
}

/// A key typed for the passphrase; Enter unlocks the vault offered where Unlock is not refused.
fn typed(state: &mut State, Typed { key, by }: Typed, cx: &Ctx<'_>) -> Fx {
    if !state.passphrase_up() {
        return Effects::none();
    }
    let _ = pass::update(&mut state.pass, pass::Msg::Key(key, by.into()), cx);
    match state.pass.last() {
        pass::Last::Enter if submit_refusal(state, &cx.view).is_none() => submit(state),
        pass::Last::Nothing
        | pass::Last::Typed
        | pass::Last::Refused(_)
        | pass::Last::Enter
        | pass::Last::Escape
        | pass::Last::Moved
        | pass::Last::Ignored => Effects::none(),
    }
}

/// The vault owner left the vault offered locked: the page says why under its field (the field is
/// empty, the text went to the owner) and the vault stays offered. An answer for a vault no longer
/// offered, or with no try out, is dropped.
fn not_unlocked(state: &mut State, name: &Text, why: Declined) -> Fx {
    if state.offered() != Some(name) {
        return Effects::none();
    }
    if let Some(import) = state.import.as_mut()
        && (import.trying || import.asking)
    {
        import.trying = false;
        import.asking = false;
        import.error = Some(why);
    }
    Effects::none()
}

/// The vault owner asks something of the vault offered: its field goes, and the next vault's waits.
fn asks(state: &mut State, name: &Text) -> Fx {
    if state.offered() != Some(name) {
        return Effects::none();
    }
    if let Some(import) = state.import.as_mut() {
        import.trying = false;
        import.error = None;
        import.asking = true;
    }
    Effects::none()
}

/// The vault was unlocked: it is no longer offered.
fn unlocked(state: &mut State, name: &Text) -> Fx {
    if state.offered() != Some(name) {
        return Effects::none();
    }
    let mut fx = Effects::none();
    if let Some(import) = state.import.as_mut()
        && let Some(names) = import.unlocking.as_mut()
    {
        names.remove(0);
        import.trying = false;
        import.asking = false;
        import.error = None;
        if names.is_empty() {
            state.import = None;
            fx = fx.out(Out::Ended);
        }
    }
    fx
}

use faraday_bip::keys::{Fingerprint, Network};
use faraday_crypto::work::Compute;
use faraday_kernel::session::{
    AddKey, AddRefusal, AddWallet, Admit, KeyInput, PassphraseThen, PassphrasedKey, PutOutbox,
    ReadFile, WalletSource, WithPassphrase,
};
use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, Job, JobKind, Notice, Public, ScanFor, View,
};
use faraday_pass_field as pass;
use faraday_port::event::Key;
use faraday_port::values::Medium;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::msg::{Added, Chosen, Made, Passphrased, Piece, Scanned, Step};
use crate::read::{Opening, Problem as ReadProblem, Sheet as ReadSheet, Source};
use crate::shape::cosigner_key;
use crate::state::Lacks;
use crate::state::Taken;
use crate::sweep::{self, Problem as SweepProblem, Sheet as SweepSheet};
use crate::words::sign_error_text;
use crate::{Msg, Out, Press, Seeds, State};

/// The job that works out a key from words and a passphrase.
pub(crate) const WORK: JobKind = JobKind("seeds.work");

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// Practice takes no private key: it is an online computer.
    Practice,
    /// A stick is in the way of keys; the medium it is.
    Stick(Medium),
    /// No free slot to tick.
    NoFreeSlot,
}

impl Feature for Seeds {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(p) => press(state, p, cx),
            Msg::Key(k) => typed(state, k, cx),
            Msg::Open(o) => open(state, o, false, cx),
            Msg::Carry(c) => {
                state.read_mut().carried = Some(c);
                Effects::none()
            }
            Msg::Forget => {
                state.read_mut().carried = None;
                Effects::none()
            }
            Msg::SweepKey(text) => sweep_from_card(state, &text, cx),
            Msg::SpendSeed(wallet, bytes) => {
                let all = Text::from_utf8_lossy(bytes.expose());
                spend_seed(state, wallet, home_seed(bytes.expose(), all.trim()), cx)
            }
            Msg::SpendOpened(wallet, opening) => spend_seed(state, wallet, opening, cx),
            Msg::SpendWords(file) => Effects::none().change(ReadFile(file), (), |(), done| {
                Msg::SpendWordsRead(done.ok())
            }),
            Msg::SpendWordsRead(Some(bytes)) => spend_words(bytes.expose(), cx),
            Msg::SpendWordsRead(None) => Effects::none().out(Out::NotASeed),
            Msg::SpendWordsAdded(fp, Ok(())) => Effects::none()
                .note(crate::words::Said::Added(fp))
                .out(Out::CameFromFile(fp)),
            Msg::SpendWordsAdded(_, Err(why)) => Effects::none().out(Out::NotLoaded(why)),
            Msg::Code(on, bytes) => code(state, on, bytes.expose().as_slice(), cx),
            Msg::CodeOpened(on, opening) => seed_read(state, on, opening, cx),
            Msg::Back => {
                if let Some(s) = state.sweep_mut().sheet.as_mut() {
                    s.scanning = false;
                }
                Effects::none()
            }
            Msg::SweepLeft => {
                state.sweep_mut().set_away(true);
                Effects::none()
            }
            Msg::SweepBack => {
                state.sweep_mut().set_away(false);
                Effects::none()
            }
            Msg::Worked { ticket, step, fp } => worked(state, ticket, step, fp, cx),
            Msg::Added {
                ticket,
                wallet,
                n,
                done,
            } => added(state, ticket, wallet, n, done, cx),
            Msg::WalletAdded { wallet, n, done } => match done {
                Added::Key(key) => {
                    let fx = wallet_key_in(wallet, n, key, cx);
                    if still_short(&cx.view, wallet) {
                        fx.out(Out::ScanOn(wallet))
                    } else {
                        fx
                    }
                }
                Added::Duplicate => Effects::none()
                    .note(ReadProblem::KeyAlready(n + 1))
                    .out(Out::ScanOn(wallet)),
                Added::Refused(why) => Effects::none()
                    .note(ReadProblem::Taken(why))
                    .out(Out::ScanOn(wallet)),
            },
            Msg::Passphrased {
                ticket,
                plain,
                done,
            } => passphrased(state, ticket, plain, done),
            Msg::Made(m) => made(state, m),
            Msg::Put(_) => Effects::none(),
            Msg::Slide { id, value } => {
                slide(state, id, value);
                Effects::none()
            }
            Msg::Timing(on) => {
                state.timing_mut().out = on;
                Effects::none()
            }
            Msg::Timed(ms) => {
                let _ = state.timing_mut().finish(ms);
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Hide => faraday_kernel::AtLock::hide(state),
            // A stick arriving: the passphrase pair takes no typing, and what was typed into it
            // and the key it made are dropped.
            Notice::Facts(FactsChanged::Sticks) => {
                if cx.view.facts.stick_in()
                    && let Some(s) = state.read_mut().sheet.as_mut()
                {
                    // An add already out keeps its ticket: its answer still takes the key.
                    if !s.add_out {
                        s.cancel_job();
                    }
                }
            }
            Notice::Facts(FactsChanged::Time) => return paused(state, cx),
            // Nothing else: a page left keeps what was given until a lock, and the runtime's hide
            // takes it off the screen (A13), as the default `notice` does.
            _ => {}
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let medium = view.facts.medium;
        match msg {
            Msg::Press(Press::SweepOpen) if view.mode.practice => Some(Refusal::Practice),
            // A press on a passphrase field with a stick in is the field's to refuse: it takes no
            // press and says the stick is in, in place of its content.
            // The Krux code waits for the stick to be out.
            Msg::Press(Press::Kef) if !view.facts.may_load_keys() => Some(Refusal::Stick(medium)),
            Msg::Press(Press::Piece(Piece::Tick(fp)))
                if !state.shape().ticked().contains(fp) && state.shape().ticks_full() =>
            {
                Some(Refusal::NoFreeSlot)
            }
            _ => None,
        }
    }
}

fn network_of(view: &View<'_>) -> Network {
    view.mode.network
}

/// The fingerprint of the key the words make with `passphrase`, read as the session reads them,
/// no key held for it: costs a PBKDF2 and an elliptic-curve multiplication. The key itself is
/// loaded by the session's store, which refuses it before the self-test has passed.
fn fingerprint_of(c: &Compute, words: &str, passphrase: &str) -> Option<Fingerprint> {
    faraday_keys::identity::fingerprint_of_words(c, words, passphrase).ok()
}

/// What the key store refused, as a value the sheet words.
fn taken(r: &faraday_keys::Refusal) -> Taken {
    use faraday_keys::Refusal as K;
    match r {
        K::Words(t) => Taken::Words(t.clone()),
        K::StickAttached(_) => Taken::Stick,
        K::NotAllowed(_) => Taken::NotAllowed,
        K::SelfTest => Taken::SelfTest,
        K::Duplicate(_)
        | K::WrongKey { .. }
        | K::NotOfWallet { .. }
        | K::NotAWallet(_)
        | K::Network { .. }
        | K::SilentDiffers(_)
        | K::SilentOtherKey { .. }
        | K::NotYourKey(_)
        | K::NotBackedUp(_)
        | K::Unconfirmed
        | K::AccountUnchosen
        | K::MuSigOneSeed
        | K::NameTaken(_)
        | K::NoSuchFile
        | K::OtherBytes(_)
        | K::SigningUnavailable
        | K::Moving
        | K::SecretNotHeld
        | K::Unfinished => Taken::Other,
    }
}

// ---- the seed passphrase sheet ----

/// Which of a wallet's keys a fingerprint is.
enum Found {
    /// The wallet's key at this place, not held here.
    Missing(usize),
    /// The wallet's key at this place, held here already.
    Here(usize),
    None,
}

fn found(view: &View<'_>, wallet: faraday_kernel::WalletId, fp: Fingerprint) -> Found {
    let Some(w) = view.session.wallet(wallet) else {
        return Found::None;
    };
    match w
        .policy
        .keys()
        .iter()
        .position(|k| k.fingerprint() == Some(fp))
    {
        Some(n) if view.session.keys().position(fp).is_some() => Found::Here(n),
        Some(n) => Found::Missing(n),
        None => Found::None,
    }
}

/// A seed was read: the sheet asks how it loads. Words that are no BIP-39 seed go to Add a key as
/// typed words, which says what is wrong with them; those Add a key's own Scan read (`entry`) go
/// back to it with what it was begun for kept.
fn open(state: &mut State, o: Opening, entry: bool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let view = &cx.view;
    // A carried passphrase is for this read alone, seed or not.
    let carried = state.read_mut().carried.take();
    let fx = Effects::none();
    let plain = match &o.source {
        Source::Words(w) => fingerprint_of(cx.compute, w.as_str(), ""),
        Source::Loaded(fp) => Some(*fp),
    };
    let plain_mode = o.wallet.is_none() && o.spend.is_none();
    if plain.is_none() && plain_mode {
        if let Source::Words(words) = o.source {
            let passphrase = carried.unwrap_or_default();
            return fx.out(if entry {
                Out::Entered { words, passphrase }
            } else {
                Out::Typed { words, passphrase }
            });
        }
        return fx;
    }
    // A loaded key with words and no passphrase asks first; one without words, or that has one,
    // is taken as it is.
    if let Source::Loaded(fp) = &o.source {
        let asks = view
            .session
            .keys()
            .find(*fp)
            .is_some_and(|k| k.has_words() && (!k.has_passphrase || o.spend.is_some()));
        if !asks {
            return fx;
        }
    }
    let adding = carried.is_some()
        || matches!(
            o.spend,
            Some(
                crate::read::ForSpendBackup::Guess
                    | crate::read::ForSpendBackup::Replace
                    | crate::read::ForSpendBackup::Stray
            )
        );
    let mut sheet = ReadSheet::new(o, plain, adding);
    if let Some(c) = carried {
        let _ = pass::update(&mut sheet.pass, pass::Msg::Fill(c), cx);
        sheet.typing = false;
    }
    // "Key 2 of Savings": the loaded wallet that has the key.
    sheet.key_of = plain.and_then(|fp| {
        view.session
            .wallets()
            .iter()
            .find_map(|w| match found(view, w.id, fp) {
                Found::Missing(n) | Found::Here(n) => Some((n + 1, w.name.clone())),
                Found::None => None,
            })
    });
    state.read_mut().sheet = Some(sheet);
    fx
}

fn close(state: &mut State) {
    state.read_mut().sheet = None;
}

fn press(state: &mut State, p: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // While the add is out the sheet holds: Cancel and the rest wait for the answer.
    if state.read().sheet().is_some_and(|s| s.add_out) {
        return Effects::none();
    }
    // The Sweep sheet kept off the screen takes no press (A13); SweepOpen opens a new one.
    if state.sweep().away()
        && matches!(
            p,
            Press::SweepField
                | Press::SweepKey(_)
                | Press::SweepUse
                | Press::SweepHold
                | Press::SweepScan
                | Press::SweepShowQr
                | Press::SweepDone
        )
    {
        return Effects::none();
    }
    match p {
        Press::Plain => choose(state, false, cx),
        Press::WithPass => {
            let Some(s) = state.read_mut().sheet.as_mut() else {
                return Effects::none();
            };
            // The two fields alike, then not empty.
            if s.pass.differ() {
                s.problem = Some(ReadProblem::Differ);
                Effects::none()
            } else if s.pass.is_empty() {
                s.problem = Some(ReadProblem::TypePassphrase);
                Effects::none()
            } else {
                choose(state, true, cx)
            }
        }
        Press::AddPass => {
            if let Some(s) = state.read_mut().sheet.as_mut() {
                s.adding = true;
                s.typing = true;
                s.problem = None;
                let _ = pass::update(&mut s.pass, pass::Msg::Focus(pass::Which::First), cx);
            }
            Effects::none()
        }
        // A key typed in a passphrase field, by the route the runtime sends it through.
        Press::PassKey(t) => typed_pass(state, t.key, t.by.into(), cx),
        Press::Pass(p) => {
            if let Some(s) = state.read_mut().sheet.as_mut() {
                s.typing = true;
                let _ = pass::update(&mut s.pass, pass::Msg::Press(p), cx);
                s.cancel_job();
            }
            Effects::none()
        }
        Press::Cancel => {
            close(state);
            Effects::none().out(Out::Closed)
        }
        Press::Skip => {
            close(state);
            Effects::none().out(Out::Skipped)
        }
        Press::Xor => {
            let Some(s) = state.read_mut().sheet.take() else {
                return Effects::none();
            };
            match s.source {
                Source::Words(w) if s.xor => Effects::none().out(Out::Xor(w)),
                Source::Words(_) | Source::Loaded(_) => {
                    state.read_mut().sheet = None;
                    Effects::none()
                }
            }
        }
        Press::Kef => {
            let Some(e) = state.read_mut().sheet.as_mut().and_then(|s| s.kef.take()) else {
                return Effects::none();
            };
            close(state);
            Effects::none().out(Out::Kef(e))
        }
        Press::SweepOpen => {
            let network = network_of(&cx.view);
            state.sweep_mut().sheet = Some(SweepSheet::new(network));
            Effects::none()
        }
        Press::SweepField => {
            if let Some(s) = state.sweep_mut().sheet.as_mut() {
                s.typing = true;
            }
            Effects::none()
        }
        Press::SweepKey(t) if state.sweep().sheet().is_some_and(SweepSheet::typing) => {
            typed_wif(state, t.key, cx)
        }
        Press::SweepKey(_) => Effects::none(),
        Press::SweepScan => match state.sweep_mut().sheet.as_mut() {
            Some(s) => {
                s.scanning = true;
                s.problem = None;
                Effects::none().out(Out::Scan(ScanFor::Sweep))
            }
            None => Effects::none(),
        },
        Press::SweepUse => sweep_use(state, cx),
        Press::SweepHold => sweep_sign(state, cx),
        Press::SweepShowQr => sweep_qr(state, cx),
        Press::SweepDone => {
            state.sweep_mut().sheet = None;
            Effects::none().out(Out::Swept)
        }
        Press::Piece(p) => piece(state, p, cx),
    }
}

/// The job's input: the words read and the passphrase to hash them with.
struct Work {
    ticket: u32,
    step: Step,
    words: SecretText,
    passphrase: SecretText,
}

fn work(w: Work, c: &Compute) -> Msg {
    Msg::Worked {
        ticket: w.ticket,
        step: w.step,
        fp: fingerprint_of(c, w.words.as_str(), w.passphrase.as_str()),
    }
}

/// Starts the job for the words the camera read; the passphrase it hashes is kept on the sheet
/// for the answer. A loaded key's words stay in the session: it works the key out in its own job
/// (`WithPassphrase`, answering the fingerprint and adding nothing).
fn start(state: &mut State, step: Step, passphrase: SecretText) -> Effects<Msg, Out> {
    let showing = matches!(step, Step::With);
    let ticket = state.read_mut().ticket();
    let Some(s) = state.read_mut().sheet.as_mut() else {
        return Effects::none();
    };
    let words = match &s.source {
        Source::Words(words) => words,
        Source::Loaded(fp) => {
            let key = fp.0;
            s.job = Some(ticket);
            s.showing = showing;
            s.typed_at = None;
            s.job_pass = Some(SecretText::of(passphrase.as_str()));
            return Effects::none().change(
                WithPassphrase {
                    key,
                    passphrase,
                    then: PassphraseThen::Fingerprint,
                },
                (ticket, step),
                |(ticket, step), done| Msg::Worked {
                    ticket,
                    step,
                    fp: done.ok().map(|k| k.fingerprint),
                },
            );
        }
    };
    let words = SecretText::of(words.as_str());
    s.job = Some(ticket);
    s.showing = showing;
    s.typed_at = None;
    s.job_pass = Some(SecretText::of(passphrase.as_str()));
    let job = Job::new(
        WORK,
        Work {
            ticket,
            step,
            words,
            passphrase,
        },
        work,
    );
    // Nobody waits for the key shown while typing: it has no busy line.
    Effects::none().job(if showing { job.quiet() } else { job })
}

/// A choice: its key is worked out on the worker, then the seed loads as chosen.
fn choose(state: &mut State, with_pass: bool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(s) = state.read_mut().sheet.as_mut() else {
        return Effects::none();
    };
    if s.busy() {
        return Effects::none();
    }
    // A key still being worked out to show is not waited for: the choice works out its own.
    s.job = None;
    s.job_pass = None;
    s.showing = false;
    s.typed_at = None;
    // A loaded key with no passphrase is its own fingerprint: no job.
    if let (Source::Loaded(fp), false) = (&s.source, with_pass) {
        let fp = *fp;
        let ticket = state.read_mut().ticket();
        return finish(state, ticket, false, fp, SecretText::new(), cx);
    }
    let passphrase = if with_pass {
        s.pass.job_copy()
    } else {
        SecretText::new()
    };
    start(state, Step::Choose { with_pass }, passphrase)
}

/// How long after the last character the key a typed passphrase makes is worked out (`main`'s
/// `TYPED_PAUSE_MS`).
const TYPED_PAUSE_MS: u64 = 400;

/// Once typing has paused, the key the two fields make is worked out, where they match. The time
/// comes once a second, so the pause is between that and a second more.
fn paused(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(s) = state.read_mut().sheet.as_mut() else {
        return Effects::none();
    };
    let now = cx.view.clock.now_ms;
    if s.typed_at
        .is_none_or(|at| now < at.saturating_add(TYPED_PAUSE_MS))
    {
        return Effects::none();
    }
    s.typed_at = None;
    if s.busy() || !s.pass.ready() {
        return Effects::none();
    }
    let passphrase = s.pass.job_copy();
    start(state, Step::With, passphrase)
}

fn worked(
    state: &mut State,
    ticket: u32,
    step: Step,
    fp: Option<Fingerprint>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(s) = state.read_mut().sheet.as_mut() else {
        return Effects::none();
    };
    // An answer of another ticket is stale: the sheet it was for is gone.
    if s.job != Some(ticket) {
        return Effects::none();
    }
    s.job = None;
    s.showing = false;
    let hashed = s.job_pass.take().unwrap_or_default();
    match step {
        Step::With => {
            // The fields cannot have changed since: a change drops the job.
            s.with = fp;
            Effects::none()
        }
        Step::Choose { with_pass } => match fp {
            Some(fp) => finish(state, ticket, with_pass, fp, hashed, cx),
            None => Effects::none(),
        },
    }
}

/// Loads the seed as chosen, with its key `fp`, under `passphrase`: the one the job hashed.
fn finish(
    state: &mut State,
    ticket: u32,
    with_pass: bool,
    fp: Fingerprint,
    passphrase: SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let view = &cx.view;
    let Some(s) = state.read_mut().sheet.as_mut() else {
        return Effects::none();
    };
    // A wallet's key scanner adds only a missing key of that wallet.
    if let Some(wallet) = s.wallet {
        // Words that make a key of the wallet's fingerprint and not its key are none of its keys.
        let whole = match &s.source {
            Source::Words(words) => is_wallet_key(cx, wallet, words.as_str(), passphrase.as_str()),
            Source::Loaded(_) => true,
        };
        match found(view, wallet, fp) {
            Found::Missing(_) if !whole => {
                s.problem = Some(not_wallet_key(view, wallet, fp));
                return Effects::none();
            }
            Found::Missing(n) => {
                let Source::Words(words) = &s.source else {
                    // A loaded key's words stay in the session, which adds the key they make
                    // with the passphrase beside it.
                    let key = s.loaded.map_or([0; 4], |fp| fp.0);
                    // The sheet stays busy until the add is answered, and only that answer counts.
                    s.job = Some(ticket);
                    s.add_out = true;
                    return Effects::none().change(
                        WithPassphrase {
                            key,
                            passphrase,
                            then: PassphraseThen::Add,
                        },
                        (ticket, wallet, n),
                        |(ticket, wallet, n), done| Msg::Added {
                            ticket,
                            wallet,
                            n,
                            done: match done {
                                Ok(PassphrasedKey { key: Some(id), .. }) => Added::Key(id),
                                Ok(PassphrasedKey { key: None, .. }) => {
                                    Added::Refused(Taken::Other)
                                }
                                Err(e) => Added::Refused(taken(&e)),
                            },
                        },
                    );
                };
                let key = KeyInput::Words(SecretText::of(words.as_str()));
                let passphrase = with_pass.then_some(passphrase);
                s.job = Some(ticket);
                s.add_out = true;
                return Effects::none().change(
                    AddKey { key, passphrase },
                    (ticket, wallet, n),
                    |(ticket, wallet, n), done| Msg::Added {
                        ticket,
                        wallet,
                        n,
                        done: match done {
                            Ok(id) => Added::Key(id),
                            Err(faraday_keys::Refusal::Duplicate(_)) => Added::Duplicate,
                            Err(e) => Added::Refused(taken(&e)),
                        },
                    },
                );
            }
            Found::Here(n) => {
                s.problem = Some(ReadProblem::KeyAlready(n + 1));
                return Effects::none();
            }
            Found::None => {
                s.problem = Some(not_wallet_key(view, wallet, fp));
                return Effects::none();
            }
        }
    }
    // Use loaded with a passphrase: the session works out the key the loaded key's words and the
    // passphrase make and adds it beside the loaded one; the sheet stays until it answers.
    if let (Source::Loaded(plain), None, false) = (&s.source, &s.spend, passphrase.is_empty()) {
        let plain = *plain;
        s.job = Some(ticket);
        s.add_out = true;
        return Effects::none().change(
            WithPassphrase {
                key: plain.0,
                passphrase,
                then: PassphraseThen::Add,
            },
            (ticket, plain),
            |(ticket, plain), done| Msg::Passphrased {
                ticket,
                plain,
                done: match done {
                    Ok(k) => Passphrased::Key(k.fingerprint),
                    Err(e) => Passphrased::Refused(taken(&e)),
                },
            },
        );
    }
    // Home's Scan: the sheet adds the key itself and stays until the session answers, so a gate
    // that refuses it (the self-test, a stick, Practice's samples) says so here (SCANNING §6).
    if let (true, Source::Words(words), None) = (s.home, &s.source, &s.loaded) {
        let key = KeyInput::Words(SecretText::of(words.as_str()));
        let passphrase = with_pass.then_some(passphrase);
        s.job = Some(ticket);
        s.add_out = true;
        return Effects::none().change(
            AddKey { key, passphrase },
            (ticket, fp),
            |(ticket, plain), done| Msg::Passphrased {
                ticket,
                plain,
                done: match done {
                    // A key held already is in the session as the read asked.
                    Ok(_) | Err(faraday_keys::Refusal::Duplicate(_)) => Passphrased::Key(plain),
                    Err(e) => Passphrased::Refused(taken(&e)),
                },
            },
        );
    }
    take_out(state, passphrase, fp)
}

/// The session's answer to the key added for Use loaded: it is taken into the piece's slot, and
/// the loaded key it was made of is no longer ticked; to the key Home's Scan read: the sheet
/// closes with the note Add a key gives. A refusal stays on the sheet.
fn passphrased(
    state: &mut State,
    ticket: u32,
    plain: Fingerprint,
    done: Passphrased,
) -> Effects<Msg, Out> {
    let Some(s) = state.read_mut().sheet.as_mut() else {
        return Effects::none();
    };
    // An answer for another sheet or an earlier press is dropped, and closes nothing.
    if s.job != Some(ticket) {
        return Effects::none();
    }
    s.job = None;
    s.add_out = false;
    let (home, slot) = (s.home, s.slot);
    match done {
        Passphrased::Refused(why) => {
            s.problem = Some(ReadProblem::Taken(why));
            Effects::none()
        }
        // Home's Scan's key is in the session: the sheet closes with the note Add a key gives.
        Passphrased::Key(fp) if home => {
            let intake = s.spend == Some(crate::read::ForSpendBackup::Intake);
            close(state);
            let fx = Effects::none().note(crate::words::Said::Added(fp));
            match slot {
                _ if intake => fx.out(Out::Came(fp)),
                Some(slot) => fx.out(Out::Slotted(slot, fp)),
                None => fx.out(Out::Landed(fp)),
            }
        }
        Passphrased::Key(fp) => {
            close(state);
            if !state.shape_mut().take(fp.0) {
                return Effects::none();
            }
            state.shape_mut().untick(plain.0);
            Effects::none().out(Out::Took(fp))
        }
    }
}

/// The sheet closes and the choice goes to the screen that asked; a loaded key with no
/// passphrase is taken into the piece's slot.
fn take_out(state: &mut State, passphrase: SecretText, fp: Fingerprint) -> Effects<Msg, Out> {
    let Some(s) = state.read_mut().sheet.take() else {
        return Effects::none();
    };
    let ReadSheet {
        source,
        loaded,
        spend,
        entry,
        ..
    } = s;
    match (loaded, source, spend) {
        (None, Source::Words(words), _) if entry => {
            Effects::none().out(Out::Entered { words, passphrase })
        }
        (None, Source::Words(words), _) => Effects::none().out(Out::Typed { words, passphrase }),
        (None, Source::Loaded(_), _) => Effects::none(),
        (Some(plain), source, None) if passphrase.is_empty() => {
            let _ = source;
            if !state.shape_mut().take(plain.0) {
                return Effects::none();
            }
            state.shape_mut().untick(plain.0);
            Effects::none().out(Out::Took(plain))
        }
        (loaded, source, spend) => Effects::none().out(Out::Chosen(Chosen {
            source,
            passphrase,
            key: fp,
            loaded,
            spend,
        })),
    }
}

/// A wallet's missing key is in the session: which key it is and how many more a spend needs
/// (`main`'s `wallet_key_said`).
fn wallet_key_in(
    wallet: faraday_kernel::WalletId,
    n: usize,
    key: faraday_kernel::KeyId,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let session = cx.view.session;
    let keys = session.keys();
    let fx = Effects::none().out(Out::WalletKey {
        wallet,
        n,
        key,
        tab: false,
        stray: None,
    });
    let said = session
        .key(key)
        .zip(session.wallet(wallet))
        .and_then(|(k, w)| {
            let held = |fp| keys.find(fp).is_some();
            faraday_kernel::session::wallet_key(&w.policy, k.fingerprint, held)
                .map(|(n, short)| crate::words::Said::WalletKey(k.fingerprint, n, short))
        });
    match said {
        Some(said) => fx.note(said),
        None => fx,
    }
}

/// Whether a spend from the wallet still needs a key that is not here.
fn still_short(view: &View<'_>, wallet: faraday_kernel::WalletId) -> bool {
    let keys = view.session.keys();
    view.session.wallet(wallet).is_some_and(|w| {
        let held = |fp| keys.find(fp).is_some();
        let mut fps = w.policy.keys().iter().filter_map(|k| k.fingerprint());
        fps.any(|fp| {
            faraday_kernel::session::wallet_key(&w.policy, fp, held)
                .is_some_and(|(_, short)| short > 0)
        })
    })
}

/// The key `fp` is none of the wallet's, with the wallet's name.
fn not_wallet_key(
    view: &View<'_>,
    wallet: faraday_kernel::WalletId,
    fp: Fingerprint,
) -> ReadProblem {
    let wallet = view.session.wallet(wallet);
    ReadProblem::NotWalletKey(fp, wallet.map(|w| w.name.clone()).unwrap_or_default())
}

/// Costs a PBKDF2 and a key derivation for each key of the seed's fingerprint. Whether the words
/// with `passphrase` make one of the wallet's keys, the whole of it at its path.
fn is_wallet_key(
    cx: &Ctx<'_>,
    wallet: faraday_kernel::WalletId,
    words: &str,
    passphrase: &str,
) -> bool {
    use faraday_bip::bip39::{Language, Mnemonic};
    use faraday_keys::identity::{self, Material};
    let Some(w) = cx.view.session.wallet(wallet) else {
        return false;
    };
    let read = |lang: Language| faraday_keys::words::parse(cx.compute, lang, words).ok();
    let Some(m): Option<Mnemonic> = Language::ALL.into_iter().find_map(read) else {
        return false;
    };
    let network = cx.view.session.keys().network();
    let at = |path: &faraday_bip::bitcoin::bip32::DerivationPath| {
        identity::xpub_at(cx.compute, Material::Words(&m), passphrase, network, path)
    };
    fingerprint_of(cx.compute, words, passphrase).is_some_and(|fp| {
        faraday_ways_in::Wants::wallet(&w.policy)
            .refusal(fp, Some(&at))
            .is_none()
    })
}

/// A seed the key scanner of `wallet` read (`main`'s `wallet_key_scanned`): a missing key of the
/// wallet goes to the session at once, one already here is said, and for any other seed the sheet
/// asks the passphrase that makes it one of the wallet's keys.
fn wallet_seed(
    state: &mut State,
    wallet: faraday_kernel::WalletId,
    o: Opening,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Source::Words(words) = &o.source else {
        return Effects::none();
    };
    let Some(plain) = fingerprint_of(cx.compute, words.as_str(), "") else {
        return Effects::none()
            .note(crate::words::Said::NotASeed)
            .out(Out::ScanOn(wallet));
    };
    match found(&cx.view, wallet, plain) {
        Found::Here(n) => Effects::none()
            .note(ReadProblem::KeyAlready(n + 1))
            .out(Out::ScanOn(wallet)),
        // A passphrase carried from a Krux note is for this seed: the sheet opens with it in, and
        // does not say that a key which is the wallet's as it stands is none of them.
        Found::Missing(n) if is_wallet_key(cx, wallet, words.as_str(), "") => {
            if state.read().carried.is_some() {
                let fx = open(
                    state,
                    Opening {
                        wallet: Some(wallet),
                        ..o
                    },
                    false,
                    cx,
                );
                if let Some(sheet) = state.read_mut().sheet.as_mut() {
                    sheet.plain_is_the_wallets = true;
                }
                return fx;
            }
            let key = KeyInput::Words(SecretText::of(words.as_str()));
            Effects::none().change(
                AddKey {
                    key,
                    passphrase: None,
                },
                (wallet, n),
                |(wallet, n), done| Msg::WalletAdded {
                    wallet,
                    n,
                    done: match done {
                        Ok(id) => Added::Key(id),
                        Err(faraday_keys::Refusal::Duplicate(_)) => Added::Duplicate,
                        Err(e) => Added::Refused(taken(&e)),
                    },
                },
            )
        }
        Found::Missing(_) | Found::None => open(
            state,
            Opening {
                wallet: Some(wallet),
                ..o
            },
            false,
            cx,
        ),
    }
}

/// The key store's answer to a key added for a wallet's missing key.
fn added(
    state: &mut State,
    ticket: u32,
    wallet: faraday_kernel::WalletId,
    n: usize,
    done: Added,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(s) = state.read_mut().sheet.as_mut() else {
        return Effects::none();
    };
    if s.job != Some(ticket) {
        return Effects::none();
    }
    s.job = None;
    s.add_out = false;
    match done {
        Added::Key(key) => {
            let tab = s.spend.is_some();
            let stray = (s.spend == Some(crate::read::ForSpendBackup::Stray))
                .then_some(s.loaded)
                .flatten();
            close(state);
            // Spend from a backup takes the key as its own and says so itself.
            if tab {
                return Effects::none().out(Out::WalletKey {
                    wallet,
                    n,
                    key,
                    tab,
                    stray,
                });
            }
            wallet_key_in(wallet, n, key, cx)
        }
        Added::Duplicate => {
            s.problem = Some(ReadProblem::KeyAlready(n + 1));
            Effects::none()
        }
        Added::Refused(why) => {
            s.problem = Some(ReadProblem::Taken(why));
            Effects::none()
        }
    }
}

// ---- keys typed ----

fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.read().sheet().is_some() {
        return typed_pass(state, key, pass::By::Hardware, cx);
    }
    if state.sweep().up().is_some_and(SweepSheet::typing) {
        return typed_wif(state, key, cx);
    }
    typed_shape(state, key);
    Effects::none()
}

/// Keys typed into the sheet's passphrase fields, from the hardware keys or the on-screen
/// keyboard (`by`).
fn typed_pass(state: &mut State, key: Key, by: pass::By, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(s) = state.read_mut().sheet.as_mut() else {
        return Effects::none();
    };
    // The add is out: a key would drop its answer.
    if s.add_out {
        return Effects::none();
    }
    // With the fields hidden only Enter counts: it loads the seed plain.
    if !s.adding {
        return if key == Key::Enter {
            choose(state, false, cx)
        } else {
            Effects::none()
        };
    }
    let _ = pass::update(&mut s.pass, pass::Msg::Key(key, by), cx);
    match s.pass.last() {
        pass::Last::Enter => return press(state, Press::WithPass, cx),
        pass::Last::Refused(why) => {
            s.problem = Some(ReadProblem::Typing(why));
        }
        pass::Last::Typed => {
            // The key the two make is worked out once typing pauses; none is shown until then,
            // and a job out for the pair before this key is dropped.
            s.cancel_job();
            s.problem = None;
            s.typed_at = s.pass.ready().then_some(cx.view.clock.now_ms);
        }
        pass::Last::Nothing | pass::Last::Moved | pass::Last::Escape | pass::Last::Ignored => {}
    }
    Effects::none()
}

/// Keys typed into the Sweep sheet's field: the characters a WIF is written in, Backspace,
/// Enter to read it, Escape to leave the field.
fn typed_wif(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(s) = state.sweep_mut().sheet.as_mut() else {
        return Effects::none();
    };
    match key {
        Key::Char(c) if c.is_ascii_alphanumeric() => s.typed.push(c),
        Key::Char(_) => {}
        Key::Backspace => {
            s.typed.pop();
        }
        Key::Escape => s.typing = false,
        Key::Enter => return sweep_use(state, cx),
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
        | Key::Help => return Effects::none(),
    }
    s.problem = None;
    Effects::none()
}

/// Typing into the piece's boxes, and the arrow keys on its slider.
fn typed_shape(state: &mut State, key: Key) {
    let shape = state.shape_mut();
    if !shape.shaping() {
        return;
    }
    if shape.focus().is_none() {
        let step: i64 = match key {
            Key::Left => -1,
            Key::Right => 1,
            _ => return,
        };
        let id = shape.slider;
        let Some((lo, hi, v)) = shape.slider_at(id) else {
            return;
        };
        let to = (v as i64 + step).clamp(lo as i64, hi as i64);
        slide(state, id, to as u8);
        return;
    }
    match key {
        Key::Char(c) => {
            shape.typed(c);
        }
        Key::Backspace => {
            shape.erase();
        }
        Key::Enter | Key::Escape | Key::Tab => shape.focus = None,
        _ => {}
    }
    state.set_lacks(None);
}

/// A slider pressed, dragged or stepped to `value`.
fn slide(state: &mut State, id: u8, value: u8) {
    let shape = state.shape_mut();
    shape.slider = id;
    shape.focus = None;
    match id {
        0 => shape.set_m(usize::from(value)),
        1 => shape.set_n(usize::from(value)),
        _ => {}
    }
}

// ---- the seeds piece ----

fn piece(state: &mut State, p: Piece, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let network = network_of(&cx.view);
    match p {
        Piece::Make => return make(state, cx),
        Piece::UseLoaded(fp) => return use_loaded(state, fp, cx),
        Piece::UseTicked => return use_ticked(state, cx),
        Piece::Shape
        | Piece::Keys
        | Piece::Kind(_)
        | Piece::Account(_)
        | Piece::Standard
        | Piece::Custom
        | Piece::Focus(_)
        | Piece::Open(_)
        | Piece::Clear(_)
        | Piece::Tick(_) => {}
    }
    state.set_lacks(None);
    let s = state.shape_mut();
    if !matches!(p, Piece::Focus(_) | Piece::Open(_) | Piece::Custom) {
        s.focus = None;
    }
    match p {
        Piece::Shape => s.start_shape(),
        Piece::Keys => s.shaping = false,
        Piece::Kind(k) => {
            if let Some(&kind) = s.kinds().get(usize::from(k)) {
                s.kind = kind;
            }
        }
        Piece::Account(up) => {
            s.custom = None;
            s.account = if up {
                s.account.saturating_add(1).min(0x7fff_ffff)
            } else {
                s.account.saturating_sub(1)
            };
        }
        Piece::Standard => s.custom = None,
        Piece::Custom => {
            if s.custom.is_none() {
                s.custom = Some(s.kind.path_at(network, s.account));
            }
            s.focus = Some(crate::shape::Focus::Path);
        }
        Piece::Focus(f) | Piece::Open(f) => s.focus = Some(f),
        Piece::Clear(k) => {
            if let Some(c) = s.cosigners.get_mut(usize::from(k)) {
                c.clear();
                s.focus = Some(crate::shape::Focus::Cosigner(k));
            }
        }
        Piece::Tick(fp) => {
            if let Some(at) = s.ticked.iter().position(|f| *f == fp) {
                s.ticked.remove(at);
            } else if !s.ticks_full() {
                s.ticked.push(fp);
            }
        }
        Piece::Make | Piece::UseLoaded(_) | Piece::UseTicked => {}
    }
    Effects::none()
}

/// Takes loaded key `fp` into the flow's slot. A key with words and no passphrase asks first
/// whether it has one: the sheet opens, and the key is not yet taken.
fn use_loaded(state: &mut State, fp: [u8; 4], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let fingerprint = Fingerprint(fp);
    let asks = cx
        .view
        .session
        .keys()
        .find(fingerprint)
        .is_some_and(|k| k.has_words() && !k.has_passphrase);
    if asks {
        return open(
            state,
            Opening {
                source: Source::Loaded(fingerprint),
                wallet: None,
                spend: None,
                read_as: None,
                kef: None,
                code_id: None,
            },
            false,
            cx,
        );
    }
    if !state.shape_mut().take(fp) {
        return Effects::none();
    }
    Effects::none().out(Out::Took(fingerprint))
}

/// Uses the ticked keys in the order ticked. A tick goes only when its key is taken; a key that
/// asks for its passphrase waits on the sheet, still ticked until the sheet takes it.
fn use_ticked(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let keys = cx.view.session.keys();
    let mut ticked: Vec<[u8; 4]> = state.shape().ticked().to_vec();
    // A key no longer loaded, or taken in another way, is not used.
    ticked.retain(|fp| keys.position_of(*fp).is_some());
    ticked.retain(|fp| !state.shape().keys().contains(fp));
    state.shape_mut().ticked.clone_from(&ticked);
    let mut fx = Effects::none();
    for fp in ticked {
        let before = state.read().sheet().is_some();
        fx = fx.and(use_loaded(state, fp, cx));
        if !before && state.read().sheet().is_some() {
            break;
        }
        if state.shape().keys().contains(&fp) {
            state.shape_mut().untick(fp);
        }
    }
    fx
}

/// The wallet the piece describes now, or what it still lacks. Costs a key derivation per seed
/// and a parse of the description.
pub(crate) fn descriptor(state: &State, cx: &Ctx<'_>) -> Result<Text, Lacks> {
    let view = &cx.view;
    let c = cx.compute;
    let net = network_of(view);
    let s = state.shape();
    let path = s.derivation(net).ok_or(Lacks::Derivation)?;
    let parsed: faraday_bip::bitcoin::bip32::DerivationPath =
        path.parse().map_err(|_| Lacks::Derivation)?;
    let spec = faraday_keys::Spec::Path(parsed);
    let mut keys: Vec<Text> = Vec::new();
    for fp in s
        .keys()
        .iter()
        .copied()
        .filter(|fp| view.session.keys().position_of(*fp).is_some())
    {
        let i = view
            .session
            .keys()
            .position_of(fp)
            .ok_or(Lacks::SeedUnloaded)?;
        let text = view
            .session
            .keys()
            .key_text(c, i, &spec)
            .ok_or(Lacks::SeedUnloaded)?
            .map_err(Lacks::Keys)?;
        keys.push(text);
    }
    if keys.is_empty() {
        return Err(Lacks::NoSeedYet);
    }
    for b in s.cosigners() {
        let at = keys.len() + 1;
        match cosigner_key(b) {
            Some(key) => {
                // A key of the other network makes no wallet here.
                if let Some(kn) = faraday_intake::wallet::key_network(&key, net)
                    && kn.is_mainnet() != net.is_mainnet()
                {
                    return Err(Lacks::OtherNetwork(at, kn, net));
                }
                keys.push(key);
            }
            None if b.trim().is_empty() => return Err(Lacks::NoAccount(at)),
            None => return Err(Lacks::NotAccount(at)),
        }
    }
    if keys.len() != s.n().max(1) {
        return Err(Lacks::KeysInHand(keys.len(), s.n()));
    }
    // A single key of a multi-key kind is made as native SegWit, without notice.
    let kind = if keys.len() == 1 && s.kind().multi() {
        crate::kind::NewKind::NativeSegwit
    } else {
        s.kind()
    };
    let d = kind.descriptor(s.m().max(1), &keys);
    faraday_bip::policy::WalletPolicy::parse_any(c, &d)
        .map_err(|e| Lacks::Keys(crate::words::policy_text(&e)))?;
    Ok(d)
}

/// Makes the wallet the piece describes.
fn make(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let d = match descriptor(state, cx) {
        Ok(d) => d,
        Err(e) => {
            state.set_lacks(Some(e));
            return Effects::none();
        }
    };
    let Ok(policy) = faraday_bip::policy::WalletPolicy::parse_any(cx.compute, &d) else {
        return Effects::none();
    };
    let name = crate::words::wallet_name(state.shape().n().max(1), |x| {
        cx.view.session.wallets().iter().any(|w| w.name == x)
    });
    state.set_lacks(None);
    Effects::none().change(
        AddWallet {
            policy,
            name: Some(name),
            source: WalletSource::TypedSeeds,
        },
        false,
        |_, done| {
            Msg::Made(match done {
                Ok(id) => Made::Wallet(id),
                Err(AddRefusal::Unconfirmed(confirm)) => Made::Unconfirmed(Box::new(confirm)),
                Err(AddRefusal::Refused(e)) => Made::Refused(taken(&e)),
            })
        },
    )
}

fn made(state: &mut State, m: Made) -> Effects<Msg, Out> {
    match m {
        Made::Wallet(id) => Effects::none().out(Out::Made(id)),
        // Held for its sheet: the hold runs Make again.
        Made::Unconfirmed(confirm) => Effects::none().out(Out::Unconfirmed(confirm)),
        Made::Refused(why) => {
            state.set_lacks(Some(Lacks::Taken(why)));
            Effects::none()
        }
    }
}

// ---- Sweep ----

/// The WIF in `text` on `sheet`, its addresses not worked out yet; else why the sheet refuses it.
fn key_in(sheet: &mut SweepSheet, text: &str, cx: &Ctx<'_>) -> Result<(), SweepProblem> {
    let view = &cx.view;
    if view.mode.practice {
        return Err(SweepProblem::Practice);
    }
    let medium = view.facts.medium;
    sheet
        .keys
        .set_stick_attached(view.facts.stick_in().then_some(""));
    sheet.keys.set_self_test_passed(matches!(
        view.facts.selftest,
        faraday_kernel::SelfTest::Passed
    ));
    sheet.keys.sweep_read(cx.compute, text).map_err(|r| {
        use faraday_keys::sweep::Refusal as R;
        match r {
            R::NotAKey => SweepProblem::NotAKey,
            R::Network { mainnet: true } => SweepProblem::MainnetKey(view.mode.network),
            R::Network { mainnet: false } => SweepProblem::TestKey,
            R::SelfTest => SweepProblem::SelfTest,
            R::StickAttached => SweepProblem::Stick(medium),
        }
    })
}

/// Whether the Sweep sheet can open on the private key `code` holds, as a read card's way brings
/// it, and lose no other: costs what reading a WIF costs.
///
/// # Errors
/// Why it cannot.
pub fn takes_card(state: &State, code: &[u8], cx: &Ctx<'_>) -> Result<(), SweepProblem> {
    let held = |s: &SweepSheet| (s.has_key() || s.typed_count() > 0) && s.signed().is_none();
    if state.sweep().sheet().is_some_and(held) {
        return Err(SweepProblem::UnderWay);
    }
    let text = SecretText::of(core::str::from_utf8(code).unwrap_or_default().trim());
    key_in(
        &mut SweepSheet::new(network_of(&cx.view)),
        text.as_str(),
        cx,
    )
}

/// The WIF in `text`, typed or scanned, becomes the key the sheet sweeps, the sheet opening on its
/// addresses; else the sheet, or the scanner, says why not. Costs what reading a WIF costs.
fn read_key(sheet: &mut SweepSheet, text: &str, cx: &Ctx<'_>) -> Result<(), SweepProblem> {
    key_in(sheet, text, cx)?;
    // The key's addresses, each with its code: worked out once, here.
    let codes: Vec<_> = sheet.keys.sweep().map_or_else(Vec::new, |k| {
        k.addresses()
            .iter()
            .map(|(kind, address)| {
                let code = faraday_codec::qr::encode(
                    cx.compute,
                    faraday_codec::qr::Payload::Bytes(address.as_bytes()),
                    faraday_codec::qr::Ecc::Medium,
                )
                .ok();
                (*kind, Text::of(address), code)
            })
            .collect()
    });
    sheet.codes = codes;
    sheet.problem = None;
    Ok(())
}

/// Use this key: the WIF typed is taken out before it is read, so it is lost on a refusal.
fn sweep_use(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(sheet) = state.sweep_mut().sheet.as_mut() else {
        return Effects::none();
    };
    let typed = core::mem::take(&mut sheet.typed);
    if typed.is_empty() {
        return Effects::none();
    }
    match read_key(sheet, typed.as_str(), cx) {
        Ok(()) => Effects::none(),
        Err(why) => {
            sheet.problem = Some(why);
            Effects::none()
        }
    }
}

/// A private key read by Home's Scan or a read card: the Sweep sheet opens on it.
fn sweep_from_card(state: &mut State, text: &SecretText, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let mut sheet = SweepSheet::new(network_of(&cx.view));
    sheet.typing = false;
    match read_key(&mut sheet, text.as_str(), cx) {
        Ok(()) => {
            state.sweep_mut().sheet = Some(sheet);
            Effects::none()
        }
        Err(why) => {
            // No sheet opens on a key that was not taken.
            state.sweep_mut().sheet = None;
            Effects::none().note(why)
        }
    }
}

/// A code the camera read, where a private key may be: the Sweep sheet's scanner takes the key,
/// and once it is read the PSBT; Home's Scan opens the Sweep sheet on a key; every other scanner
/// refuses one.
fn code(state: &mut State, on: Scanned, bytes: &[u8], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let all = Text::from_utf8_lossy(bytes);
    let text = all.trim();
    let wif = faraday_keys::identity::is_wif(text);
    // An answer for the sweep's scanner reaches the sheet only while its Scan waits: one that
    // comes after the sheet closed, after Back or twice is dropped.
    if on == Scanned::Sweep && !state.sweep().sheet().is_some_and(SweepSheet::scanning) {
        return Effects::none();
    }
    match on {
        Scanned::Sweep if wif => {
            if state.sweep().sheet().is_none() {
                return Effects::none();
            }
            // As `main` opened its sheet on a scanned key: a fresh sheet, so nothing typed before
            // the scan, no earlier review and no earlier key stays; a refusal leaves the sheet as
            // it was.
            let mut fresh = SweepSheet::new(network_of(&cx.view));
            fresh.typing = false;
            match read_key(&mut fresh, text, cx) {
                Ok(()) => {
                    state.sweep_mut().sheet = Some(fresh);
                    Effects::none()
                }
                Err(why) => Effects::none().note(why),
            }
        }
        Scanned::Sweep => {
            let has_key = state.sweep().sheet().is_some_and(SweepSheet::has_key);
            if !has_key {
                return Effects::none().note(SweepProblem::NotAKey);
            }
            sweep_psbt(state, bytes, cx)
        }
        Scanned::Home if wif => sweep_from_card(state, &SecretText::of(text), cx),
        Scanned::Slot(_) | Scanned::AddKey | Scanned::Other | Scanned::Wallet(_) if wif => {
            Effects::none().note(SweepProblem::Elsewhere)
        }
        // Home's Scan read a seed: the sheet asks how it loads (`docs/SCANNING.md` §6).
        Scanned::Home | Scanned::Slot(_) | Scanned::AddKey | Scanned::Wallet(_) => {
            seed_read(state, on, home_seed(bytes, text), cx)
        }
        Scanned::Other => Effects::none(),
    }
}

/// A seed read by the scanner `on`, or held by a Krux code it read (`main`'s `kef_seed_lands`): the
/// sheet opens on it, and the key it loads goes where that scanner's does.
fn seed_read(state: &mut State, on: Scanned, opening: Opening, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if let Scanned::Wallet(wallet) = on {
        return wallet_seed(state, wallet, opening, cx);
    }
    let fx = open(state, opening, on == Scanned::AddKey, cx);
    if let Some(s) = state.read_mut().sheet.as_mut() {
        match on {
            Scanned::Home => s.home = true,
            Scanned::Slot(slot) => {
                s.home = true;
                s.slot = Some(slot);
            }
            Scanned::AddKey => s.entry = true,
            Scanned::Sweep | Scanned::Wallet(_) | Scanned::Other => {}
        }
    }
    fx
}

/// Spend from a backup's intake scanner read a seed (`main`'s `spend_backup_intake_seed`).
fn spend_seed(
    state: &mut State,
    wallet: Option<faraday_kernel::WalletId>,
    mut opening: Opening,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let plain = match &opening.source {
        Source::Words(words) => fingerprint_of(cx.compute, words.as_str(), ""),
        Source::Loaded(fp) => Some(*fp),
    };
    let Some(plain) = plain else {
        return Effects::none().out(Out::NotASeed);
    };
    opening.spend = Some(crate::read::ForSpendBackup::Intake);
    let described = wallet.and_then(|id| cx.view.session.wallet(id));
    if let Some(w) = described {
        // A key of the wallet that is here already is said to be in, and nothing is asked.
        if let Found::Here(_) = found(&cx.view, w.id, plain) {
            return Effects::none().out(Out::Came(plain));
        }
        opening.wallet = Some(w.id);
    }
    let missing =
        described.is_some_and(|w| matches!(found(&cx.view, w.id, plain), Found::Missing(_)));
    let fx = open(state, opening, false, cx);
    if let Some(s) = state.read_mut().sheet.as_mut() {
        s.home = true;
    }
    if missing {
        return fx.and(choose(state, false, cx));
    }
    fx
}

/// Costs a fingerprint. The seed of a words file Files gave Spend from a backup is added as it
/// stands (`main`'s `load_key_for`); one held already is in.
fn spend_words(bytes: &[u8], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let text = Text::from_utf8_lossy(bytes);
    let words = faraday_intake::file_words(&text);
    let Some(fp) = fingerprint_of(cx.compute, &words, "") else {
        return Effects::none().out(Out::NotASeed);
    };
    let key = KeyInput::Words(SecretText::of(&words));
    Effects::none().change(
        AddKey {
            key,
            passphrase: None,
        },
        fp,
        |fp, done| {
            Msg::SpendWordsAdded(
                fp,
                match done {
                    Ok(_) | Err(faraday_keys::Refusal::Duplicate(_)) => Ok(()),
                    Err(why) => Err(Box::new(why)),
                },
            )
        },
    )
}

/// The seed Home's Scan read, as the sheet opens on it: a SeedQR's digits or a CompactSeedQR's
/// entropy as their words, and seed words as read, in lower case with one space between each.
/// Words that are no BIP-39 seed open no sheet: they go on to Add a key, which says why.
fn home_seed(bytes: &[u8], text: &str) -> Opening {
    let (words, read_as) = match faraday_intake::seedqr_words(bytes) {
        Some(words) => {
            let digits = bytes.iter().all(u8::is_ascii_digit);
            let read_as = if digits {
                crate::ReadAs::SeedQr
            } else {
                crate::ReadAs::Compact
            };
            (SecretText::of(words.as_str()), read_as)
        }
        None => {
            let lower = Text::lowercase(text);
            let mut words = SecretText::new();
            for (k, word) in lower.split_whitespace().enumerate() {
                if k > 0 {
                    words.push(' ');
                }
                words.push_str(word);
            }
            (words, crate::ReadAs::Words)
        }
    };
    Opening {
        source: Source::Words(words),
        wallet: None,
        spend: None,
        read_as: Some(read_as),
        kef: None,
        code_id: None,
    }
}

/// A code read on the sweep's scanner once its key is in: a PSBT closes the camera and its review
/// opens on the sheet; anything else is named on the scanner.
fn sweep_psbt(state: &mut State, bytes: &[u8], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(read) = sweep::read_psbt(cx.compute, bytes) else {
        return Effects::none().note(SweepProblem::NotPsbt);
    };
    let Some(sheet) = state.sweep_mut().sheet.as_mut() else {
        return Effects::none();
    };
    let review = sweep::review(cx.compute, &cx.view, &sheet.keys, read);
    sheet.scanning = false;
    sheet.review = Some(review);
    sheet.signed = None;
    sheet.problem = None;
    Effects::none()
}

/// The hold: the key's inputs are signed past the holdable dangers its review shows; the signed
/// PSBT, and the finished transaction when every input is signed, go to the Outbox.
pub(crate) fn sweep_sign(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let c = cx.compute;
    let view = &cx.view;
    let Some(sheet) = state.sweep_mut().sheet.as_mut() else {
        return Effects::none();
    };
    let Some(r) = sheet.review.as_ref() else {
        return Effects::none();
    };
    if r.stop.is_some() {
        return Effects::none();
    }
    let (mut psbt, accepted, v2) = (r.psbt.clone(), r.accepted.clone(), r.v2.clone());
    let refs = view.session.keys().key_refs(c);
    let policies: Vec<_> = view
        .session
        .wallets()
        .iter()
        .map(|w| w.policy.clone())
        .collect();
    let ctx = faraday_psbt::Context {
        network: view.mode.network,
        keys: &refs,
        wallets: &policies,
        musig_session: None,
    };
    let result = match sheet.keys.sweep_sign(c, &mut psbt, (ctx, &accepted)) {
        Some(Ok(result)) => result,
        Some(Err(e)) => {
            sheet.problem = Some(SweepProblem::Signing(sign_error_text(&e)));
            return Effects::none();
        }
        None => return Effects::none(),
    };
    // In the version it came in, or nothing written.
    let Ok(bytes) = sweep::out_bytes(v2.as_ref(), &psbt) else {
        sheet.problem = Some(SweepProblem::NotWritten);
        return Effects::none();
    };
    let mut done = psbt.clone();
    let hex = match faraday_psbt::finalize(&mut done) {
        Ok(Some(tx)) => Some(Text::of(
            &faraday_psbt::bitcoin::consensus::encode::serialize_hex(&tx),
        )),
        Ok(None) | Err(_) => None,
    };
    let mut fx = Effects::none().change(
        PutOutbox {
            name: Text::of("sweep-signed.psbt"),
            bytes: faraday_port::bytes::Bytes::new(bytes.clone()),
            admit: Admit::Public(faraday_kernel::session::PublicFile::Psbt),
        },
        false,
        |_, done| Msg::Put(done.is_ok()),
    );
    if let Some(h) = &hex {
        fx = fx.change(
            PutOutbox {
                name: Text::of("sweep-final.txn"),
                bytes: faraday_port::bytes::Bytes::new(h.as_bytes().to_vec()),
                admit: Admit::Public(faraday_kernel::session::PublicFile::Transaction),
            },
            false,
            |_, done| Msg::Put(done.is_ok()),
        );
    }
    sheet.signed = Some(sweep::Signed {
        inputs: result.signed_inputs.len(),
        psbt: bytes,
        hex,
        qr: None,
    });
    sheet.problem = None;
    fx
}

/// What was signed, as a QR code: the finished transaction when there is one, else the PSBT.
fn sweep_qr(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(done) = state
        .sweep_mut()
        .sheet
        .as_mut()
        .and_then(|s| s.signed.as_mut())
    else {
        return Effects::none();
    };
    let payload: &[u8] = match &done.hex {
        Some(h) => h.as_bytes(),
        None => &done.psbt,
    };
    done.qr = faraday_codec::qr::encode(
        cx.compute,
        faraday_codec::qr::Payload::Bytes(payload),
        faraday_codec::qr::Ecc::Low,
    )
    .ok();
    Effects::none()
}

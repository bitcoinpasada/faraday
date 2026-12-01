use faraday_bip::keys::{Network, ScriptType};
use faraday_kernel::{
    AtLock, Carried, Ctx, Effects, FactsChanged, Feature, Notice, Public, ScanFor, View,
};
use faraday_keys::Keys;
use faraday_pass_field as pass;
use faraday_port::event::Key;
use faraday_port::values::Medium;
use faraday_text::secret::SecretText;
use faraday_ways_in as ways;
use faraday_word_grid as grid;

use crate::account::{Account, coin};
use crate::flow::{Facts, Flow, Problem, step};
use crate::made::{self, Refused};
use crate::path;
use crate::{Msg, Out, Page, Press, SeedChecks, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// A stick is in the way of keys and secrets; whether the medium is a card.
    Stick(bool),
}

/// A stick is in the way of keys: one is listed, or the kernel shows storage attached.
fn stick_in_the_way(view: &View<'_>) -> bool {
    let sticks = &view.facts.sticks;
    sticks.attached || !sticks.listed.is_empty()
}

impl Feature for SeedChecks {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Begin { for_check, on_keys } => begin(state, for_check, on_keys, cx),
            Msg::OpenFile { words, on_keys } => open_file(state, words, on_keys, cx),
            Msg::Scanned { words, passphrase } => scanned(state, &words, &passphrase, cx),
            Msg::Key(key) => typed(state, key, cx),
            Msg::Press(p) => press(state, p, cx),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // The page is gone: the words, the passphrase and the key go.
            Notice::Left => state.end(),
            Notice::Hide => AtLock::hide(state),
            // A stick arriving: the words typed and the passphrase go, and a card that waited for
            // them goes back to the Seed card.
            Notice::Facts(FactsChanged::Sticks) => {
                if stick_in_the_way(&cx.view)
                    && let Some(f) = state.flow_mut()
                {
                    f.words.clear();
                    f.typed = false;
                    f.adding = false;
                    let _ = pass::update(&mut f.pass, pass::Msg::Clear, cx);
                    if f.open == step::PASSPHRASE && f.facts.is_none() {
                        f.open = step::SEED;
                    }
                }
            }
            Notice::Facts(
                FactsChanged::Display
                | FactsChanged::Cameras
                | FactsChanged::Time
                | FactsChanged::Downloads
                | FactsChanged::System,
            )
            | Notice::Shared(_)
            | Notice::LockStopped => {}
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let card = view.facts.medium == Medium::SdCard;
        let stick = stick_in_the_way(view);
        match msg {
            // Open from a Files file.
            Msg::OpenFile { .. } if stick => Some(Refusal::Stick(card)),
            Msg::OpenFile { .. } => None,
            // The passphrase fields take nothing with a stick in the way, and a passphrase typed
            // is not used.
            Msg::Press(Press::AddPass | Press::Pass(pass::Press::Box(_))) if stick => {
                Some(Refusal::Stick(card))
            }
            Msg::Press(Press::UsePass)
                if stick && state.flow().is_some_and(|f| !f.pass.is_empty()) =>
            {
                Some(Refusal::Stick(card))
            }
            Msg::Press(_) | Msg::Key(_) | Msg::Begin { .. } | Msg::Scanned { .. } => None,
        }
    }
}

/// The check's store: the mode's network, and in Practice only the published samples.
fn fresh_keys(view: &View<'_>) -> Keys {
    let mut keys = Keys::on(view.mode.network);
    if view.mode.practice {
        match view.mode.samples {
            None => keys.set_demo(&[], &[], &[]),
            Some(samples) => {
                let handouts: Vec<faraday_keys::Handout> = samples
                    .handouts
                    .iter()
                    .map(|h| faraday_keys::Handout {
                        name: h.name,
                        words: h.words,
                        plain: faraday_bip::keys::Fingerprint(h.plain),
                        with_passphrase: faraday_bip::keys::Fingerprint(h.with_passphrase),
                    })
                    .collect();
                let public: Vec<faraday_bip::keys::Fingerprint> = samples
                    .public
                    .iter()
                    .map(|f| faraday_bip::keys::Fingerprint(*f))
                    .collect();
                keys.set_demo(&handouts, &public, samples.nodes);
            }
        }
    }
    keys
}

fn network(view: &View<'_>) -> Network {
    view.mode.network
}

/// The flow opens on its Seed card, nothing held.
fn begin(state: &mut State, for_check: bool, on_keys: bool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    state.end();
    state.begin(Flow::new(fresh_keys(&cx.view), for_check, on_keys));
    let page = if for_check {
        Page::MultisigCheck
    } else {
        Page::SeedCheck
    };
    Effects::none().out(Out::Open(page))
}

/// The flow opens on the words of a Files file: a file that is not a BIP-39 seed opens it with
/// the card's line.
fn open_file(
    state: &mut State,
    words: Option<SecretText>,
    on_keys: bool,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let fx = begin(state, false, on_keys, cx);
    let Some(f) = state.flow_mut() else {
        return fx;
    };
    match words {
        Some(w) => take_words(f, w.as_str(), cx),
        None => f.problem = Some(Problem::NotSeed),
    }
    fx
}

/// Drops the cards from `from` on. The key is forgotten when `forget` and the Passphrase card or
/// the Seed card is dropped.
fn reset_cards(f: &mut Flow, from: u8, forget: bool, cx: &Ctx<'_>) {
    if from <= step::PASSPHRASE && forget {
        f.keys.check_forget();
    }
    if from == step::SEED {
        f.scanning = false;
        let _ = grid::update(f.ways.grid_mut(), grid::Msg::Reset(false), cx);
        f.words.clear();
        f.typed = false;
        f.typing = false;
    }
    if from <= step::PASSPHRASE {
        f.facts = None;
        f.adding = false;
        let _ = pass::update(&mut f.pass, pass::Msg::Clear, cx);
    }
    if from <= step::ACCOUNT {
        f.picked = None;
        f.account = None;
        f.path_open = false;
        f.path_focus = false;
        f.made = None;
        f.code = None;
    }
    f.problem = None;
}

/// The words are taken: the Passphrase card opens.
fn take_words(f: &mut Flow, text: &str, cx: &Ctx<'_>) {
    let _ = grid::update(f.ways.grid_mut(), grid::Msg::Reset(false), cx);
    reset_cards(f, step::PASSPHRASE, true, cx);
    f.words = SecretText::of(text);
    f.typed = true;
    f.typing = false;
    f.problem = None;
    f.open = step::PASSPHRASE;
}

/// The words of the grid, as the text the key store reads.
fn joined(lang: faraday_bip::bip39::Language, indices: &[u16]) -> SecretText {
    let mut words = SecretText::new();
    for (k, i) in indices.iter().enumerate() {
        if k > 0 {
            words.push(' ');
        }
        words.push_str(lang.word(*i));
    }
    words
}

/// The words typed are checked on their list and for the BIP-39 checksum, then taken.
fn words(f: &mut Flow, cx: &Ctx<'_>) {
    let lang = f.language();
    let idx = match f.ways.grid_mut().take_indices() {
        Ok(idx) => idx,
        Err(grid::Fault::NotInList { at, language }) => {
            f.problem = Some(Problem::NotInList { at, language });
            return;
        }
    };
    if let Err(e) = faraday_keys::words::from_indices(lang, idx.as_slice()) {
        f.problem = Some(Problem::Mnemonic(e));
        return;
    }
    let text = joined(lang, idx.as_slice());
    take_words(f, text.as_str(), cx);
}

/// The key the words and the passphrase make becomes the one the check holds; the Account card
/// opens. Costs what `Keys::check_read` costs.
fn read(f: &mut Flow, with: bool, cx: &Ctx<'_>) {
    if with && !f.pass.ready() {
        return;
    }
    if !f.typed {
        return;
    }
    let passphrase = if with {
        f.pass.job_copy()
    } else {
        SecretText::new()
    };
    f.keys
        .set_stick_attached(stick_in_the_way(&cx.view).then_some(""));
    let got = if f.words.is_empty() {
        f.keys.check_reread(cx.compute, passphrase.as_str())
    } else {
        f.keys
            .check_read(cx.compute, f.words.as_str(), passphrase.as_str())
    };
    match got {
        Ok(facts) => {
            reset_cards(f, step::ACCOUNT, false, cx);
            f.facts = Some(Facts {
                fingerprint: facts.fingerprint,
                with_pass: !passphrase.is_empty(),
                words: facts.words,
            });
            f.words.clear();
            f.adding = false;
            let _ = pass::update(&mut f.pass, pass::Msg::Clear, cx);
            f.problem = None;
            f.open = step::ACCOUNT;
        }
        Err(e) => f.problem = Some(Problem::Keys(e)),
    }
}

/// A SeedQR's words with the passphrase of the sheet that asked: read at once, with no stick
/// check of this feature's own (the key store refuses one).
fn scanned(
    state: &mut State,
    words: &SecretText,
    passphrase: &SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(f) = state.flow_mut() else {
        return Effects::none();
    };
    // An answer nothing waits for (after a Back, a stop or a lock) is dropped.
    if !core::mem::take(&mut f.scanning) {
        return Effects::none();
    }
    f.keys
        .set_stick_attached(stick_in_the_way(&cx.view).then_some(""));
    match f
        .keys
        .check_read(cx.compute, words.as_str(), passphrase.as_str())
    {
        Ok(facts) => {
            reset_cards(f, step::ACCOUNT, false, cx);
            f.facts = Some(Facts {
                fingerprint: facts.fingerprint,
                with_pass: !passphrase.is_empty(),
                words: facts.words,
            });
            f.words.clear();
            f.typed = false;
            f.typing = false;
            f.adding = false;
            let _ = pass::update(&mut f.pass, pass::Msg::Clear, cx);
            f.problem = None;
            f.open = step::ACCOUNT;
        }
        Err(e) => {
            f.problem = Some(Problem::Keys(e));
            f.open = step::SEED;
        }
    }
    Effects::none()
}

/// The Result at `path`: costs a derivation, an xpub and two addresses.
fn work(f: &mut Flow, path: &str, asked: ScriptType, cx: &Ctx<'_>) -> bool {
    if f.facts.is_none() {
        return false;
    }
    match made::make(cx.compute, &f.keys, path, asked, network(&cx.view)) {
        Ok(m) => {
            let name = match f.account {
                Some(a) => a.name(),
                None => m.script,
            };
            f.picked = Some((faraday_text::Text::of(name), m.path.clone()));
            f.made = Some(m);
            f.path_open = false;
            f.path_focus = false;
            f.problem = None;
            f.open = step::RESULT;
            true
        }
        Err(Refused::Path(e)) => {
            f.problem = Some(Problem::Path(e));
            true
        }
        // The key is gone, or the path is longer than any wallet's: the flow starts again.
        Err(Refused::Key) => false,
    }
}

fn pick(f: &mut Flow, a: Account, cx: &Ctx<'_>) -> bool {
    let path = a.path(coin(network(&cx.view)));
    f.account = Some(a);
    work(f, &path, ScriptType::NativeSegwit, cx)
}

fn use_path(f: &mut Flow, cx: &Ctx<'_>) -> bool {
    let (typed, script, picked) = (f.path.clone(), f.script, f.account);
    f.account = None;
    let kept = work(f, &typed, script, cx);
    if f.problem.is_some() && f.account.is_none() {
        f.account = picked;
    }
    kept
}

/// Goes to card `k` from its header: a card later than the open one is dropped from it on.
fn step_to(f: &mut Flow, k: u8, cx: &Ctx<'_>) {
    if f.open == k || !f.reaches(k) {
        return;
    }
    if k == step::RESULT {
        f.open = k;
        return;
    }
    let from = if k == step::PASSPHRASE && !f.typed {
        step::SEED
    } else {
        k
    };
    // The Passphrase card with the words gone to the key: the key stays, to be read again.
    let reread = from == step::PASSPHRASE && f.typed && f.words.is_empty();
    reset_cards(f, from, !reread, cx);
    f.open = from;
}

/// The code of what the Result shows (`main`'s `show_code`): the xpub as spelled, or the first
/// receive address, in one code at medium error correction up to version 25.
fn code(f: &mut Flow, which: u8, cx: &Ctx<'_>) {
    let Some(m) = &f.made else {
        return;
    };
    let text = if which == 0 {
        match (&m.spelled, f.plain) {
            (Some(sp), false) => sp,
            _ => &m.plain,
        }
    } else {
        match &m.receive {
            Some(r) => r,
            None => return,
        }
    };
    f.code = faraday_codec::qr::encode_bounded(
        cx.compute,
        faraday_codec::qr::Payload::Bytes(text.as_str().as_bytes()),
        faraday_codec::qr::Ecc::Medium,
        25,
    )
    .ok()
    .map(|c| (which, c));
}

fn open_card(f: &mut Flow, k: u8) {
    f.open = if k == step::PASSPHRASE && !f.typed {
        step::SEED
    } else {
        k
    };
}

fn press(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(f) = state.flow_mut() else {
        return Effects::none();
    };
    let mut restart = false;
    match press {
        Press::Ways(p) => match p {
            ways::Press::Grid(g) => {
                let _ = ways::update(&mut f.ways, ways::Msg::Press(ways::Press::Grid(g)), cx);
            }
            // The other forms of the Seed card are not built.
            ways::Press::Form(_) | ways::Press::OtherForms => {}
        },
        Press::Type => {
            f.typing = true;
            f.scanning = false;
            f.problem = None;
        }
        // A SeedQR is read by the scanner: its answer is taken once.
        Press::Scan => {
            f.scanning = true;
            f.problem = None;
            return Effects::none().out(Out::Scan(ScanFor::Key));
        }
        Press::Candidate(n) => {
            if f.typing && f.open == step::SEED {
                let _ = grid::update(f.ways.grid_mut(), grid::Msg::Pick(n), cx);
            }
        }
        Press::Words => words(f, cx),
        Press::NoPass => read(f, false, cx),
        Press::AddPass => f.adding = true,
        Press::Pass(p) => {
            let _ = pass::update(&mut f.pass, pass::Msg::Press(p), cx);
            f.path_focus = false;
        }
        Press::UsePass => {
            if f.pass.waits() {
                return Effects::none();
            }
            read(f, true, cx);
        }
        Press::Pick(a) => restart = !pick(f, a, cx),
        Press::Other => {
            f.path_open = true;
            f.path_focus = true;
            f.problem = None;
        }
        Press::PathField => f.path_focus = true,
        Press::Script(i) => {
            if let Some(&t) = ScriptType::ALL.get(usize::from(i)) {
                f.script = t;
            }
        }
        Press::UsePath => restart = !use_path(f, cx),
        Press::Spelling(plain) => {
            f.plain = plain;
            f.code = None;
        }
        Press::Qr(which) => code(f, which, cx),
        Press::Another => {
            reset_cards(f, step::ACCOUNT, false, cx);
            open_card(f, step::ACCOUNT);
        }
        Press::AnotherSeed => {
            reset_cards(f, step::SEED, true, cx);
            open_card(f, step::SEED);
        }
        Press::Step(k) => step_to(f, k, cx),
        Press::Show(k) => open_card(f, k),
        Press::Done | Press::Cancel => {
            state.end();
            return Effects::none().out(Out::Leave);
        }
    }
    if restart {
        let for_check = f.for_check;
        let on_keys = f.ways.grid().on_keys();
        state.end();
        state.begin(Flow::new(fresh_keys(&cx.view), for_check, on_keys));
    }
    Effects::none()
}

/// A key typed goes to the field the open card shows: the word grid, the passphrase pair or the
/// path.
fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(f) = state.flow_mut() else {
        return Effects::none();
    };
    match f.open {
        step::SEED if f.typing => {
            let _ = grid::update(f.ways.grid_mut(), grid::Msg::Key(key, false), cx);
        }
        step::PASSPHRASE if f.adding => {
            let _ = pass::update(&mut f.pass, pass::Msg::Key(key, pass::By::Screen), cx);
            match f.pass.last() {
                pass::Last::Enter => return press(state, Press::UsePass, cx),
                pass::Last::Typed => {
                    if let Some(f) = state.flow_mut() {
                        f.problem = None;
                    }
                }
                pass::Last::Refused(_)
                | pass::Last::Nothing
                | pass::Last::Escape
                | pass::Last::Ignored => {}
            }
        }
        step::ACCOUNT if f.path_open && f.path_focus => match key {
            Key::Enter => return press(state, Press::UsePath, cx),
            Key::Escape => f.path_focus = false,
            Key::Backspace => {
                f.path.pop();
                f.problem = None;
            }
            Key::Char(ch) => {
                if path::takes(ch) && f.path.len() < path::FIELD_CHARS {
                    f.path.push(ch);
                }
                f.problem = None;
            }
            _ => {}
        },
        _ => {}
    }
    Effects::none()
}

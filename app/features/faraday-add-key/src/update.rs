use faraday_forms::Form;
use faraday_kernel::session::ReadFile;
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, SelfTest, View};

use crate::add::{added, key_in, press_in, scanned_in};
use crate::state::{Back, Begin, Problem, State};
use crate::{AddKey as Feat, Msg, Out, Press};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The self-test has not passed: keys load once it has.
    SelfTest,
    /// A stick is in the way; the medium names what is in the way.
    Stick(faraday_port::values::Medium),
    /// The two passphrases differ: the key waits.
    Differ,
    /// The passphrase was typed with a hardware keyboard and its eye has not been opened once.
    Eye,
    /// The parts in are not enough to make the key.
    NotReady,
    /// The key would have to be checked against a wallet or a fingerprint outside Restore's slot,
    /// and that check is not built.
    Unchecked,
}

impl Feature for Feat {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(press) => press_in(state, press, cx),
            Msg::Key(key) => key_in(state, key, cx),
            Msg::Scanned(text) => scanned_in(state, &text, cx),
            Msg::Typed { words, passphrase } => crate::add::typed_in(state, words, passphrase, cx),
            Msg::Entered { words, passphrase } => crate::add::entered(state, words, passphrase, cx),
            Msg::Begin(begun) => {
                state.reset(begun);
                Effects::none()
            }
            Msg::Form(code) => {
                if let Some(form) = Form::from_code(code) {
                    state.reset(Begin::add_a_key());
                    state.choose_form(form);
                }
                Effects::none()
            }
            Msg::FormKept(code) => {
                // A new form starts with nothing held, as its press does; the begin stays.
                if let Some(form) = Form::from_code(code) {
                    let begun = state.begun.clone();
                    state.reset(begun);
                    state.choose_form(form);
                }
                Effects::none()
            }
            Msg::Part(text) => crate::add::part_in(state, &text, cx),
            Msg::PartOf(code, text) => match Form::from_code(code) {
                Some(form) => crate::add::part_of(state, form, &text, cx),
                None => Effects::none(),
            },
            Msg::Making(kind, n) => crate::add::making(state, kind, n, cx),
            Msg::SeedCode(code) => crate::add::seed_code(state, code, cx),
            Msg::Pasted(ticket, answer) => crate::sample::pasted(state, ticket, answer, cx),
            Msg::Added(done) => added(state, done, cx),
            Msg::StringTaken(taken) => crate::wanted::taken(state, taken),
            Msg::File(id) => {
                let ticket = state.filing.begin();
                Effects::none().change(ReadFile(id), ticket, |ticket, done| {
                    Msg::FileRead(ticket, done.ok())
                })
            }
            Msg::FileRead(ticket, got) => match (state.filing.take(ticket), got) {
                (true, Some(bytes)) => crate::add::file_in(state, bytes.expose(), cx),
                _ => Effects::none(),
            },
            Msg::Brought(brought) => crate::add::brought(state, brought),
            Msg::VaultKey {
                ticket,
                vault,
                done,
            } => crate::vault::loaded(state, ticket, vault, done),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        // The eye of the passphrase closes; what was typed stays (a page left is hidden by its
        // area, and keeps it until a lock, A13).
        if let Notice::Hide = notice {
            use faraday_kernel::AtLock;
            state.hide();
        }
        // What the clipboard or a vault still answers was for the page left.
        if let Notice::Left = notice {
            state.paste.forget();
            state.from_vault.forget();
            // A correction is of one visit: the tick is off when the form opens again, and what was
            // typed stays with the marks of the strings in.
            state.correction.leave();
            // So is a check, and the string checked goes on leaving.
            crate::add::adding_again(state, cx);
            state.making = None;
            state.rest_n = 0;
            state.ways.take_unreadable(false);
        }
        // Left for the spend it was begun for with a key refused or with nothing typed: a refused
        // key is dropped, and Add a key opened next is for itself.
        if let Notice::Left = notice
            && state.for_spend()
            && !state.adding()
            && (matches!(state.problem, Some(Problem::NotOfWallet { .. })) || !state.holds_any())
        {
            state.reset(Begin::add_a_key());
        }
        // A wallet's one empty slot is asked for only while it is one: its key come another way,
        // or the wallet gone, Add a key takes any key and still ends where it was opened from.
        if let Notice::Shared(_) = notice
            && state.for_empty_slot()
            && !state.adding()
        {
            let session = cx.view.session;
            let come = |fp| session.keys().find(fp).is_some();
            let gone = |w| session.wallet(w).is_none();
            if state.begun.wanted.is_some_and(come) || state.begun.wallet.is_some_and(gone) {
                state.forget_slot(Back::EmptySlot);
            }
        }
        if let Notice::LockStopped = notice
            && state.for_empty_slot()
        {
            state.forget_slot(Back::Nowhere);
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            // A key is checked against the fingerprint it is wanted for only for Restore's slot,
            // a wallet's one empty slot and Check a signer's seed step (`check::applies`): any other
            // such begin is refused rather than taking any seed as given.
            Msg::Begin(begun)
                if begun.wanted.is_some()
                    && !matches!(
                        begun.back,
                        Back::Restore | Back::EmptySlot | Back::SignerCheck
                    ) =>
            {
                Some(Refusal::Unchecked)
            }
            Msg::Press(Press::Add) => blocked(state, view, false),
            // The one string a backup waits for is given again, to what proves it now.
            Msg::Press(Press::Recover) => blocked(state, view, !state.wanted_is_in()),
            // A stick in is not refused here: the press waits for it to be pulled, as the Seed
            // card's does (F357).
            Msg::Press(Press::KruxScan | Press::KruxFile(_)) => {
                (!matches!(view.facts.selftest, SelfTest::Passed)).then_some(Refusal::SelfTest)
            }
            Msg::Press(Press::LoadFromVault(_)) => loads(view),
            Msg::Press(
                Press::Ways(_)
                | Press::Pass(_)
                | Press::UseFaraday
                | Press::Sample
                | Press::Paste
                | Press::Clear
                | Press::Part
                | Press::Field
                | Press::Passphrase
                | Press::Scan
                | Press::Stick
                | Press::Correct(_)
                | Press::Check(_)
                | Press::More(_)
                | Press::Retype
                | Press::Keep
                | Press::Replace
                | Press::Words(_)
                | Press::Line(_)
                | Press::PassKey(_)
                | Press::Candidate(_)
                | Press::WordsAt(_)
                | Press::Unlock(_)
                | Press::OpenVaults,
            )
            | Msg::Key(_)
            | Msg::Scanned(_)
            | Msg::Part(_)
            | Msg::PartOf(..)
            | Msg::SeedCode(_)
            | Msg::Typed { .. }
            | Msg::Entered { .. }
            | Msg::Begin(_)
            | Msg::Pasted(..)
            | Msg::Form(_)
            | Msg::Making(..)
            | Msg::FormKept(_)
            | Msg::Brought(_)
            | Msg::File(_)
            | Msg::FileRead(..)
            | Msg::Added(_)
            | Msg::StringTaken(_)
            | Msg::VaultKey { .. } => None,
        }
    }
}

/// Whether a key may load now at all: the self-test passed and no stick in the way.
fn loads(view: &View<'_>) -> Option<Refusal> {
    if !matches!(view.facts.selftest, SelfTest::Passed) {
        return Some(Refusal::SelfTest);
    }
    if !view.facts.may_load_keys() {
        return Some(Refusal::Stick(view.facts.medium));
    }
    None
}

/// Whether adding a key is refused now. Held by `refuses` for the buttons and at the top of
/// `add_words` and `recover`, so a hardware Enter meets the same refusals (`main`'s `entry_add`
/// and `form_recover`). `recovering` is Add key on a form of parts.
pub(crate) fn blocked(state: &State, view: &View<'_>, recovering: bool) -> Option<Refusal> {
    if let Some(why) = loads(view) {
        return Some(why);
    }
    if state.differs() {
        return Some(Refusal::Differ);
    }
    if state.pass.waits() {
        return Some(Refusal::Eye);
    }
    let form = state.form();
    if recovering
        && matches!(form, Form::Slip39 | Form::Codex32 | Form::Xor)
        && !(state.parts.ready(form) && state.goes_on())
    {
        return Some(Refusal::NotReady);
    }
    None
}

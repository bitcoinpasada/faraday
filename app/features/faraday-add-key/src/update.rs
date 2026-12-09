use faraday_forms::Form;
use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, Notice, Public, SelfTest, View,
};

use crate::add::{added, key_in, press_in, scanned_in};
use crate::state::{Back, Begin, State};
use crate::{AddKey as Feat, Msg, Out, Press};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The self-test has not passed: keys load once it has.
    SelfTest,
    /// A stick is in the way; true where the medium is a card.
    Stick(bool),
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
            Msg::Begin(begun) => {
                state.reset(begun);
                Effects::none()
            }
            Msg::Form(code) => {
                // The Krux form is not drawn on this page (its codes are read, not typed).
                if let Some(form) = Form::from_code(code).filter(|f| *f != Form::Krux) {
                    state.reset(Begin::add_a_key());
                    state.choose_form(form);
                }
                Effects::none()
            }
            Msg::FormKept(code) => {
                // A new form starts with nothing held, as its press does; the begin stays.
                if let Some(form) = Form::from_code(code).filter(|f| *f != Form::Krux) {
                    let begun = state.begun.clone();
                    state.reset(begun);
                    state.ways.choose_form(form);
                }
                Effects::none()
            }
            Msg::Pasted(ticket, answer) => crate::sample::pasted(state, ticket, answer, cx),
            Msg::Added(done) => added(state, done, cx),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // What was typed into a screen is dropped however the screen was left (A13).
            // Left, a Restore or Make a new wallet slot's begin or Check a signer's seed step
            // goes: Add a key opened next is its own, and a key added there fills no slot and
            // answers no signer.
            Notice::Left => {
                let begun = if matches!(
                    state.begun.back,
                    Back::Restore | Back::Create | Back::SignerCheck
                ) {
                    Begin::add_a_key()
                } else {
                    state.begun.clone()
                };
                state.reset(begun);
            }
            // The eye of the passphrase closes; what was typed stays.
            Notice::Hide => {
                use faraday_kernel::AtLock;
                state.hide();
            }
            Notice::Facts(
                FactsChanged::Sticks
                | FactsChanged::Display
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
        match msg {
            // A key is checked against the fingerprint it is wanted for only for Restore's slot
            // and Check a signer's seed step (`check::applies`): any other such begin is refused
            // rather than taking any seed as given.
            Msg::Begin(begun)
                if begun.wanted.is_some()
                    && !matches!(begun.back, Back::Restore | Back::SignerCheck) =>
            {
                Some(Refusal::Unchecked)
            }
            Msg::Press(Press::Add) => blocked(state, view, false),
            Msg::Press(Press::Recover) => blocked(state, view, true),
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
                | Press::Keep
                | Press::Replace
                | Press::Words(_)
                | Press::Candidate(_)
                | Press::WordsAt(_),
            )
            | Msg::Key(_)
            | Msg::Scanned(_)
            | Msg::Begin(_)
            | Msg::Pasted(..)
            | Msg::Form(_)
            | Msg::FormKept(_)
            | Msg::Added(_) => None,
        }
    }
}

/// Whether adding a key is refused now. Held by `refuses` for the buttons and at the top of
/// `add_words` and `recover`, so a hardware Enter meets the same refusals (`main`'s `entry_add`
/// and `form_recover`). `recovering` is Add key on a form of parts.
pub(crate) fn blocked(state: &State, view: &View<'_>, recovering: bool) -> Option<Refusal> {
    if !matches!(view.facts.selftest, SelfTest::Passed) {
        return Some(Refusal::SelfTest);
    }
    if !view.facts.may_load_keys() {
        return Some(Refusal::Stick(matches!(
            view.facts.medium,
            faraday_port::values::Medium::SdCard
        )));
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
        && !state.parts.ready(form)
    {
        return Some(Refusal::NotReady);
    }
    None
}

use faraday_crypto::work::Compute;
use faraday_kernel::Never;
use faraday_kernel::session::{Admit, PutOutbox};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Job, JobKind, Notice, View, WalletId};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;

use crate::{
    Inputs, Msg, OFFERED, Out, Press, PublicFile, PublicFiles, State, Then, Toast, Unbuilt,
    answer_kept, made,
};

/// The job that makes a wallet's files of one kind.
pub(crate) const MAKE: JobKind = JobKind("public_files.make");

/// What the worker is handed: the wallet, the kind and the owned public inputs.
struct Work {
    id: WalletId,
    what: PublicFile,
    inputs: Inputs,
}

fn run(work: Work, c: &Compute) -> Msg {
    let m = made(c, &work.inputs, &Unbuilt, work.what);
    Msg::Made(work.id, work.what, m.files, m.toast)
}

impl Feature for PublicFiles {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Open(id) => {
                if cx.view.session.wallet(id).is_some() {
                    state.set_open(Some(id));
                }
                Effects::none()
            }
            Msg::Press(Press::Close) => {
                state.set_open(None);
                Effects::none()
            }
            Msg::Press(Press::Make(what)) => make(state, what, cx),
            Msg::Made(id, what, files, toast) => {
                let kept = answer_kept(
                    state.open() == Some(id) && state.making() == Some(what),
                    cx.view.session.wallet(id).is_some(),
                    false,
                    Then::Out,
                );
                if !kept {
                    return Effects::none();
                }
                state.set_making(None);
                if let Some(said) = toast {
                    return Effects::none().note(Toast::Said(Text::of(&said)));
                }
                if files.is_empty() {
                    return Effects::none().note(Toast::NoneMade);
                }
                let mut fx = Effects::none();
                for (name, bytes) in files {
                    let admit = Admit::Public(crate::files::sheet_admit(&name));
                    let name = Text::of(&name);
                    fx = fx.change(
                        PutOutbox {
                            name: name.clone(),
                            bytes: Bytes::new(bytes),
                            admit,
                        },
                        name,
                        |name, done| Msg::Put(name, done.is_ok()),
                    );
                }
                fx
            }
            Msg::Put(name, true) => Effects::none().note(Toast::Waits(name, cx.view.facts.medium)),
            // A sheet's PDF the Outbox would not make (its text held a secret, or made no PDF).
            Msg::Put(name, false) if name.as_str().ends_with(".pdf") => Effects::none().note(
                Toast::Said(Text::fill(EN.public_made_no_pdf, &[name.as_str()])),
            ),
            Msg::Put(_, false) => Effects::none(),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        // The sheet is put away with the page it was over.
        if matches!(notice, Notice::Left) {
            state.set_open(None);
        }
        Effects::none()
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}

/// A press on a kind: the wallet's owned public inputs go to the worker. A kind not offered, a
/// sheet with no wallet, or one making already is not started.
fn make(state: &mut State, what: PublicFile, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(w) = state.open().and_then(|id| cx.view.session.wallet(id)) else {
        return Effects::none();
    };
    if state.making().is_some() || !OFFERED.contains(&what) {
        return Effects::none();
    }
    let keys = w.policy.keys();
    let inputs = Inputs::new(
        w.name.as_str(),
        w.policy.clone(),
        w.network,
        keys.iter().map(|k| k.fingerprint()).collect(),
        "",
        w.policy.quorum().unwrap_or((1, keys.len())),
        None,
        false,
        false,
    );
    let work = Work {
        id: w.id,
        what,
        inputs,
    };
    state.set_making(Some(what));
    Effects::none().job(Job::new(MAKE, work, run))
}

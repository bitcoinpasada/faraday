use faraday_crypto::work::Compute;
use faraday_kernel::Never;
use faraday_kernel::session::{Admit, PutOutbox};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Job, JobKind, Notice, View, WalletId};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

use faraday_plan::Item;

use crate::{
    Built, Inputs, Msg, Order, Out, Part, Press, PublicFile, PublicFiles, State, Then, Toast,
    answer_kept, inputs_of, kinds, made, offers, parts_made,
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
    let m = made(c, &work.inputs, &Built::of(&work.inputs), work.what);
    Msg::Made(work.id, work.what, m.files, m.toast)
}

/// What the worker is handed for the checklist: the wallet, its item, the kinds and the inputs.
struct Listing {
    id: WalletId,
    item: Item,
    kinds: Vec<PublicFile>,
    inputs: Inputs,
}

fn run_listing(work: Listing, c: &Compute) -> Msg {
    let parts = work.kinds.into_iter().map(Part::Kind).collect();
    let m = parts_made(c, &work.inputs, &Built::of(&work.inputs), parts);
    Msg::Listed(work.id, work.item, m.files, m.toast)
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
                put(files)
            }
            Msg::Checklist(order) => list(state, &order, cx),
            Msg::Listed(id, item, files, toast) => {
                if state.listing() != Some((id, item)) {
                    return Effects::none();
                }
                state.set_listing(None);
                if cx.view.session.wallet(id).is_none() {
                    return Effects::none();
                }
                let names = files.iter().map(|(n, _)| Text::of(n)).collect();
                let fx = put(files).out(Out::Listed {
                    wallet: id,
                    item,
                    names,
                });
                match toast {
                    Some(said) => fx.note(Toast::Said(Text::of(&said))),
                    None => fx,
                }
            }
            Msg::Put(name, true) => Effects::none().note(Toast::Waits(name, cx.view.facts.medium)),
            // A sheet's PDF the Outbox would not make (its text held a secret, or made no PDF).
            Msg::Put(name, false) if name.as_str().ends_with(".pdf") => {
                Effects::none().note(Toast::NoPdf(name))
            }
            Msg::Put(_, false) => Effects::none(),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        // The sheet is put away with the page it was over.
        if matches!(notice, Notice::Left) {
            state.set_open(None);
        }
        // A making for the checklist whose wallet went is not waited for.
        if let Some((id, _)) = state.listing()
            && cx.view.session.wallet(id).is_none()
        {
            state.set_listing(None);
        }
        Effects::none()
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}

/// Each made file put in the Outbox, a namesake replaced; its answer comes back as `Msg::Put`.
fn put(files: Vec<(String, Vec<u8>)>) -> Effects<Msg, Out> {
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

/// The checklist's **Make it** or **Make them**: the wallet's owned public inputs go to the
/// worker with the kinds the item makes. A wallet not in the session, an item that makes no
/// kind, or a making already under way is not started.
fn list(state: &mut State, order: &Order, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(w) = cx.view.session.wallet(order.wallet) else {
        return Effects::none();
    };
    let kinds = kinds(&w.policy, order);
    if state.listing().is_some() || kinds.is_empty() {
        return Effects::none();
    }
    let work = Listing {
        id: w.id,
        item: order.item,
        kinds,
        inputs: inputs_of(w, Some(order.omit)),
    };
    state.set_listing(Some((w.id, order.item)));
    Effects::none().job(Job::new(MAKE, work, run_listing))
}

/// A press on a kind: the wallet's owned public inputs go to the worker. A kind the wallet is not
/// offered, a sheet with no wallet, or one making already is not started.
fn make(state: &mut State, what: PublicFile, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(w) = state.open().and_then(|id| cx.view.session.wallet(id)) else {
        return Effects::none();
    };
    if state.making().is_some() || !offers(&w.policy, what) {
        return Effects::none();
    }
    let work = Work {
        id: w.id,
        what,
        inputs: inputs_of(w, None),
    };
    state.set_making(Some(what));
    Effects::none().job(Job::new(MAKE, work, run))
}

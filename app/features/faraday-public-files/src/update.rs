use faraday_crypto::work::Compute;
use faraday_kernel::Never;
use faraday_kernel::session::{Admit, PublicFile as Admitted, PutOutbox, PutOutboxParts};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Job, JobKind, Notice, View, WalletId};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

use faraday_plan::Item;

use crate::{
    Built, Inputs, Made, Msg, Order, Out, Part, Press, PublicFile, PublicFiles, Ready, State, Then,
    Toast, account_key_files, address_waits, answer_kept, inputs_of, made, offers, parts,
    parts_made, pngs,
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
    let (ready, toast) = ready(c, m);
    Msg::Made(work.id, work.what, ready, toast)
}

/// What the worker is handed for the checklist: the wallet, its item, what it makes
/// and the inputs.
struct Listing {
    id: WalletId,
    item: Item,
    parts: Vec<Part>,
    inputs: Inputs,
}

fn run_listing(work: Listing, c: &Compute) -> Msg {
    let m = parts_made(c, &work.inputs, &Built::of(&work.inputs), work.parts);
    let (ready, toast) = ready(c, m);
    Msg::Listed(work.id, work.item, ready, toast)
}

/// Costs a QR encoding and a PNG per picture's code. What was made, its pictures drawn, and what
/// the making said.
fn ready(c: &Compute, m: Made) -> (Ready, Option<String>) {
    let pictures = m.pictures.iter().map(|p| pngs(c, p)).collect();
    let ready = Ready {
        files: m.files,
        pictures,
        keys: m.keys,
    };
    (ready, m.toast)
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
                let names = files.names();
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
///
/// A text's picture goes as a public code's, and the pictures of one text's parts together.
fn put(ready: Ready) -> Effects<Msg, Out> {
    let files = ready
        .files
        .into_iter()
        .map(|(name, bytes)| (crate::files::sheet_admit(&name), name, bytes));
    let keys = ready
        .keys
        .into_iter()
        .map(|(name, bytes)| (Admitted::AccountKey, name, bytes));
    let mut fx = Effects::none();
    for (what, name, bytes) in files {
        fx = put_one(fx, what, Text::of(&name), Bytes::new(bytes));
    }
    for mut codes in ready.pictures {
        if codes.len() > 1 {
            let first = codes[0].0.clone();
            fx = fx.change(PutOutboxParts { files: codes }, first, |name, done| {
                Msg::Put(name, done.is_ok())
            });
        } else if let Some((name, png)) = codes.pop() {
            fx = put_one(fx, Admitted::Picture, name, png);
        }
    }
    for (what, name, bytes) in keys {
        fx = put_one(fx, what, Text::of(&name), Bytes::new(bytes));
    }
    fx
}

fn put_one(fx: Effects<Msg, Out>, what: Admitted, name: Text, bytes: Bytes) -> Effects<Msg, Out> {
    fx.change(
        PutOutbox {
            name: name.clone(),
            bytes,
            admit: Admit::Public(what),
        },
        name,
        |name, done| Msg::Put(name, done.is_ok()),
    )
}

/// The checklist's **Make it** or **Make them**: the wallet's owned public inputs go to the
/// worker with what the item makes, in the form the plan chose. A wallet not in the session, an item that makes no
/// kind, or a making already under way is not started.
fn list(state: &mut State, order: &Order, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(w) = cx.view.session.wallet(order.wallet) else {
        return Effects::none();
    };
    let inputs = inputs_of(w, Some(order.omit), cx);
    let mut parts = parts(&inputs, order);
    if state.listing().is_some() || parts.is_empty() {
        return Effects::none();
    }
    // The account keys' files are made here, from the keys held, and go to the worker made.
    if order.item == Item::PublicFiles {
        parts.push(Part::Ready(account_key_files(w, cx)));
    }
    let work = Listing {
        id: w.id,
        item: order.item,
        parts,
        inputs,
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
    if state.making().is_some() || !offers(&w.policy, address_waits(w, &cx.view), what) {
        return Effects::none();
    }
    let work = Work {
        id: w.id,
        what,
        inputs: inputs_of(w, None, cx),
    };
    state.set_making(Some(what));
    Effects::none().job(Job::new(MAKE, work, run))
}

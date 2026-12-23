use faraday_crypto::work::Compute;
use faraday_kernel::Never;
use faraday_kernel::session::Draw;
use faraday_kernel::vaults::{self, Closed};
use faraday_kernel::{Carried, ChangeId, Ctx, Done, Effects, Feature, Job, View};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_port::ask::Memory;

use crate::msg::Done as Sealed;
use crate::outcome::{Outcomes, SEALED};
use crate::run::{self, Next, SealWork};
use crate::state::Target;
use crate::{Msg, Out, SEAL, State, VaultSeal};

impl Feature for VaultSeal {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    /// What the lock before this build did is taken from the carry, once.
    fn start(carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let last = carried.take::<Outcomes>(SEALED).unwrap_or_default();
        (State::new(last), Effects::none())
    }

    /// The seal's steps need the store, which only the vault composite holds `&mut`: they are
    /// [`drive`], called by it. A press or a message that reaches here has no store and does
    /// nothing.
    fn update(_state: &mut State, _msg: Msg, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        Effects::none()
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }

    /// What this lock did with each vault goes across (05 §7.4).
    fn carry(state: &mut State, into: &mut Carried) {
        into.put(SEALED, &Outcomes(core::mem::take(&mut state.outcomes)));
    }
}

/// The runtime's `Close` at a lock: every open vault is met in turn (sealed when changed and
/// `seal`, else closed), and `close` is answered once, at the end.
pub fn lock(
    state: &mut State,
    store: &mut OpenVaults,
    targets: Vec<Target>,
    seal: bool,
    idle: bool,
    close: ChangeId,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    effects(run::begin_lock(
        state, store, targets, seal, idle, close, cx,
    ))
}

/// Whether a lock's `Close` waits for the seals under way. A second one given meanwhile says that
/// the seal running never returned (05 §7.2 step 3).
pub fn awaits_close(state: &State) -> bool {
    state.run.as_ref().is_some_and(|r| r.close.is_some())
}

/// The seal running never returned: each vault not sealed yet is let go with its changes lost, and
/// `close` is answered, so the lock goes on (`main`'s `seal_given_up`).
pub fn give_up(state: &mut State, close: ChangeId) -> Effects<Msg, Out> {
    effects(run::give_up(state, close))
}

/// One vault sealed alone and closed, the rest left open: never the vault card's, whose Lock is
/// the app's Lock and seals every open vault. `None` while a run is under way.
pub fn lock_one(
    state: &mut State,
    store: &mut OpenVaults,
    target: Target,
    cx: &Ctx<'_>,
) -> Option<Effects<Msg, Out>> {
    run::begin_one(state, store, target, cx).map(effects)
}

/// A message of the seal, with the store it works on.
pub fn drive(
    state: &mut State,
    store: &mut OpenVaults,
    msg: Msg,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    effects(match msg {
        Msg::Press(press) => match press {},
        Msg::Free(n, free) => run::free(state, store, n, free, cx),
        Msg::Drawn(answer) => run::drawn(state, store, answer, cx),
        Msg::Sealed(done) => run::sealed(state, store, *done, cx),
        Msg::Put(result) => {
            let placed = result.ok();
            let file = placed.as_ref().map(|p| p.file);
            let sealing = state
                .run
                .as_ref()
                .and_then(|r| r.running.as_ref())
                .map(|t| t.id);
            state.written = sealing.zip(file);
            run::put(state, store, placed.map(|p| p.name), cx)
        }
    })
}

/// The one place a step becomes effects: the draw and the Outbox's put are kernel changes.
pub(crate) fn effects(next: Next) -> Effects<Msg, Out> {
    match next {
        Next::Nothing => Effects::none(),
        Next::Draw(n) => Effects::none().ask(Memory, n, Msg::Free),
        Next::Take(n) => Effects::none().change(
            Draw {
                what: "vault seal",
                n,
            },
            false,
            |_, answer| Msg::Drawn(answer),
        ),
        Next::Job(work) => Effects::none().job(Job::new(SEAL, *work, seal).heavy().seal()),
        Next::Put {
            name,
            bytes,
            copies,
        } => Effects::none().change(
            faraday_kernel::session::PutOutboxOver {
                name,
                bytes,
                copies,
                admit: faraday_kernel::session::Admit::Public(
                    faraday_kernel::session::PublicFile::Sealed,
                ),
            },
            false,
            |_, result| Msg::Put(result),
        ),
        Next::Finish(id) => {
            Effects::none().done(id, Done::Vaults(vaults::Done::Close(Closed::All)))
        }
        Next::Stop(id, stopped) => Effects::none()
            .note(stopped)
            .done(id, Done::Vaults(vaults::Done::Close(Closed::Stopped))),
    }
}

/// Costs an Argon2id run and a document write ([`faraday_keys::job::SealJob::run`]).
fn seal(work: SealWork, c: &Compute) -> Msg {
    let SealWork { job, id, name } = work;
    Msg::Sealed(Box::new(Sealed {
        sealed: job.run(c),
        id,
        name,
    }))
}

/// Whether `id` is one of the vault a seal run holds: a lookup for the composite's tests.
pub fn is_sealing(state: &State, id: VaultId) -> bool {
    state
        .run
        .as_ref()
        .and_then(|r| r.running.as_ref())
        .is_some_and(|r| r.id == id)
}

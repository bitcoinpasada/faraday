//! `ReadNode`: a Lightning node key read from an LND aezeed or a Core Lightning `hsm_secret` file
//! (03 §7.3; `main`'s `Lightning::resolve` and `Lightning::read_file`).
//!
//! The owner builds the job (A35). The typed words are read here into word numbers, and they and
//! the passphrase are moved into the job, which wipes them as it ends; a file's bytes are copied
//! from the session's files into a wiping buffer the job owns, never through the feature. The
//! answer is the node, which wipes as it drops; the owner keeps only the id of the read out: a
//! newer read, a moving session and a lock answer it `Stopped`, and the job's late result is
//! dropped, wiped.

use faraday_crypto::Zeroizing;
use faraday_kernel::session::{self, NodeFrom, NodeRefusal, ReadNode};
use faraday_kernel::{AtLock, ChangeId, Ctx, Effects, Job, JobKind, plain_at_lock};
use faraday_keys::hsm_secret::{HsmJob, HsmRead};
use faraday_keys::lightning::{AezeedJob, AezeedRead};
use faraday_text::secret::SecretText;

use crate::aezeed::Unread;
use crate::{Msg, Out, State};
use faraday_kernel::medium::stick_in_the_way;

/// The job that stretches the passphrase and opens the aezeed or the file.
pub(crate) const NODE: JobKind = JobKind("session.node");

/// The read out: its id, no value.
struct Running(ChangeId);

plain_at_lock!(Running);

/// The node read out, if any. No value: an id, which a lock drops.
#[derive(AtLock, Default)]
pub(crate) struct Nodes {
    #[lock(session)]
    out: Option<Running>,
}

/// One read: an aezeed's or a file's.
enum Work {
    /// An aezeed's read.
    Aezeed(AezeedJob),
    /// An `hsm_secret` file's read.
    File(HsmJob),
}

/// What a [`Work`] gave back, wiped as it drops.
pub enum Found {
    /// An aezeed's read, boxed: the larger.
    Aezeed(Box<AezeedRead>),
    /// An `hsm_secret` file's read.
    File(HsmRead),
}

/// Costs what an aezeed read costs (a scrypt stretch, AEZ's decryption and a master key) or what
/// an `hsm_secret` read costs (with a passphrase, an Argon2id stretch). The read, its inputs
/// wiped as it ends.
fn run(work: (ChangeId, Work), c: &faraday_crypto::work::Compute) -> Msg {
    let (id, work) = work;
    let found = match work {
        Work::Aezeed(job) => Found::Aezeed(Box::new(job.run(c))),
        Work::File(job) => Found::File(job.run(c)),
    };
    Msg::NodeRead(id, found)
}

/// The read out, if any, is answered `Stopped`, so its job's result is dropped when it comes.
fn replaced(state: &mut State) -> Effects<Msg, Out> {
    match state.node.out.take() {
        Some(Running(id)) => {
            crate::update::answer(id, session::Done::ReadNode(Err(NodeRefusal::Stopped)))
        }
        None => Effects::none(),
    }
}

/// A lock that stops: the read out is answered `Stopped`. A stick arriving does not stop it here;
/// the page forgets its ticket and drops the late answer.
pub(crate) fn stopped(state: &mut State) -> Effects<Msg, Out> {
    replaced(state)
}

/// A moving session takes no read; one still out is answered `Stopped`.
pub(crate) fn moving(state: &mut State, id: ChangeId) -> Effects<Msg, Out> {
    replaced(state).and(crate::update::answer(
        id,
        session::Done::ReadNode(Err(NodeRefusal::Moving)),
    ))
}

/// A read: refused before any work while keys may not load; else the aezeed's words are read
/// into numbers, or the file's bytes copied, and the job goes out. A read still out is answered
/// `Stopped` whatever this one's outcome, so the newer ask is the only one left.
pub(crate) fn read(
    state: &mut State,
    id: ChangeId,
    change: ReadNode,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let older = replaced(state);
    let refuse = |why: NodeRefusal| crate::update::answer(id, session::Done::ReadNode(Err(why)));
    // As the aezeed read for Convert: a stick in the way or a self-test not yet passed refuses
    // before any work, and what was typed is dropped unread.
    if let Some(noun) = stick_in_the_way(cx.view.facts) {
        let line = faraday_text::Text::fill(faraday_strings::EN.stick_keys_keys_load, &[noun]);
        return older.and(refuse(NodeRefusal::Refused(line)));
    }
    if !cx.view.facts.may_load_keys() {
        let line = faraday_text::Text::of(faraday_strings::EN.vault_load_after_selftest);
        return older.and(refuse(NodeRefusal::Refused(line)));
    }
    let work = match change.from {
        NodeFrom::Aezeed { words, passphrase } => {
            let numbers = match crate::aezeed::numbers(words.as_str()) {
                Ok(n) => n,
                Err(Unread::Count(n)) => return older.and(refuse(NodeRefusal::Count(n))),
                Err(Unread::NotInList(k)) => return older.and(refuse(NodeRefusal::NotInList(k))),
            };
            Work::Aezeed(state.store.keys().aezeed_job(&numbers, passphrase))
        }
        NodeFrom::File { file, passphrase } => {
            let Some(mut bytes) = state.files.copy_for_job(file) else {
                return older.and(refuse(NodeRefusal::Gone));
            };
            let bytes = Zeroizing::new(core::mem::take(bytes.expose_mut()));
            let asked = passphrase.is_some();
            let job = state
                .store
                .keys()
                .hsm_job(bytes, passphrase.unwrap_or_else(|| SecretText::of("")));
            // A file that asks for a passphrase is not stretched under an empty one: the flow asks.
            if !asked && job.needs_passphrase() {
                return older.and(refuse(NodeRefusal::Asks));
            }
            Work::File(job)
        }
    };
    state.node.out = Some(Running(id));
    older.job(Job::new(NODE, (id, work), run))
}

/// The job's read arrived: dropped, and wiped, unless it is the one out; else the node, or the
/// keys' refusal (the demo's included).
pub(crate) fn read_done(state: &mut State, id: ChangeId, found: Found) -> Effects<Msg, Out> {
    if state.node.out.as_ref().map(|r| r.0) != Some(id) {
        return Effects::none();
    }
    state.node.out = None;
    let keys = state.store.keys();
    let node = match found {
        Found::Aezeed(read) => keys.aezeed_node(*read).map_err(NodeRefusal::Aezeed),
        Found::File(read) => keys.hsm_node(read).map_err(NodeRefusal::File),
    };
    crate::update::answer(id, session::Done::ReadNode(node))
}

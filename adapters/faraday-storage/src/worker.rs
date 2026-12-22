//! The thread the sticks' work runs on, so `carry` never waits on a stick (02 §1): asks go in
//! one at a time and in order (P19), answers and the listing of the sticks come back through
//! `poll`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use faraday_crypto::work::{Compute, Hooks};
use faraday_port::event::SticksFact;
use faraday_port::storage::{StickInfo, StorageAsk};
use faraday_port::{Answer, AskId, Event, Waker};

use crate::Sticks;
use crate::serve::serve;

/// How often the sticks are looked at when no ask is waiting.
const SCAN: Duration = Duration::from_millis(700);

/// How long a stick the grant has not handed out yet is kept from a clean app, from the start and
/// from each stick that newly shows: the grant hands it over within half a second, and the app's
/// first look at it then sees its files, not an empty stick (02 §8). After this it is listed as
/// it is.
const HIDE_WAITING: Duration = Duration::from_secs(2);

/// What goes in to the thread.
enum Job {
    /// An ask of the sticks, answered in order.
    Ask(AskId, StorageAsk),
    /// Look at the sticks now and tell the app of them again, whether or not they changed.
    Relist,
}

pub struct Worker {
    jobs: Sender<Job>,
    events: Receiver<Event>,
    waker: Arc<Mutex<Option<Arc<dyn Waker>>>>,
    /// The app has said it is not clean (`Order::Clean(false)`).
    unclean: Arc<AtomicBool>,
}

impl Worker {
    pub fn start(sticks: Box<dyn Sticks>) -> Worker {
        Worker::start_with(sticks, HIDE_WAITING, SCAN)
    }

    /// As [`Worker::start`], a stick not handed out yet kept from a clean app for `hide`, the
    /// sticks looked at every `scan`.
    pub fn start_with(sticks: Box<dyn Sticks>, hide: Duration, scan: Duration) -> Worker {
        let (jobs, job_rx) = mpsc::channel();
        let (out, events) = mpsc::channel();
        let waker: Arc<Mutex<Option<Arc<dyn Waker>>>> = Arc::new(Mutex::new(None));
        let thread_waker = waker.clone();
        let unclean = Arc::new(AtomicBool::new(false));
        let thread_unclean = unclean.clone();
        let spawned = std::thread::Builder::new()
            .name(String::from("sticks"))
            .spawn(move || {
                run(
                    sticks,
                    &job_rx,
                    &out,
                    &thread_waker,
                    &thread_unclean,
                    (hide, scan),
                )
            });
        drop(spawned);
        Worker {
            jobs,
            events,
            waker,
            unclean,
        }
    }

    /// Whether the app is clean now.
    pub fn clean(&self, on: bool) {
        self.unclean.store(!on, Ordering::Relaxed);
    }

    pub fn wake_with(&mut self, waker: Arc<dyn Waker>) {
        *crate::sync::lock(&self.waker) = Some(waker);
    }

    pub fn send(&self, id: AskId, ask: StorageAsk) {
        // A worker that has ended answers nothing; the runtime's own timeout reads that.
        let _ = self.jobs.send(Job::Ask(id, ask));
    }

    /// Has the thread look at the sticks now and tell the app of every one again (a new session
    /// starts from the sticks as they are).
    pub fn relist(&self) {
        let _ = self.jobs.send(Job::Relist);
    }

    pub fn poll(&mut self) -> Option<Event> {
        self.events.try_recv().ok()
    }
}

/// The thread's token, minted once as it starts for the work the sticks do: it draws nothing, so
/// its hooks count nothing and never ask for a stop (docs/COMPUTE.md section 3).
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: the sticks thread, which draws nothing (docs/COMPUTE.md section 3)"
)]
pub(crate) fn mint() -> Compute {
    Compute::new(Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn run(
    mut sticks: Box<dyn Sticks>,
    jobs: &Receiver<Job>,
    out: &Sender<Event>,
    waker: &Mutex<Option<Arc<dyn Waker>>>,
    unclean: &AtomicBool,
    (hide, scan): (Duration, Duration),
) {
    let say = |event: Event| -> bool {
        let sent = out.send(event).is_ok();
        if let Some(w) = crate::sync::lock(waker).as_ref() {
            w.wake();
        }
        sent
    };
    let c = mint();
    let mut listed: Option<Vec<StickInfo>> = None;
    let mut problems: Option<Vec<(faraday_port::storage::StickId, bool)>> = None;
    let mut wait = Duration::ZERO;
    let mut hide_until = Instant::now() + hide;
    let mut waiting_before: Vec<faraday_port::storage::StickId> = Vec::new();
    loop {
        match jobs.recv_timeout(wait) {
            Ok(Job::Ask(id, ask)) => {
                let answer = serve(sticks.as_mut(), &c, ask);
                if !say(Event::Answer(id, Answer::Storage(answer))) {
                    return;
                }
            }
            Ok(Job::Relist) => {
                listed = None;
                problems = None;
                wait = Duration::ZERO;
            }
            Err(RecvTimeoutError::Timeout) => {
                let mut now = sticks.list(&c);
                let waiting = sticks.waiting();
                // A stick that newly shows without being handed out is kept back again for a
                // moment; a stick that is in and not handed out is never told of before then, so
                // the app's first look at it is at its files.
                if waiting.iter().any(|w| !waiting_before.contains(w)) {
                    hide_until = Instant::now() + hide;
                }
                waiting_before.clone_from(&waiting);
                if !unclean.load(Ordering::Relaxed) && Instant::now() < hide_until {
                    now.retain(|s| !waiting.contains(&s.id));
                }
                if listed.as_ref() != Some(&now) {
                    listed = Some(now.clone());
                    if !say(Event::Sticks(SticksFact::Listed(now))) {
                        return;
                    }
                }
                let bad = sticks.problems();
                if problems.as_ref() != Some(&bad) {
                    problems = Some(bad.clone());
                    for (stick, read_only) in bad {
                        if !say(Event::Sticks(SticksFact::Problem { stick, read_only })) {
                            return;
                        }
                    }
                }
                wait = scan;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

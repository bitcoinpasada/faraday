//! Each system ask a Starter feature makes reaches the adapter and comes back as the answer its
//! own request takes, and the facts of this computer come first.

use std::sync::Arc;
use std::time::{Duration, Instant};

use faraday_port::event::SystemFact;
use faraday_port::system::CheckAgain;
use faraday_port::{Adapters, Answer, Ask, AskId, Effect, Event, Request, Waker};

use super::scratch::Scratch;
use crate::work::Env;
use crate::{System, os};

struct Quiet;

impl Waker for Quiet {
    fn wake(&self) {}
}

/// Carries `ask` as ask `n` and gathers every event until its answer, within ten seconds.
fn until_answer(system: &mut System, n: u32, ask: Ask) -> (Vec<Event>, Answer) {
    let id = AskId { generation: 0, n };
    system.carry(Effect::Ask(id, ask));
    let mut before = Vec::new();
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        match system.poll() {
            Some(Event::Answer(got, answer)) if got == id => return (before, answer),
            Some(event) => before.push(event),
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    panic!("ask {n} was not answered");
}

/// The host of a test: installs go under `home`, and no boot tool is trusted, so nothing of
/// this computer's home folder or firmware is touched.
#[cfg(not(windows))]
fn host(home: &std::path::Path) -> os::Host {
    os::Host {
        dirs: Some(crate::linux::install::Dirs::new(
            home.to_path_buf(),
            Some(home.join(".cache")),
        )),
        trusted: Some(crate::linux::boot::Trusted {
            dirs: Vec::new(),
            uid: 0,
        }),
    }
}

#[cfg(windows)]
fn host(_home: &std::path::Path) -> os::Host {
    os::Host::default()
}

/// An adapter whose home folder is `home`.
fn system_in(home: &std::path::Path) -> System {
    System::made(
        Arc::new(Quiet),
        Env {
            downloads: home.join("Downloads"),
            image: None,
            host: host(home),
        },
    )
}

/// Invariant: The Starter hears this computer's facts at the adapter's start and, with what is of concern, again before Check again is answered, so Home's checklist is the one just read.
/// Regression: Check again was answered before the facts it read, so Home showed the old checklist as checked; or the check read the computer and left what is of concern as it was.
/// Owner: adapter
#[test]
fn check_again_is_answered_after_the_facts_it_read() {
    let home = Scratch::new("check-again");
    let mut system = system_in(&home);
    let (before, answer) = until_answer(&mut system, 1, CheckAgain.into());
    assert!(CheckAgain::take(answer).is_ok());
    let computers = before
        .iter()
        .filter(|e| matches!(e, Event::System(SystemFact::Computer(_))))
        .count();
    assert_eq!(computers, 2, "once at the start, once for the check");
    assert!(
        before
            .iter()
            .any(|e| matches!(e, Event::System(SystemFact::Concerns(_)))),
        "what is of concern is read again for the check"
    );
}

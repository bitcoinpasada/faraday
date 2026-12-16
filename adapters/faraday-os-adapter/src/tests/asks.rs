//! Each system ask a Starter feature makes reaches the adapter and comes back as the answer its
//! own request takes, and the facts of this computer come first.

use std::sync::Arc;
use std::time::{Duration, Instant};

use faraday_port::event::SystemFact;
use faraday_port::system::{
    BitLockerDo, BitLockerStep, CheckAgain, CheckBootFile, FindImages, Install, JudgeBoot,
    ListBootFiles, Mode, PrepareDemoSticks, ReadBitLocker, ReadRecoveryKey, ReadVersion,
    RemoveBootEntry, Source, Uninstall, WriteOrder, WriteStick,
};
use faraday_port::{Adapters, Answer, Ask, AskId, Effect, Event, Request, Text, Waker};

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

/// Whether the adapter's answer to `request` is the one its request type takes.
fn taken<R: Request>(system: &mut System, n: u32, request: R) -> bool {
    R::take(until_answer(system, n, request.into()).1).is_ok()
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

fn image() -> Source {
    Source::Image {
        path: Text::of("faraday.img"),
        sha256: Text::of("00"),
    }
}

/// Invariant: Every operating-system ask a Starter feature makes is answered, and with the answer its own request takes, so no feature waits forever or reads an answer as the adapter's fault.
/// Regression: the system asks' request types kept their todo!() bodies, or the adapter answered an ask with another ask's variant.
/// Owner: adapter
#[test]
fn every_system_ask_comes_back_as_its_own_answer() {
    let home = Scratch::new("every-ask");
    let mut system = system_in(&home);
    let order = WriteOrder {
        source: image(),
        disk: Text::of("disk"),
        device: Text::of("sdz"),
        serial: Text::of("serial"),
        size: 1 << 30,
        mode: Mode::Whole,
        clear_first: false,
        boot_file: None,
        name: None,
    };
    assert!(taken(&mut system, 1, WriteStick(order)));
    assert!(taken(&mut system, 2, Install));
    assert!(taken(&mut system, 3, Uninstall));
    assert!(taken(&mut system, 4, RemoveBootEntry));
    assert!(taken(&mut system, 5, ReadBitLocker));
    assert!(taken(&mut system, 6, BitLockerDo(BitLockerStep::Suspend)));
    assert!(taken(&mut system, 7, ReadRecoveryKey));
    let version = ReadVersion {
        disk: Text::of("disk"),
        serial: Text::of("serial"),
        size: 1 << 30,
        source: Some(image()),
    };
    assert!(taken(&mut system, 8, version));
    assert!(taken(&mut system, 9, ListBootFiles));
    let judge = JudgeBoot {
        disk: Text::of("disk"),
        serial: Text::of("serial"),
        size: 1 << 30,
        sha256: Text::of("00"),
        want: Text::of("00"),
        source: image(),
    };
    assert!(taken(&mut system, 10, judge));
    let check = CheckBootFile {
        path: Text::of("BOOTX64.EFI"),
        source: image(),
    };
    assert!(taken(&mut system, 11, check));
    let find = FindImages {
        dropped: vec![Text::of("faraday.img.xz")],
    };
    assert!(taken(&mut system, 12, find));
    assert!(taken(&mut system, 13, CheckAgain));
    assert!(taken(&mut system, 14, PrepareDemoSticks));
    // With no boot tool trusted a restart from the stick restarts nothing; on Windows it would
    // restart the computer, and is not asked here.
    #[cfg(not(windows))]
    {
        let restart = faraday_port::system::RestartFromStick {
            device: Text::of("sdz"),
        };
        assert!(taken(&mut system, 15, restart));
    }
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

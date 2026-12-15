//! The adapter's own answers and facts, driven as the Starter drives it: an ask carried, the
//! events polled, in a home folder and a downloads folder of the test's own and with no boot
//! tool trusted, so nothing of the builder's computer is touched.

use std::io::Cursor;
use std::sync::Arc;
use std::time::{Duration, Instant};

use faraday_payload::ImageKind;
use faraday_port::event::SystemFact;
use faraday_port::system::{
    FindImages, Install, ListBootFiles, Mode, Source, Uninstall, WriteOrder, WriteStick,
};
use faraday_port::{Adapters, AskId, Effect, Event, Request, Text, Waker};

use super::scratch::Scratch;
use crate::System;
use crate::work::Env;

struct Quiet;

impl Waker for Quiet {
    fn wake(&self) {}
}

/// An adapter whose home folder is `home`, with `image` as the developer's image.
fn system(home: &std::path::Path, image: Option<&std::path::Path>) -> System {
    System::made(
        Arc::new(Quiet),
        Env {
            downloads: home.join("Downloads"),
            image: image.map(std::path::Path::to_path_buf),
            host: crate::os::Host {
                dirs: Some(crate::linux::install::Dirs::new(
                    home.to_path_buf(),
                    Some(home.join(".cache")),
                )),
                trusted: Some(crate::linux::boot::Trusted {
                    dirs: Vec::new(),
                    uid: 0,
                }),
            },
        },
    )
}

/// Polls until an event `is`, within ten seconds, and gives it; every event seen on the way
/// goes to `seen`.
fn until(system: &mut System, seen: &mut Vec<Event>, is: impl Fn(&Event) -> bool) -> Event {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        match system.poll() {
            Some(event) if is(&event) => return event,
            Some(event) => seen.push(event),
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    panic!("the event did not come; seen {seen:?}");
}

/// Carries `request` as ask `n` and takes its answer.
fn ask<R: Request>(system: &mut System, seen: &mut Vec<Event>, n: u32, request: R) -> R::Answer {
    let id = AskId { generation: 0, n };
    system.carry(Effect::Ask(id, request.into()));
    let Event::Answer(_, answer) = until(
        system,
        seen,
        |e| matches!(e, Event::Answer(got, _) if *got == id),
    ) else {
        unreachable!("an answer was waited for");
    };
    R::take(answer).unwrap_or_else(|a| panic!("not the answer to ask {n}: {a:?}"))
}

/// Invariant: A developer's own image named at the start comes to the Starter as a fact with its SHA-256 and size.
/// Regression: the root did not hand `--image` to the adapter, so the Starter offered no developer's image to write (main's start hashed it).
/// Owner: adapter
#[test]
fn a_developers_image_named_at_the_start_is_told_with_its_sum() {
    let home = Scratch::new("system-dev-image");
    let bytes = b"a developer's image, not a real one".to_vec();
    let file = home.join("dev.img");
    std::fs::write(&file, &bytes).expect("written");
    let mut sys = system(&home, Some(&file));
    let Event::System(SystemFact::DevImage(told)) = until(&mut sys, &mut Vec::new(), |e| {
        matches!(e, Event::System(SystemFact::DevImage(_)))
    }) else {
        unreachable!("a developer's image was waited for");
    };
    let sum = faraday_payload::hash_image(Cursor::new(&bytes), ImageKind::Plain).expect("hashed");
    assert_eq!(told.path.as_str(), file.display().to_string());
    assert_eq!(told.sha256.as_str(), sum.sha256.to_string());
    assert_eq!(told.size, bytes.len() as u64);
}

/// Invariant: A downloads folder the Starter was started with is the folder the boot files are listed from, its signed-boot files newest first, and the folder is named in the answer.
/// Regression: the adapter listed the home folder's Downloads whatever `--downloads` said.
/// Owner: adapter
#[test]
fn the_downloads_folder_given_is_the_one_boot_files_are_listed_from() {
    let home = Scratch::new("system-downloads");
    let downloads = home.join("Downloads");
    std::fs::create_dir_all(&downloads).expect("folder");
    std::fs::write(downloads.join("BOOTX64.EFI"), b"a boot file").expect("written");
    std::fs::write(downloads.join("notes.txt"), b"not one").expect("written");
    let mut sys = system(&home, None);
    let (folder, files) = ask(&mut sys, &mut Vec::new(), 1, ListBootFiles);
    assert_eq!(folder.as_str(), downloads.display().to_string());
    assert_eq!(
        files.iter().map(Text::as_str).collect::<Vec<_>>(),
        [downloads.join("BOOTX64.EFI").display().to_string()]
    );
}

/// Invariant: Install puts the Starter in the person's home folder; Uninstall takes its menu entry away again and the Starter is told it is no longer installed.
/// Regression: Uninstall answered without telling the install and the boot entry afresh, so Home went on showing the Starter as installed (main).
/// Owner: adapter
#[test]
fn install_then_uninstall_leave_the_home_folder_as_it_was_and_tell_so() {
    let home = Scratch::new("system-install");
    std::fs::create_dir_all(home.join("Downloads")).expect("folder");
    std::fs::write(home.join("Downloads/received.txt"), b"a received file").expect("written");
    let mut sys = system(&home, None);
    let mut seen = Vec::new();
    ask(&mut sys, &mut seen, 1, Install).expect("installed");
    let program = home.join(".local/bin").join(crate::names::LINUX_BIN);
    assert!(program.is_file(), "the program is in the home folder");
    let menu = || {
        std::fs::read_dir(home.join(".local/share/applications"))
            .map(|d| d.flatten().map(|e| e.path()).next().unwrap_or_default())
            .unwrap_or_default()
    };
    assert!(menu().is_file(), "the menu entry is made");
    let done = ask(&mut sys, &mut seen, 2, Uninstall).expect("uninstalled");
    assert_eq!(
        done.boot_entry_kept, None,
        "a computer with no boot entry keeps none"
    );
    assert!(!menu().exists(), "the menu entry is gone");
    // The test program, which is not a Starter, is the copy that was installed: an uninstall
    // leaves a program that does not say it is the Starter's.
    assert!(program.is_file());
    assert!(
        home.join("Downloads/received.txt").is_file(),
        "the person's files stay"
    );
    until(&mut sys, &mut seen, |e| {
        matches!(e, Event::System(SystemFact::Installed(None)))
    });
}

/// Invariant: With no image list but the one built in, a search finds no image in an empty downloads folder, and an order for a source the adapter does not hold is refused without a byte of progress.
/// Regression: a write for an image the Starter was never told ran as if it were the developer's, or told progress for nothing.
/// Owner: adapter
#[test]
fn nothing_found_in_an_empty_folder_and_an_unknown_source_is_not_written() {
    let home = Scratch::new("system-unknown");
    let mut sys = system(&home, None);
    let mut seen = Vec::new();
    assert!(
        ask(
            &mut sys,
            &mut seen,
            1,
            FindImages {
                dropped: Vec::new()
            }
        )
        .is_empty()
    );
    let order = WriteOrder {
        source: Source::Image {
            path: Text::of("nowhere.img"),
            sha256: Text::of("00"),
        },
        disk: Text::of("disk"),
        device: Text::of("sdz"),
        serial: Text::of("serial"),
        size: 1 << 30,
        mode: Mode::Whole,
        clear_first: false,
        boot_file: None,
        name: None,
    };
    let answer = ask(&mut sys, &mut seen, 2, WriteStick(order));
    assert!(answer.is_err(), "{answer:?}");
    assert!(
        !seen
            .iter()
            .any(|e| matches!(e, Event::System(SystemFact::WriteProgress { .. }))),
        "{seen:?}"
    );
}

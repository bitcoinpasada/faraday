//! The desktop adapter over temporary folders: sticks as folders, the pills, Downloads, saving and
//! the print folder. The first test is `shells/demo`'s `a_persons_stick_folders_stay_as_they_left_them`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use faraday_desktop_adapter::Desktop;
use faraday_port::ask::PrintJob;
use faraday_port::bytes::Bytes;
use faraday_port::event::{HostFact, SticksFact};
use faraday_port::host::{HostAnswer, HostAsk};
use faraday_port::storage::{OnTaken, StickId, StickInfo, StorageAnswer, StorageAsk, Written};
use faraday_port::{Adapters, Answer, Ask, AskId, Effect, Event, Failure, Order, Waker};
use faraday_text::Text;

struct Quiet;

impl Waker for Quiet {
    fn wake(&self) {}
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("faraday-desktop-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn desktop(sticks: &Path, downloads: &Path, print: &Path) -> Desktop {
    Desktop::new(
        Text::of(&sticks.display().to_string()),
        Some(Text::of(&downloads.display().to_string())),
        Arc::new(Quiet),
    )
    .print_into(Text::of(&print.display().to_string()))
}

fn id(n: u32) -> AskId {
    AskId { generation: 1, n }
}

/// The next event that `want` takes, within five seconds.
fn next<T>(d: &mut Desktop, mut want: impl FnMut(Event) -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        match d.poll() {
            Some(e) => {
                if let Some(t) = want(e) {
                    return t;
                }
            }
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    panic!("no such event in five seconds");
}

fn sticks_now(d: &mut Desktop, mut ok: impl FnMut(&[StickInfo]) -> bool) -> Vec<StickInfo> {
    next(d, |e| match e {
        Event::Sticks(SticksFact::Listed(l)) if ok(&l) => Some(l),
        _ => None,
    })
}

fn answer(d: &mut Desktop, n: u32) -> Answer {
    next(d, |e| match e {
        Event::Answer(a, answer) if a == id(n) => Some(answer),
        _ => None,
    })
}

fn stick(name: &str) -> StickId {
    StickId(Text::of(name))
}

/// Invariant: A person's stick folders, hidden files included, stay byte for byte as they left them across every later start; a boot stick folder removed is not made again.
/// Regression: Starting again rewrites, empties or remakes a folder the person kept their files in.
/// Owner: adapter
#[test]
fn a_persons_stick_folders_stay_as_they_left_them() {
    let dir = folder("keep");
    let (downloads, print) = (folder("keep-dl"), folder("keep-print"));
    drop(desktop(&dir, &downloads, &print));
    let boot = dir.join("BOOTSTICK");
    let two = dir.join("STICK-2");
    assert_eq!(std::fs::read_dir(&boot).unwrap().count(), 0);
    assert_eq!(std::fs::read_dir(&two).unwrap().count(), 0);
    let files = [
        (boot.join("vault.kdbx"), b"vault bytes".to_vec()),
        (boot.join(".faraday-testkit"), b"an old mark".to_vec()),
        (two.join("SHA256SUMS"), b"sums".to_vec()),
        (dir.join("STICK-3").join("notes.txt"), b"notes".to_vec()),
    ];
    for (path, bytes) in &files {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    drop(desktop(&dir, &downloads, &print));
    drop(desktop(&dir, &downloads, &print));
    for (path, bytes) in &files {
        assert_eq!(&std::fs::read(path).unwrap(), bytes, "{}", path.display());
    }
    std::fs::remove_dir_all(&boot).unwrap();
    drop(desktop(&dir, &downloads, &print));
    assert!(!boot.exists());
    for d in [&dir, &downloads, &print] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Invariant: The boot stick is in when the app opens, and a pill puts a backup stick in (its folder made) and pulls it out again, each change listed at once.
/// Regression: A pill that changes nothing the app is told, or a backup stick that never appears.
/// Owner: adapter
#[test]
fn a_pill_puts_a_stick_in_and_pulls_it_out() {
    let dir = folder("pills");
    let (downloads, print) = (folder("pills-dl"), folder("pills-print"));
    let mut d = desktop(&dir, &downloads, &print);
    let first = sticks_now(&mut d, |_| true);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].id, stick("BOOTSTICK"));
    assert!(first[0].boot);
    d.carry(Effect::Order(Order::ToggleStick(stick("STICK-2"))));
    let two = sticks_now(&mut d, |l| l.len() == 2);
    assert!(two.iter().any(|s| s.id == stick("STICK-2") && !s.boot));
    d.carry(Effect::Order(Order::ToggleStick(stick("STICK-2"))));
    let back = sticks_now(&mut d, |l| l.len() == 1);
    assert_eq!(back[0].id, stick("BOOTSTICK"));
    // A name that is not one folder's is no stick.
    d.carry(Effect::Order(Order::ToggleStick(stick("../escape"))));
    assert!(!dir.parent().unwrap().join("escape").exists());
    for d in [&dir, &downloads, &print] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Invariant: A session that starts again (a reset) is told of every stick that is in and of Downloads, though nothing changed since the last listing.
/// Regression: Sticks and Downloads were told again only if they differed from the last listing, so the new session saw none.
/// Owner: adapter
#[test]
fn a_reset_lists_the_sticks_and_downloads_again_though_nothing_changed() {
    let dir = folder("reset-lists");
    let (downloads, print) = (folder("reset-dl"), folder("reset-print"));
    let mut d = desktop(&dir, &downloads, &print);
    /// The next listing of the sticks, once Downloads has been told too.
    fn told(d: &mut Desktop) -> Vec<StickInfo> {
        let (mut sticks, mut listed) = (None, false);
        next(d, |e| {
            match e {
                Event::Sticks(SticksFact::Listed(l)) => sticks = Some(l),
                Event::Host(HostFact::Downloads { .. }) => listed = true,
                _ => {}
            }
            listed.then(|| sticks.take()).flatten()
        })
    }
    let first = told(&mut d);
    assert_eq!(first.len(), 1);
    d.carry(Effect::Order(Order::Exit(
        faraday_port::order::Exit::Reset(1),
    )));
    assert_eq!(told(&mut d), first);
    for d in [&dir, &downloads, &print] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Invariant: What the app asked before a reset and was not yet begun is neither done nor answered; what it asks afterwards is.
/// Regression: An ask of the scope that was locked is answered into the next one, or a file is saved for it.
/// Owner: adapter
#[test]
fn a_dropped_generation_is_neither_done_nor_answered() {
    let dir = folder("dropped");
    let (downloads, print) = (folder("dropped-dl"), folder("dropped-print"));
    let mut d = desktop(&dir, &downloads, &print);
    d.carry(Effect::Order(Order::Exit(
        faraday_port::order::Exit::Reset(1),
    )));
    let save = |generation, name: &str| {
        Effect::Ask(
            AskId { generation, n: 1 },
            Ask::Host(HostAsk::Save {
                name: Text::of(name),
                bytes: Bytes::new(b"x".to_vec()),
            }),
        )
    };
    let memory = |generation| Effect::Ask(AskId { generation, n: 2 }, Ask::Memory);
    d.carry(save(1, "dropped.txt"));
    d.carry(memory(1));
    d.carry(save(2, "live.txt"));
    d.carry(memory(2));
    let mut live = 0;
    next(&mut d, |e| {
        if let Event::Answer(a, _) = e {
            assert_eq!(a.generation, 2, "a dropped ask was answered");
            live += 1;
        }
        (live == 2).then_some(())
    });
    assert!(!downloads.join("dropped.txt").exists());
    for d in [&dir, &downloads, &print] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Invariant: A file written to a folder stick is read back as it was; a second write under the name never goes over the file; a stick that is out answers `Gone`.
/// Regression: A write over a person's file, or a read of a stick that is pulled.
/// Owner: adapter
#[test]
fn a_folder_stick_writes_reads_and_refuses() {
    let dir = folder("rw");
    let (downloads, print) = (folder("rw-dl"), folder("rw-print"));
    let mut d = desktop(&dir, &downloads, &print);
    let write = |n: u32, name: &str, bytes: &[u8], stick_id: StickId| {
        Effect::Ask(
            id(n),
            Ask::Storage(StorageAsk::Write {
                stick: stick_id,
                name: Text::of(name),
                bytes: Bytes::new(bytes.to_vec()),
                copies: Vec::new(),
                replace: false,
                renamed: false,
                on_taken: OnTaken::Ask,
            }),
        )
    };
    d.carry(write(1, "a.txt", b"first", stick("BOOTSTICK")));
    let Answer::Storage(StorageAnswer::Written(Ok(Written::Wrote { wrote_as }))) =
        answer(&mut d, 1)
    else {
        panic!("not written");
    };
    assert_eq!(wrote_as.as_str(), "a.txt");
    d.carry(Effect::Ask(
        id(2),
        Ask::Storage(StorageAsk::Read {
            stick: stick("BOOTSTICK"),
            name: Text::of("a.txt"),
        }),
    ));
    let Answer::Storage(StorageAnswer::Read(Ok(bytes))) = answer(&mut d, 2) else {
        panic!("not read");
    };
    assert_eq!(bytes.expose().as_slice(), b"first");
    // The name is taken: the file stays what it was, and the second goes beside it.
    d.carry(write(3, "a.txt", b"second", stick("BOOTSTICK")));
    let Answer::Storage(StorageAnswer::Written(Ok(Written::Wrote { wrote_as }))) =
        answer(&mut d, 3)
    else {
        panic!("the second file is not written");
    };
    let read = |name: &str| std::fs::read(dir.join("BOOTSTICK").join(name)).unwrap();
    assert_eq!(read("a.txt"), b"first");
    assert_ne!(wrote_as.as_str(), "a.txt");
    assert_eq!(read(wrote_as.as_str()), b"second");
    // STICK-2 is not in.
    d.carry(write(4, "b.txt", b"x", stick("STICK-2")));
    let Answer::Storage(StorageAnswer::Written(Err(why))) = answer(&mut d, 4) else {
        panic!("written to a stick that is out");
    };
    assert_eq!(why, Failure::Gone);
    for d in [&dir, &downloads, &print] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Invariant: Downloads is listed to the app, a received file is saved there under a free name and never over a file, and a PDF goes to the print folder.
/// Regression: A received file that replaces a person's download or leaves a staging file beside it, or a listing that never reaches the app.
/// Owner: adapter
#[test]
fn downloads_are_listed_saved_beside_and_printed() {
    let dir = folder("host");
    let (downloads, print) = (folder("host-dl"), folder("host-print"));
    std::fs::create_dir_all(&downloads).unwrap();
    std::fs::write(downloads.join("old.txt"), b"mine").unwrap();
    let mut d = desktop(&dir, &downloads, &print);
    let files = next(&mut d, |e| match e {
        Event::Host(HostFact::Downloads { files, .. }) => Some(files),
        _ => None,
    });
    assert_eq!(files, vec![(Text::of("old.txt"), 4)]);
    for n in 1..=2 {
        d.carry(Effect::Ask(
            id(n),
            Ask::Host(HostAsk::Save {
                name: Text::of("old.txt"),
                bytes: Bytes::new(b"new".to_vec()),
            }),
        ));
        let Answer::Host(HostAnswer::Saved(Ok(path))) = answer(&mut d, n) else {
            panic!("not saved");
        };
        assert!(path.as_str().ends_with(&format!("old ({}).txt", n + 1)));
    }
    assert_eq!(std::fs::read(downloads.join("old.txt")).unwrap(), b"mine");
    // Each save is one new file, and no staging file stays beside them.
    let mut names: Vec<_> = std::fs::read_dir(&downloads)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["old (2).txt", "old (3).txt", "old.txt"]);
    d.carry(Effect::Ask(
        id(3),
        Ask::Print(PrintJob {
            name: Text::of("sheet.pdf"),
            pdf: Bytes::new(b"%PDF".to_vec()),
            holds_secret: false,
        }),
    ));
    assert!(matches!(answer(&mut d, 3), Answer::Printed(Ok(_))));
    assert_eq!(std::fs::read(print.join("sheet.pdf")).unwrap(), b"%PDF");
    // A name with a path in it is refused.
    d.carry(Effect::Ask(
        id(4),
        Ask::Host(HostAsk::Save {
            name: Text::of("../x"),
            bytes: Bytes::new(Vec::new()),
        }),
    ));
    assert!(matches!(
        answer(&mut d, 4),
        Answer::Host(HostAnswer::Saved(Err(_)))
    ));
    for d in [&dir, &downloads, &print] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Invariant: A vault written to a folder stick under the name of a file over the read limit is answered as a name taken with no hash, so that the person is asked, and that file stays as it was.
/// Regression: The answer was that the vault was too large for the stick, so nobody was told of the file in its way.
/// Owner: adapter
#[test]
fn a_name_taken_by_a_file_too_long_to_read_is_said_with_no_hash() {
    let dir = folder("taken-long");
    let (downloads, print) = (folder("taken-long-dl"), folder("taken-long-print"));
    let mut d = desktop(&dir, &downloads, &print);
    let long = dir.join("BOOTSTICK").join("v.kdbx");
    let size = 100 << 20;
    // A vault whole to its last block, as the write reads its header.
    let mut vault = faraday_codec::vault_file::SIGNATURE.to_vec();
    vault.extend_from_slice(&[0, 0, 4, 0, 0, 0, 0, 0, 0]);
    vault.extend_from_slice(&[1; 64]);
    vault.extend_from_slice(&[9; 32]);
    vault.extend_from_slice(&65_536u32.to_le_bytes());
    vault.resize(vault.len() + 65_536, 5);
    vault.extend_from_slice(&[9; 32]);
    vault.extend_from_slice(&0u32.to_le_bytes());
    // Sparse: no bytes are written.
    std::fs::File::create(&long).unwrap().set_len(size).unwrap();
    d.carry(Effect::Ask(
        id(1),
        Ask::Storage(StorageAsk::Write {
            stick: stick("BOOTSTICK"),
            name: Text::of("v.kdbx"),
            bytes: Bytes::new(vault),
            copies: Vec::new(),
            replace: true,
            renamed: false,
            on_taken: OnTaken::Ask,
        }),
    ));
    let Answer::Storage(StorageAnswer::Written(Ok(Written::NameTaken { on_stick, sha }))) =
        answer(&mut d, 1)
    else {
        panic!("the name is not said to be taken");
    };
    assert_eq!(on_stick.as_str(), "v.kdbx");
    assert!(sha.is_none());
    assert_eq!(std::fs::metadata(&long).unwrap().len(), size);
    for d in [&dir, &downloads, &print] {
        let _ = std::fs::remove_dir_all(d);
    }
}

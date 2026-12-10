//! The disk process (`docs/SECURITY-MODEL.md` "When root is used"), as the image runs it: as `ofdisk`,
//! with no privilege, over the two FIFOs `rcS` makes.
//!
//! ```text
//! faraday-disk REQUESTS RESPONSES [SYS DEV]
//! faraday-disk --list [SYS DEV]
//! ```
//!
//! `--list` prints every partition considered and what became of it, and
//! exits: for a machine being brought up, from the dev image's console.
//!
//! It reads one request frame from REQUESTS and writes one response frame
//! to RESPONSES, for as long as the shell keeps the pipe open. When the
//! shell goes (the app locks and a fresh process starts), the pipes are
//! opened again and the next shell is served. A frame that does not parse
//! ends the conversation rather than being guessed at.
//!
//! A picture's QR codes are read on a thread of their own: a photograph
//! takes seconds on a Pi, and the requests asked meanwhile are answered
//! first. Its answer carries its request's sequence number, and goes only
//! to the shell that asked; the shell asks for one picture at a time
//! (`docs/SPEED.md` §9).

/// A line on stderr that is never fatal: once `rcS` has ended, the
/// console this process was started on may refuse writes, and
/// `eprintln!` panics when a write fails.
macro_rules! say {
    ($($t:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($t)*);
    }};
}

use faraday_crypto::work::{Compute, Hooks};
use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use faraday_disk::Disks;
use faraday_files::proto::{self, Request, Response};
use faraday_strings::EN;
use faraday_text::{Text, text};

/// The process counts no work: it draws nothing and holds no job to stop.
const HOOKS: Hooks = Hooks {
    count: |_| {},
    stop: || false,
    progress: |_, _| {},
};

/// The medium the machine started from, as init records it
/// (`faraday_boot::medium`).
const RECORD: &str = "/etc/faraday/exchange";

/// The data partition's FAT serial as the image has it, which build.sh
/// writes (`docs/STICK-IDENTITY.md` §7).
const DATA_SERIAL: &str = "/etc/faraday/data-serial";

/// The image's data serial, as eight hex digits. Costs a file read.
fn image_serial() -> Option<u32> {
    let text = std::fs::read_to_string(DATA_SERIAL).ok()?;
    faraday_crypto::hex::decode_exact::<4>(text.trim()).map(u32::from_be_bytes)
}

/// The shell being served now, by the number of its conversation, and
/// the pipe its answers go down; `None` between shells.
type Now = Arc<Mutex<Option<(u64, File)>>>;

/// Sends `answer` to the shell of conversation `talk`, when it is still the
/// one served, and wipes it.
fn answer_to(now: &Now, talk: u64, seq: u32, mut answer: Response) -> std::io::Result<()> {
    let mut encoded = answer.encode();
    answer.wipe();
    let mut guard = now.lock().unwrap_or_else(PoisonError::into_inner);
    let sent = match guard.as_mut() {
        Some((t, tx)) if *t == talk => proto::send(tx, seq, &encoded),
        _ => Ok(()),
    };
    zeroize::Zeroize::zeroize(&mut encoded);
    sent
}

/// The thread that reads pictures for their codes: one picture at a time,
/// in the order asked, each answered to the conversation that asked. A
/// picture asked by a shell that has gone is not read.
fn pictures(now: Now) -> Sender<(u64, u32, Vec<u8>)> {
    let (jobs, asked) = mpsc::channel::<(u64, u32, Vec<u8>)>();
    std::thread::spawn(move || {
        // The thread's token, for the pictures it reads
        // (docs/COMPUTE.md §3). The process draws nothing, so it counts
        // nothing.
        #[expect(
            clippy::disallowed_methods,
            reason = "a mint: the disk process's pictures thread, which draws nothing (docs/COMPUTE.md §3)"
        )]
        let c = Compute::new(HOOKS);
        for (talk, seq, mut bytes) in asked {
            let current = now
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .is_some_and(|(t, _)| *t == talk);
            if !current {
                zeroize::Zeroize::zeroize(&mut bytes);
                continue;
            }
            let answer = faraday_files::picture_answer(&c, bytes);
            if let Err(e) = answer_to(&now, talk, seq, answer) {
                say!("faraday-disk: {e}");
            }
        }
    });
    jobs
}

/// Costs what `serve_on` costs.
fn serve(
    c: &Compute,
    disks: &mut Disks,
    requests: &Path,
    responses: &Path,
    talk: &mut u64,
    now: &Now,
    pictures: &Sender<(u64, u32, Vec<u8>)>,
) -> std::io::Result<()> {
    let mut rx = File::open(requests)?;
    let tx = OpenOptions::new().write(true).open(responses)?;
    *now.lock().unwrap_or_else(PoisonError::into_inner) = Some((*talk, tx));
    // Pieces an earlier shell left are not part of what this one writes.
    // A lock that came while a request was being served shows no end of
    // the requests pipe: the new app's `Open` request forgets them then.
    disks.forget_held();
    let served = serve_on(c, disks, &mut rx, talk, now, pictures);
    // A shell that has gone (an app stopped, a stick pulled) leaves no
    // pieces held for a write that will not come.
    disks.forget_held();
    // Whatever a picture still being read finds, this shell has gone.
    *now.lock().unwrap_or_else(PoisonError::into_inner) = None;
    served
}

/// Costs what `handle` costs.
fn serve_on(
    c: &Compute,
    disks: &mut Disks,
    rx: &mut File,
    talk: &mut u64,
    now: &Now,
    pictures: &Sender<(u64, u32, Vec<u8>)>,
) -> std::io::Result<()> {
    let mut last = Text::new();
    while let Some((seq, mut frame)) = proto::receive(rx)? {
        // A file read or written may be a seed in the clear, and this
        // process outlives the app's locks: what passed through is wiped.
        let decoded = Request::decode(&frame);
        zeroize::Zeroize::zeroize(&mut frame);
        let answer = match decoded {
            // The picture's bytes are read here; its codes on the
            // pictures' thread, which answers.
            Ok(Request::ReadQr { stick, name }) => {
                match disks.handle(c, Request::Read { stick, name }) {
                    Response::Bytes(bytes) => {
                        if let Err(mpsc::SendError((_, _, mut bytes))) =
                            pictures.send((*talk, seq, bytes))
                        {
                            zeroize::Zeroize::zeroize(&mut bytes);
                            faraday_disk::failed(Text::of(EN.disk_pictures_busy).into())
                        } else {
                            continue;
                        }
                    }
                    other => other,
                }
            }
            // A new app's opening is a conversation of its own: a picture the
            // old app asked, answered after this, is dropped by the pictures
            // thread (or not decoded at all).
            Ok(req @ Request::Open { .. }) => {
                let answer = disks.handle(c, req);
                let mut guard = now.lock().unwrap_or_else(PoisonError::into_inner);
                *talk = talk.wrapping_add(1);
                if let Some((t, _)) = guard.as_mut() {
                    *t = *talk;
                }
                drop(guard);
                answer
            }
            Ok(req) => {
                let answer = disks.handle(c, req);
                // A listing that changed is said on the console, for a
                // machine being brought up.
                if let Response::Sticks(s) = &answer {
                    let mut now = Text::new();
                    for (i, s) in s.iter().enumerate() {
                        if i > 0 {
                            now.push_str(", ");
                        }
                        // not wording: the console's line for a machine being brought up
                        now.push_str(&text!("{} {} files", &*s.id, s.files.len()));
                    }
                    if now != last {
                        // not wording: the console's line, as above
                        say!("faraday-disk: listing [{}]", &*now);
                        last = now;
                    }
                }
                answer
            }
            Err(_) => {
                answer_to(
                    now,
                    *talk,
                    seq,
                    faraday_disk::failed(Text::of(EN.disk_malformed).into()),
                )?;
                return Ok(());
            }
        };
        answer_to(now, *talk, seq, answer)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    // The serving loop's token, for the pictures a read hands back with
    // their codes (docs/COMPUTE.md §3). The process draws nothing, so it
    // counts nothing.
    #[expect(
        clippy::disallowed_methods,
        reason = "a mint: the disk process, which draws nothing (docs/COMPUTE.md §3)"
    )]
    let c = Compute::new(HOOKS);
    let args: Vec<OsString> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == "--list") {
        let (sys, dev) = match args.len() {
            4 => (args[2].as_os_str(), args[3].as_os_str()),
            _ => (OsStr::new("/sys"), OsStr::new("/dev")),
        };
        let disks = Disks::new(Path::new(sys), Path::new(dev))
            .with_medium(Path::new(RECORD), image_serial());
        for line in disks.explain() {
            println!("{}", line.as_str());
        }
        return ExitCode::SUCCESS;
    }
    if args.len() != 3 && args.len() != 5 {
        // not wording: the command line's usage, on the console
        say!("usage: faraday-disk REQUESTS RESPONSES [SYS DEV]");
        return ExitCode::from(2);
    }
    let (sys, dev) = match args.len() {
        5 => (args[3].as_os_str(), args[4].as_os_str()),
        _ => (OsStr::new("/sys"), OsStr::new("/dev")),
    };
    let mut disks =
        Disks::new(Path::new(sys), Path::new(dev)).with_medium(Path::new(RECORD), image_serial());
    let now: Now = Arc::new(Mutex::new(None));
    let jobs = pictures(now.clone());
    // Each shell served is a conversation of its own.
    let mut talk = 0u64;
    loop {
        talk = talk.wrapping_add(1);
        if let Err(e) = serve(
            &c,
            &mut disks,
            Path::new(&args[1]),
            Path::new(&args[2]),
            &mut talk,
            &now,
            &jobs,
        ) {
            say!("faraday-disk: {e}");
            // A pipe that cannot be opened is not opened again at once.
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}

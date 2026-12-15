//! The adapter's threads and what each ask is answered with (`docs/STARTER.md`; main's Starter
//! shell did the same on a thread per ask).
//!
//! Four threads send on the one event channel and wake the runtime after each event:
//!
//! - the ask thread answers the asks one at a time (02 §4.10); a stick's write runs on it and
//!   tells its progress as it goes;
//! - the disks thread follows the disks (`os::follow_disks`);
//! - the concerns thread reads the screens, USB devices and virtual machine of concern every
//!   three seconds and tells a change;
//! - the start thread tells what takes a read of files: the install, the boot entry, the images
//!   wanted and the developer's image, hashed whole.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use faraday_port::event::SystemFact;
use faraday_port::system::{Computer, Reason, Source, SystemAnswer, SystemAsk, WriteOrder};
use faraday_port::{Answer, AskId, Event, Text, Waker};

use crate::finder::{self, Finder};
use crate::image::Image;
use crate::os;
use crate::signed;
use crate::writer::Job;

/// How often what is of concern is read again.
const CONCERNS_EVERY: Duration = Duration::from_secs(3);

/// What the adapter is made with: the folders and the one developer's image.
pub(crate) struct Env {
    /// The folder a boot file is looked for in and an image is found in.
    pub(crate) downloads: PathBuf,
    /// The developer's image (`--image`), hashed at start.
    pub(crate) image: Option<PathBuf>,
    /// What the platform reads and acts on.
    pub(crate) host: os::Host,
}

/// Sends events to the runtime and wakes it.
#[derive(Clone)]
struct Tell {
    out: Sender<Event>,
    waker: Arc<dyn Waker>,
}

impl Tell {
    /// Whether the runtime still listens.
    fn event(&self, event: Event) -> bool {
        let sent = self.out.send(event).is_ok();
        self.waker.wake();
        sent
    }

    fn fact(&self, fact: SystemFact) -> bool {
        self.event(Event::System(fact))
    }
}

/// What the threads share: the host, the finder and the developer's image once hashed.
struct Shared {
    env: Env,
    finder: Finder,
    image: Mutex<Option<Image>>,
}

/// Starts the threads. The asks come in on `asked`; what they say goes out on `out`.
pub(crate) fn start(
    env: Env,
    asked: Receiver<(AskId, SystemAsk)>,
    out: Sender<Event>,
    waker: Arc<dyn Waker>,
) {
    let tell = Tell { out, waker };
    let shared = Arc::new(Shared {
        finder: Finder::new(finder::built_in_list()),
        image: Mutex::new(None),
        env,
    });
    let (forget, forgotten) = mpsc::channel();
    spawn("system", {
        let (tell, shared) = (tell.clone(), Arc::clone(&shared));
        move || asks(&shared, &tell, asked, &forget)
    });
    spawn("system-disks", {
        let tell = tell.clone();
        move || os::follow_disks(&mut |fact| tell.fact(fact), &forgotten)
    });
    spawn("system-concerns", {
        let tell = tell.clone();
        move || concerns(&tell)
    });
    spawn("system-start", move || begin(&shared, &tell));
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    // A thread that cannot start leaves its facts untold: nothing else to do about it.
    let spawned = std::thread::Builder::new()
        .name(String::from(name))
        .spawn(work);
    drop(spawned);
}

/// Tells what takes a read of files, once.
fn begin(shared: &Shared, tell: &Tell) {
    let host = &shared.env.host;
    if !tell.fact(SystemFact::Installed(host.installed())) {
        return;
    }
    if !tell.fact(SystemFact::BootEntry(host.boot_entry())) {
        return;
    }
    if !tell.fact(SystemFact::OtherEncryption(os::other_encryption())) {
        return;
    }
    let names = finder::image_names(finder::built_in_list().as_ref());
    if !tell.fact(SystemFact::ImagesWanted(names)) {
        return;
    }
    if let Some(path) = &shared.env.image {
        match Image::hash(path) {
            Ok(image) => {
                eprintln!(
                    "faraday-starter: {} is {} bytes, SHA-256 {}",
                    path.display(),
                    image.sum.size,
                    image.sum.sha256
                );
                let told = image.event();
                *shared
                    .image
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(image);
                tell.fact(SystemFact::DevImage(told));
            }
            Err(e) => eprintln!("faraday-starter: {e}"),
        }
    }
}

/// What is of concern, told at the first read and again at each change.
fn concerns(tell: &Tell) {
    let mut last = None;
    loop {
        let now = os::concerns();
        if last.as_ref() != Some(&now) && !tell.fact(SystemFact::Concerns(now.clone())) {
            return;
        }
        last = Some(now);
        std::thread::sleep(CONCERNS_EVERY);
    }
}

/// This computer's facts: what it says of itself and what is of concern.
fn computer_facts(tell: &Tell) -> bool {
    let computer: Computer = os::computer();
    tell.fact(SystemFact::Computer(computer)) && tell.fact(SystemFact::Concerns(os::concerns()))
}

/// Answers the asks one at a time, the facts of this computer first.
fn asks(shared: &Shared, tell: &Tell, asked: Receiver<(AskId, SystemAsk)>, forget: &Sender<Text>) {
    if !tell.fact(SystemFact::Computer(os::computer())) {
        return;
    }
    for (id, ask) in asked {
        // `CheckAgain`'s answer comes after the facts it made, so the app knows the check is done
        // (02 §4.10).
        if matches!(ask, SystemAsk::CheckAgain) && !computer_facts(tell) {
            return;
        }
        let (answer, then) = answer(shared, tell, forget, id, ask);
        if !tell.event(Event::Answer(id, Answer::System(answer))) {
            return;
        }
        for fact in then {
            if !tell.fact(fact) {
                return;
            }
        }
    }
}

/// What the writer takes for `source`: the release image found, or the developer's image the
/// Starter was told. A lookup.
fn job(shared: &Shared, source: &Source) -> Option<Job> {
    match source {
        Source::Found {
            path,
            xz_sha256,
            img_sha256,
        } => finder::found_job(path, xz_sha256, img_sha256),
        Source::Image { path, sha256 } => shared
            .image
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .filter(|i| {
                i.path.display().to_string() == path.as_str()
                    && i.sum.sha256.to_string() == sha256.as_str()
            })
            .map(|i| Job::Image(i.clone())),
    }
}

/// The answer to one ask, and the facts that follow it.
fn answer(
    shared: &Shared,
    tell: &Tell,
    forget: &Sender<Text>,
    id: AskId,
    ask: SystemAsk,
) -> (SystemAnswer, Vec<SystemFact>) {
    let host = &shared.env.host;
    let no = || Reason::NotCarried;
    let installed = || SystemFact::Installed(host.installed());
    let entry = || SystemFact::BootEntry(host.boot_entry());
    let answer = match ask {
        SystemAsk::RestartIntoFirmware => {
            SystemAnswer::RestartIntoFirmware(os::restart_into_firmware())
        }
        SystemAsk::CheckAgain => SystemAnswer::CheckedAgain,
        SystemAsk::ReadBitLocker => SystemAnswer::ReadBitLocker(os::bitlocker()),
        SystemAsk::BitLocker(step) => {
            let (result, now) = os::bitlocker_step(step);
            SystemAnswer::BitLocker { step, result, now }
        }
        SystemAsk::ReadRecoveryKey => SystemAnswer::RecoveryKey(os::recovery_key()),
        SystemAsk::WriteStick(order) => {
            return (
                SystemAnswer::WriteStick(write(shared, tell, forget, id, &order)),
                Vec::new(),
            );
        }
        SystemAsk::Install => {
            let done = host.install();
            let then = if done.is_ok() {
                vec![installed()]
            } else {
                Vec::new()
            };
            return (SystemAnswer::Install(done), then);
        }
        SystemAsk::Uninstall => {
            let done = host.uninstall();
            return (SystemAnswer::Uninstall(done), vec![installed(), entry()]);
        }
        SystemAsk::RemoveBootEntry => {
            return (
                SystemAnswer::RemoveBootEntry(host.remove_boot_entry()),
                vec![entry()],
            );
        }
        SystemAsk::RestartFromStick { device } => {
            SystemAnswer::RestartFromStick(host.restart_from_stick(&device))
        }
        // Linux reads a stick's version while listing the disks; Windows' elevated copy reads it.
        SystemAsk::ReadVersion {
            disk,
            serial,
            size,
            source,
        } => {
            // The release to judge the partition by, with the size of a developer's image, which
            // the elevated copy cannot work out. With none the stick is read all the same.
            let judge = source.and_then(|source| {
                let size = match job(shared, &source)? {
                    Job::Image(i) => Some(i.sum.size),
                    Job::Found { .. } => None,
                };
                Some((source, size))
            });
            let version = os::asked_version(&disk, &serial, size, judge);
            SystemAnswer::VersionRead {
                disk,
                serial,
                size,
                version,
            }
        }
        SystemAsk::ListBootFiles => SystemAnswer::BootFiles {
            folder: Text::formatted(format_args!("{}", shared.env.downloads.display())),
            files: signed::list(&shared.env.downloads),
        },
        SystemAsk::JudgeBoot {
            disk,
            serial,
            size,
            sha256,
            want,
            source,
        } => {
            let job = job(shared, &source);
            // A partition not read, or changed since it was listed, is answered as not signed:
            // the listed one already differs from the release's. With no release to judge by it
            // is answered as not judged.
            let read = os::read_boot_partition(&disk, &serial, size);
            let signed = job.map(|job| {
                read.is_some_and(|bytes| {
                    signed::sha256(&bytes) == sha256 && signed::is_release_signed(&job, &bytes)
                })
            });
            SystemAnswer::BootJudged {
                disk,
                serial,
                size,
                sha256,
                want,
                signed,
            }
        }
        SystemAsk::CheckBootFile { path, source } => {
            let result = job(shared, &source)
                .ok_or(Reason::NotCarried)
                .and_then(|job| signed::choose(Path::new(path.as_str()), &job));
            SystemAnswer::BootFileChecked { path, result }
        }
        SystemAsk::FindImages { dropped } => {
            let dropped: Vec<PathBuf> = dropped.iter().map(|p| PathBuf::from(p.as_str())).collect();
            SystemAnswer::ImagesFound(shared.finder.answer(&shared.env.downloads, &dropped))
        }
        // The desktop adapter makes the Demo's sticks (06 §5.3): the root routes this ask there.
        SystemAsk::PrepareDemoSticks => SystemAnswer::PrepareDemoSticks(Err(no())),
    };
    (answer, Vec::new())
}

/// Writes the stick, telling the progress as the ask's; the disk's version is read again after.
fn write(
    shared: &Shared,
    tell: &Tell,
    forget: &Sender<Text>,
    id: AskId,
    order: &WriteOrder,
) -> Result<(), Reason> {
    let Some(job) = job(shared, &order.source) else {
        return Err(Reason::NotCarried);
    };
    let done = os::write(order, &job, &mut |stage, done, total| {
        tell.fact(SystemFact::WriteProgress {
            ask: id,
            stage,
            done,
            total,
        });
    });
    // Written or not, the stick is read again: the listing's copy of its version is stale.
    let _ = forget.send(order.disk.clone());
    done
}

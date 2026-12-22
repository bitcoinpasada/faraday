//! An adapter: sticks as folders (the folder `Place` from `faraday-files`), `ToggleStick`,
//! Downloads, opening, the print folder, the camera list (09 §6).

use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use faraday_crypto::sha256;
use faraday_crypto::work::Compute;
use faraday_files::{Place, Wiped, Zeroed};
use faraday_port::bytes::Bytes;
use faraday_port::event::HostFact;
use faraday_port::host::{HostAnswer, HostAsk, Openable};
use faraday_port::order::Order;
use faraday_port::storage::{
    self, Codes, NameRefused, OnTaken, Room, Sha256, StickId, StickInfo, Unrenamed, Written,
    Zeroing,
};
use faraday_port::system::{Reason, SystemAnswer, SystemAsk};
use faraday_port::{Adapters, Answer, Ask, AskId, Effect, Event, Failure, Waker};
use faraday_storage::atomic::{self, io_failure};
use faraday_storage::sync::lock;
use faraday_storage::{Sticks, Storage};
use faraday_strings::EN;
use faraday_text::Text;

mod sheets;

use sheets::{Printing, Viewer};

/// How often Downloads is looked at again.
const RESCAN: Duration = Duration::from_millis(700);
/// The boot stick's folder (Stick 1).
const BOOT: &str = "BOOTSTICK";
/// The first backup stick's folder, Stick 2.
const FIRST: &str = "STICK-2";
/// The one address the Settings About note opens.
const INSTITUTE: &str = "https://nakamotoinstitute.org";

/// The sticks' folders, shared between the adapter (the pills) and the thread that works them.
struct Folders {
    dir: PathBuf,
    /// The folder names of the sticks that are in.
    attached: BTreeSet<String>,
    /// The listing made last, so a vault is not read again while its name and size stand.
    before: Vec<StickInfo>,
}

type Shared = Arc<Mutex<Folders>>;

/// What the host thread does: a file of this computer's, or the print folder.
enum Job {
    Host(HostAsk),
    Print(faraday_port::ask::PrintJob),
}

/// The desktop's adapter: folder sticks and the host.
pub struct Desktop {
    storage: Storage,
    folders: Shared,
    /// Events made on the caller's thread, in the order they are taken.
    ready: VecDeque<Event>,
    jobs: Sender<(AskId, Job)>,
    answers: Receiver<Event>,
    /// Generations whose asks not begun are dropped (`Exit::Reset`).
    reset: Arc<Mutex<BTreeSet<u32>>>,
    /// Downloads is told again at the next look.
    resend: Arc<AtomicBool>,
    /// Where PDFs go.
    print: Arc<Mutex<Printing>>,
    /// The settings file, while the Starter is installed (STARTER §5.2); none otherwise, and
    /// then no setting is kept.
    settings: Option<PathBuf>,
    stop: Arc<AtomicBool>,
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // A print under way ends first: what it wrote goes with the rest.
        lock(&self.print).end();
    }
}

impl Desktop {
    /// The sticks' folder `sticks` (made the first time, with an empty boot stick and Stick 2),
    /// and the Downloads folder (the home folder's `Downloads` when none is given). The boot
    /// stick is in; PDFs go to `faraday-print` in the home folder.
    #[must_use]
    pub fn new(sticks: Text, downloads: Option<Text>, waker: Arc<dyn Waker>) -> Self {
        let dir = PathBuf::from(sticks.as_str());
        // A folder that cannot be made is reported by `PrepareDemoSticks`; the sticks are then
        // simply not there.
        let _ = prepare(&dir);
        let mut attached = BTreeSet::new();
        if dir.join(BOOT).is_dir() {
            attached.insert(BOOT.to_string());
        }
        let folders: Shared = Arc::new(Mutex::new(Folders {
            dir,
            attached,
            before: Vec::new(),
        }));
        let mut storage = Storage::folders(Box::new(FolderSticks(folders.clone())));
        storage.wake_with(waker.clone());
        let downloads =
            downloads.map_or_else(|| home_folder("Downloads"), |d| PathBuf::from(d.as_str()));
        let print = Arc::new(Mutex::new(Printing::Folder(home_folder("faraday-print"))));
        let stop = Arc::new(AtomicBool::new(false));
        let resend = Arc::new(AtomicBool::new(false));
        let reset = Arc::new(Mutex::new(BTreeSet::new()));
        let (events, answers) = mpsc::channel();
        let (jobs, job_rx) = mpsc::channel();
        watch_downloads(
            downloads.clone(),
            events.clone(),
            waker.clone(),
            stop.clone(),
            resend.clone(),
        );
        work_host(
            job_rx,
            events,
            waker,
            Host {
                downloads,
                print: print.clone(),
                reset: reset.clone(),
            },
        );
        Desktop {
            storage,
            folders,
            ready: VecDeque::new(),
            jobs,
            answers,
            reset,
            resend,
            print,
            settings: None,
            stop,
        }
    }

    /// Keeps the app's settings in the file `file` (the Starter's `settings.txt`, STARTER §5.2),
    /// which the root gives only while the Starter is installed. Without it a setting is not
    /// kept and `Ask::Settings` answers `Failure::Unsupported`.
    #[must_use]
    pub fn keep_settings_in(mut self, file: Text) -> Self {
        self.settings = Some(PathBuf::from(file.as_str()));
        self
    }

    /// The memory free for a vault is read by `read` where the storage adapter has no reading of
    /// its own (Windows).
    #[must_use]
    pub fn free_memory_by(mut self, read: fn() -> Option<u32>) -> Self {
        self.storage.free_memory_by(read);
        self
    }

    /// Where PDFs are saved, in place of `faraday-print` in the home folder.
    #[must_use]
    pub fn print_into(self, dir: Text) -> Self {
        *lock(&self.print) = Printing::Folder(PathBuf::from(dir.as_str()));
        self
    }

    /// PDFs are opened in the system's viewer, which prints them, each from a new temporary
    /// folder, in place of being saved in a folder (the Starter's, 02 §4.6). One that holds a
    /// secret is removed when this adapter is dropped, and what an earlier run left of one now.
    #[must_use]
    pub fn print_in_viewer(self) -> Self {
        *lock(&self.print) = Printing::Viewer(Viewer::of_system());
        self
    }

    /// Puts the stick of folder `name` in, or pulls it out; a backup stick's folder is made the
    /// first time. Tells the app the sticks now.
    fn toggle(&mut self, name: &str) {
        if !plain(name) {
            return;
        }
        {
            let mut f = lock(&self.folders);
            if !f.attached.remove(name) {
                if name != BOOT {
                    let _ = fs::create_dir_all(f.dir.join(name));
                }
                f.attached.insert(name.to_string());
            }
        }
        self.tell_sticks();
    }

    /// Has the sticks' thread list the folders again and tell the app of every one.
    fn tell_sticks(&mut self) {
        self.storage.relist();
    }

    fn dropped(&self, id: &AskId) -> bool {
        lock(&self.reset).contains(&id.generation)
    }
}

impl Adapters for Desktop {
    fn carry(&mut self, effect: Effect) {
        match effect {
            Effect::Ask(id, Ask::Host(ask)) => {
                let _ = self.jobs.send((id, Job::Host(ask)));
            }
            Effect::Ask(id, Ask::Print(job)) => {
                let _ = self.jobs.send((id, Job::Print(job)));
            }
            Effect::Ask(id, Ask::System(SystemAsk::PrepareDemoSticks)) => {
                let made = prepare(&lock(&self.folders).dir).map_err(|(path, e)| Reason::File {
                    path: Text::of(&path.display().to_string()),
                    detail: io_failed(e).into_words(),
                });
                self.ready.push_back(Event::Answer(
                    id,
                    Answer::System(SystemAnswer::PrepareDemoSticks(made)),
                ));
            }
            // The app's settings, kept in the settings file while installed; the machine's own
            // settings are never changed.
            Effect::Ask(id, Ask::Settings(text)) => {
                let kept = match &self.settings {
                    Some(file) => keep_settings(file, text.as_str()),
                    None => Err(Failure::Unsupported),
                };
                self.ready
                    .push_back(Event::Answer(id, Answer::Settings(kept)));
            }
            Effect::Order(Order::ToggleStick(StickId(name))) => self.toggle(name.as_str()),
            Effect::Order(Order::Exit(faraday_port::order::Exit::Reset(generation))) => {
                lock(&self.reset).insert(generation);
                // The folder sticks attached stay; the sticks and Downloads are told again.
                self.resend.store(true, Ordering::Relaxed);
                self.tell_sticks();
            }
            effect @ Effect::Ask(_, Ask::Storage(_) | Ask::Keep(_) | Ask::Forget | Ask::Memory) => {
                if let Effect::Ask(id, _) = &effect
                    && self.dropped(id)
                {
                    return;
                }
                self.storage.carry(effect);
            }
            // Not this adapter's: the root routes these elsewhere.
            _ => {}
        }
    }

    fn poll(&mut self) -> Option<Event> {
        if let Some(event) = self.ready.pop_front() {
            return Some(event);
        }
        if let Ok(event) = self.answers.try_recv() {
            return Some(event);
        }
        self.storage.poll()
    }
}

/// Writes the app's settings text as the whole settings file, one line, through the shells' one
/// atomic write, so the file is never left half written. Only the settings lines the app knows are
/// written (`text=standard|large|larger`); anything else is refused unwritten.
fn keep_settings(file: &Path, text: &str) -> Result<(), Failure> {
    let line = text.trim();
    // not wording: the settings file's own lines
    let known = matches!(line, "text=standard" | "text=large" | "text=larger");
    if !known {
        return Err(Failure::Unsupported);
    }
    let Some(dir) = file.parent() else {
        return Err(Failure::Unavailable);
    };
    fs::create_dir_all(dir).map_err(|e| io_failure(&e))?;
    atomic::write_replacing(file, format!("{line}\n").as_bytes()).map_err(|e| io_failure(&e))
}

/// The folders of this computer the host thread works in.
struct Host {
    downloads: PathBuf,
    print: Arc<Mutex<Printing>>,
    reset: Arc<Mutex<BTreeSet<u32>>>,
}

/// Runs the host's asks one at a time, off the caller's thread.
fn work_host(jobs: Receiver<(AskId, Job)>, out: Sender<Event>, waker: Arc<dyn Waker>, host: Host) {
    let spawned = std::thread::Builder::new()
        .name(String::from("host"))
        .spawn(move || {
            for (id, job) in jobs {
                // An ask of a generation that was dropped and not begun is not answered.
                if lock(&host.reset).contains(&id.generation) {
                    continue;
                }
                let answer = match job {
                    Job::Host(HostAsk::Read { path }) => {
                        Answer::Host(HostAnswer::Read(read_host(Path::new(path.as_str()))))
                    }
                    Job::Host(HostAsk::Save { name, bytes }) => Answer::Host(HostAnswer::Saved(
                        save_download(&host.downloads, name.as_str(), bytes.expose()),
                    )),
                    Job::Host(HostAsk::Open(what)) => {
                        Answer::Host(HostAnswer::Opened(open(&host.downloads, &what)))
                    }
                    Job::Print(job) => Answer::Printed(lock(&host.print).print(&job)),
                };
                if out.send(Event::Answer(id, answer)).is_err() {
                    return;
                }
                waker.wake();
            }
        });
    drop(spawned);
}

/// Looks at Downloads every [`RESCAN`] on a thread of its own and tells the app when it changed
/// (the first look at once), or again when asked to.
fn watch_downloads(
    downloads: PathBuf,
    out: Sender<Event>,
    waker: Arc<dyn Waker>,
    stop: Arc<AtomicBool>,
    resend: Arc<AtomicBool>,
) {
    let spawned = std::thread::Builder::new()
        .name(String::from("downloads"))
        .spawn(move || {
            let mut last: Option<Vec<(Text, u64)>> = None;
            while !stop.load(Ordering::Relaxed) {
                let files = host_listing(&downloads);
                if (resend.swap(false, Ordering::Relaxed) || last.as_ref() != Some(&files))
                    && out
                        .send(Event::Host(HostFact::Downloads {
                            dir: Text::of(&downloads.display().to_string()),
                            files: files.clone(),
                        }))
                        .is_err()
                {
                    return;
                }
                if last.as_ref() != Some(&files) {
                    waker.wake();
                }
                last = Some(files);
                // In short steps, so a dropped adapter's thread ends soon.
                for _ in 0..7 {
                    if stop.load(Ordering::Relaxed) || resend.load(Ordering::Relaxed) {
                        break;
                    }
                    std::thread::sleep(RESCAN / 7);
                }
            }
        });
    drop(spawned);
}

/// The person's home folder: `HOME`, and on Windows `USERPROFILE` when `HOME` is not set.
fn home() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty());
    #[cfg(windows)]
    let home = home.or_else(|| std::env::var_os("USERPROFILE").filter(|h| !h.is_empty()));
    home.map(PathBuf::from)
}

/// `name` in the home folder; in the folder the program runs in where there is none.
fn home_folder(name: &str) -> PathBuf {
    home().map_or_else(|| PathBuf::from(name), |h| h.join(name))
}

/// Makes the stick folders the first time: the sticks folder, an empty boot stick and an empty
/// Stick 2. The boot stick starts empty and nothing is ever added to it; nothing in a folder is
/// ever moved, renamed or removed, so a person's sticks stay as they left them across installs.
/// A boot stick folder renamed or removed is not made again (its mark says it was made). Stick 2
/// is made if it is not there.
fn prepare(dir: &Path) -> Result<(), (PathBuf, std::io::Error)> {
    let boot = dir.join(BOOT);
    let first = dir.join(FIRST);
    let made = dir.join(".faraday-sticks");
    if !made.exists() {
        fs::create_dir_all(&boot).map_err(|e| (boot.clone(), e))?;
        fs::write(&made, "BOOTSTICK and STICK-2 made\n").map_err(|e| (made.clone(), e))?;
    }
    fs::create_dir_all(&first).map_err(|e| (first, e))
}

/// Whether `name` is one folder's name: no path, no drive.
fn plain(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':', '\0'])
}

/// The files in a folder of this computer's, newest first, with their sizes: no folders, and
/// none of an operating system's own.
fn host_listing(dir: &Path) -> Vec<(Text, u64)> {
    let Ok(d) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(std::time::SystemTime, Text, u64)> = d
        .flatten()
        .filter_map(|e| {
            let name = Text::of(e.file_name().to_str()?);
            if faraday_files::foreign(name.as_str()) {
                return None;
            }
            // A link is listed as what it points to.
            let m = fs::metadata(e.path()).ok()?;
            m.is_file().then(|| {
                let when = m.modified().unwrap_or(std::time::UNIX_EPOCH);
                (when, name, m.len())
            })
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    files.into_iter().map(|(_, n, s)| (n, s)).collect()
}

/// Reads a file of this computer's that Transfer sends: refused over the limit a file read
/// has, never cut.
fn read_host(path: &Path) -> Result<Bytes, Failure> {
    use std::io::Read;
    let f = fs::File::open(path).map_err(|e| io_failure(&e))?;
    let mut bytes = Vec::new();
    f.take(faraday_files::MAX_READ + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| io_failure(&e))?;
    if bytes.len() as u64 > faraday_files::MAX_READ {
        return Err(Failure::TooLarge);
    }
    Ok(Bytes::new(bytes))
}

/// Saves a file Transfer received into `dir` under `name`, or `name (2)`, `name (3)` and on
/// before its extension when that is taken, up to 999: a new file each time, never over one.
/// Returns its path.
fn save_download(dir: &Path, name: &str, bytes: &[u8]) -> Result<Text, Failure> {
    let name = faraday_files::checked(name).map_err(|_| Failure::Gone)?;
    fs::create_dir_all(dir).map_err(|e| io_failure(&e))?;
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let tmp = atomic::stage(dir, bytes).map_err(|e| io_failure(&e))?;
    let placed = place_new(dir, &tmp, bytes, name, stem, ext);
    // Only the staging name goes: a hard link made the staged file the downloaded one.
    let _ = fs::remove_file(&tmp);
    placed
}

/// Gives the staged file the first free name of `name`, `name (2)` and on, never over a file.
fn place_new(
    dir: &Path,
    tmp: &Path,
    bytes: &[u8],
    name: &str,
    stem: &str,
    ext: &str,
) -> Result<Text, Failure> {
    for n in 1..1000 {
        let candidate = if n == 1 {
            name.to_string()
        } else {
            format!("{stem} ({n}){ext}")
        };
        let path = dir.join(&candidate);
        if path.symlink_metadata().is_ok() {
            continue;
        }
        match fs::hard_link(tmp, &path) {
            Ok(()) => return Ok(Text::of(&path.display().to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            // A folder that cannot link (exFAT, FAT): write the name itself, new or not at all.
            Err(_) => match atomic::write_new(&path, bytes) {
                Ok(()) => return Ok(Text::of(&path.display().to_string())),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(io_failure(&e)),
            },
        }
    }
    Err(Failure::NoRoom)
}

/// Saves a PDF in the print folder, which is made if it is not there: whole under its name, or
/// the file that was there is left.
fn save_pdf(dir: &Path, name: &str, pdf: &[u8]) -> Result<Text, Failure> {
    let name = faraday_files::checked(name).map_err(|_| Failure::Gone)?;
    fs::create_dir_all(dir).map_err(|e| io_failure(&e))?;
    let path = dir.join(name);
    atomic::write_replacing(&path, pdf).map_err(|e| io_failure(&e))?;
    Ok(Text::of(&path.display().to_string()))
}

/// Whether `xdg-open` is on the path, to open a folder with; `explorer.exe` on Windows always.
fn can_open() -> bool {
    #[cfg(windows)]
    {
        true
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("PATH").is_some_and(|paths| {
            std::env::split_paths(&paths).any(|d| d.join("xdg-open").is_file())
        })
    }
}

/// Opens Downloads in this computer's file manager, the one fixed address in its browser, or a
/// file the Starter saved in its viewer.
fn open(downloads: &Path, what: &Openable) -> Result<(), Failure> {
    if !can_open() {
        return Err(Failure::Unavailable);
    }
    match what {
        Openable::Downloads => open_with(downloads.as_os_str()),
        Openable::Institute => open_with(std::ffi::OsStr::new(INSTITUTE)),
        Openable::File(path) => open_with(std::ffi::OsStr::new(path.as_str())),
    }
}

/// Opens a file in the system's default program for it: `Failure::Unsupported` where there is no
/// way to open one.
fn open_file(path: &Path) -> Result<(), Failure> {
    if !can_open() {
        return Err(Failure::Unsupported);
    }
    open_with(path.as_os_str())
}

fn open_with(target: &std::ffi::OsStr) -> Result<(), Failure> {
    #[cfg(windows)]
    let program = {
        // From the system folder, not from the search path, so that no other `explorer.exe`
        // can answer.
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        PathBuf::from(root).join("explorer.exe")
    };
    #[cfg(not(windows))]
    let program = PathBuf::from("xdg-open");
    let mut child = std::process::Command::new(program)
        .arg(target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| io_failure(&e))?;
    // Reaped when it ends, without holding anything up.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// The port's failure for what a folder's `Place` refused with: its kind, as it was made.
fn failure(why: &faraday_files::Failed) -> Failure {
    faraday_storage::failure_of(why.kind())
}

/// The sticks as folders: the work of the sticks' thread.
struct FolderSticks(Shared);

impl FolderSticks {
    /// The folder of an attached stick.
    fn place(&self, stick: &StickId) -> Result<FolderPlace, Failure> {
        let name = stick.0.as_str();
        let f = lock(&self.0);
        if !plain(name) || !f.attached.contains(name) {
            return Err(Failure::Gone);
        }
        let path = f.dir.join(name);
        path.is_dir()
            .then_some(FolderPlace(path))
            .ok_or(Failure::Gone)
    }
}

fn hashes(of: &[Sha256]) -> Vec<[u8; 32]> {
    of.iter().map(|h| h.0).collect()
}

impl Sticks for FolderSticks {
    fn list(&mut self, c: &Compute) -> Vec<StickInfo> {
        let mut f = lock(&self.0);
        let mut out = Vec::new();
        for name in f.attached.iter() {
            // A folder renamed or removed is a stick pulled.
            let path = f.dir.join(name);
            if !path.is_dir() {
                continue;
            }
            let mut place = FolderPlace(path);
            let files = faraday_files::listing(&mut place);
            let id = StickId(Text::of(name));
            let vaults = match f.before.iter().find(|s| s.id == id && s.files == files) {
                Some(s) => s.vaults.clone(),
                None => faraday_files::vault_names(c, &mut place, &files),
            };
            out.push(StickInfo {
                id,
                label: Text::of(name),
                boot: name == BOOT,
                serial: None,
                files,
                vaults,
                make: storage::StickMake::default(),
            });
        }
        f.before.clone_from(&out);
        out
    }

    fn read(&mut self, ask: storage::Read) -> Result<Bytes, Failure> {
        let mut place = self.place(&ask.stick)?;
        faraday_files::read_whole(&mut place, ask.name.as_str())
            .map(Bytes::new)
            .map_err(|e| failure(&e))
    }

    fn read_codes(&mut self, c: &Compute, ask: storage::ReadCodes) -> Result<Codes, Failure> {
        let mut place = self.place(&ask.stick)?;
        let (picture, codes) = faraday_files::read_qr_png(c, &mut place, ask.name.as_str())
            .map_err(|e| failure(&e))?;
        Ok(Codes {
            picture: Bytes::new(picture.to_vec()),
            codes: codes.iter().map(|c| Bytes::new(c.clone())).collect(),
        })
    }

    fn write(&mut self, c: &Compute, ask: storage::Write) -> Result<Written, Failure> {
        let mut place = self.place(&ask.stick)?;
        let on_taken = match ask.on_taken {
            OnTaken::Ask => faraday_files::OnTaken::Ask,
            OnTaken::Beside => faraday_files::OnTaken::Beside,
            OnTaken::Over(h) => faraday_files::OnTaken::Over(h.0),
        };
        match faraday_files::write_file(
            c,
            &mut place,
            ask.name.as_str(),
            ask.bytes.expose(),
            &hashes(&ask.copies),
            ask.replace,
            ask.renamed,
            on_taken,
        ) {
            Ok(wrote_as) => Ok(Written::Wrote { wrote_as }),
            Err(faraday_files::WriteRefused::NameTaken {
                on_stick,
                sha: Some(sha),
            }) => Ok(Written::NameTaken {
                on_stick,
                sha: Sha256(sha),
            }),
            // The file in the way is over the read limit or cannot be read: no hash to name.
            Err(faraday_files::WriteRefused::NameTaken { sha: None, .. }) => Err(Failure::TooLarge),
            Err(faraday_files::WriteRefused::Failed(why)) => Err(failure(&why)),
        }
    }

    fn wipe(&mut self, ask: storage::Wipe) -> Result<storage::Wiped, Failure> {
        let mut place = self.place(&ask.stick)?;
        match faraday_files::wipe(&mut place, ask.name.as_str()).map_err(|e| failure(&e))? {
            Wiped::Zeroed => Ok(storage::Wiped::Zeroed),
            Wiped::NameOnly => Ok(storage::Wiped::NameOnly),
        }
    }

    fn space(&mut self, ask: storage::Space) -> Result<Room, Failure> {
        let (free, size) = self.place(&ask.stick)?.space().map_err(|e| failure(&e))?;
        Ok(Room { free, size })
    }

    fn zero_free(&mut self, ask: storage::ZeroFree) -> Result<Zeroing, Failure> {
        let z = self
            .place(&ask.stick)?
            .zero_free(ask.from)
            .map_err(|e| failure(&e))?;
        Ok(Zeroing {
            next: z.next,
            total: z.total,
            done: z.done,
        })
    }

    fn make_empty(&mut self, ask: storage::MakeEmpty) -> Result<(), Failure> {
        self.place(&ask.stick)?
            .make_empty()
            .map_err(|e| failure(&e))
    }

    fn rename(&mut self, c: &Compute, ask: storage::Rename) -> Result<(), Unrenamed> {
        let mut place = self.place(&ask.stick).map_err(Unrenamed::Failed)?;
        let vaults: Vec<Vec<[u8; 32]>> = ask.vaults.iter().map(|v| hashes(v)).collect();
        faraday_files::rename(c, &mut place, ask.from.as_str(), ask.to.as_str(), &vaults).map_err(
            |e| match e {
                faraday_files::Unrenamed::Taken => Unrenamed::Taken,
                faraday_files::Unrenamed::SameVault => Unrenamed::SameVault,
                faraday_files::Unrenamed::Failed(why) => Unrenamed::Failed(failure(&why)),
            },
        )
    }

    // A folder has no volume label.
    fn name(&mut self, _ask: storage::Name) -> Result<(), NameRefused> {
        Err(NameRefused::Failed(Failure::Unsupported))
    }

    fn hash(&mut self, ask: storage::Hash) -> Result<Sha256, Failure> {
        let bytes = self.read(storage::Read {
            stick: ask.stick,
            name: ask.name,
        })?;
        Ok(Sha256(sha256(bytes.expose())))
    }

    fn has(&self, stick: &StickId) -> bool {
        lock(&self.0).attached.contains(stick.0.as_str())
    }
}

/// Why the computer refused a folder's file, as a failure of its kind with the strings file's
/// words: the operating system's own message is not shown.
fn io_failed(e: std::io::Error) -> faraday_files::Failed {
    use faraday_files::{Failed, Kind};
    use std::io::ErrorKind as K;
    let (kind, s) = match e.kind() {
        K::NotFound => (Kind::Gone, EN.fat_not_found),
        K::AlreadyExists => (Kind::Gone, EN.fat_exists),
        K::StorageFull => (Kind::NoRoom, EN.fat_full),
        K::PermissionDenied => (Kind::ReadOnly, EN.files_denied),
        K::ReadOnlyFilesystem => (Kind::ReadOnly, EN.files_read_only),
        _ => (Kind::Gone, EN.fat_io),
    };
    Failed::new(kind, Text::of(s))
}

/// A file over what a read takes: too large, in the words that say how much.
fn too_large(max: u64) -> faraday_files::Failed {
    faraday_files::Failed::new(
        faraday_files::Kind::TooLarge,
        Text::fill(EN.files_larger_than, &[&Text::num(max / 1024 / 1024)]),
    )
}

/// A folder standing for a stick: `Place` over `std::fs`.
pub struct FolderPlace(pub PathBuf);

impl Place for FolderPlace {
    fn files(&mut self) -> Result<Vec<(Text, u64)>, faraday_files::Failed> {
        Ok(fs::read_dir(&self.0)
            .map_err(io_failed)?
            .filter_map(Result::ok)
            .filter_map(|e| {
                let meta = e.metadata().ok()?;
                meta.is_file()
                    .then(|| (Text::of(&e.file_name().to_string_lossy()), meta.len()))
            })
            .collect())
    }

    fn read(&mut self, name: &str, max: u64) -> Result<Vec<u8>, faraday_files::Failed> {
        let path = self.0.join(name);
        let meta = fs::metadata(&path).map_err(io_failed)?;
        if meta.len() > max {
            return Err(too_large(max));
        }
        fs::read(&path).map_err(io_failed)
    }

    fn head(&mut self, name: &str, n: usize, max: u64) -> Result<Vec<u8>, faraday_files::Failed> {
        use std::io::Read;
        let path = self.0.join(name);
        let meta = fs::metadata(&path).map_err(io_failed)?;
        if meta.len() > max {
            return Err(too_large(max));
        }
        let mut out = Vec::new();
        fs::File::open(&path)
            .map_err(io_failed)?
            .take(n as u64)
            .read_to_end(&mut out)
            .map_err(io_failed)?;
        Ok(out)
    }

    fn read_part(
        &mut self,
        name: &str,
        from: u64,
        len: usize,
        max: u64,
    ) -> Result<(u64, Vec<u8>), faraday_files::Failed> {
        use std::io::{Read, Seek, SeekFrom};
        let path = self.0.join(name);
        let meta = fs::metadata(&path).map_err(io_failed)?;
        if meta.len() > max {
            return Err(too_large(max));
        }
        let mut file = fs::File::open(&path).map_err(io_failed)?;
        file.seek(SeekFrom::Start(from.min(meta.len())))
            .map_err(io_failed)?;
        let mut out = Vec::new();
        out.try_reserve_exact(len.min(meta.len() as usize))
            .map_err(|_| faraday_files::Failed::from(Text::of(EN.fat_io)))?;
        file.take(len as u64)
            .read_to_end(&mut out)
            .map_err(io_failed)?;
        Ok((meta.len(), out))
    }

    fn create(&mut self, name: &str, bytes: &[u8]) -> Result<(), faraday_files::Failed> {
        atomic::write_new(&self.0.join(name), bytes).map_err(io_failed)
    }

    fn remove(&mut self, name: &str) -> Result<(), faraday_files::Failed> {
        fs::remove_file(self.0.join(name)).map_err(io_failed)
    }

    fn wipe(&mut self, name: &str) -> Result<Wiped, faraday_files::Failed> {
        use std::io::{Read, Seek, SeekFrom};
        let path = self.0.join(name);
        let mut f = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(io_failed)?;
        let len = f.metadata().map_err(io_failed)?.len();
        let zeros = [0u8; 64 * 1024];
        let mut left = len;
        while left > 0 {
            let n = left.min(zeros.len() as u64) as usize;
            f.write_all(&zeros[..n]).map_err(io_failed)?;
            left = left.saturating_sub(n as u64);
        }
        f.sync_all().map_err(io_failed)?;
        f.seek(SeekFrom::Start(0)).map_err(io_failed)?;
        let mut back = [0u8; 64 * 1024];
        loop {
            let n = f.read(&mut back).map_err(io_failed)?;
            if n == 0 {
                break;
            }
            if back[..n].iter().any(|&b| b != 0) {
                return Err(Text::of(EN.fat_fault_unwritten).into());
            }
        }
        drop(f);
        fs::remove_file(path).map_err(io_failed)?;
        Ok(Wiped::Zeroed)
    }

    // A folder standing for a stick has no free space of its own to
    // write over: the computer's disk holds it.
    fn space(&mut self) -> Result<(u64, u64), faraday_files::Failed> {
        Ok((0, 0))
    }

    fn zero_free(&mut self, _from: u32) -> Result<Zeroed, faraday_files::Failed> {
        Ok(Zeroed {
            next: 2,
            total: 0,
            done: true,
        })
    }

    fn make_empty(&mut self) -> Result<(), faraday_files::Failed> {
        for (name, _) in self.files()? {
            self.wipe(&name)?;
        }
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), faraday_files::Failed> {
        if self.0.join(to).exists() {
            return Err(Text::fill(EN.files_already_there, &[to]).into());
        }
        fs::rename(self.0.join(from), self.0.join(to)).map_err(io_failed)
    }
}

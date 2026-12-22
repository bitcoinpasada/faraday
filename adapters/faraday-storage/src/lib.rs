//! An adapter: Ask::Storage, Keep, Forget, Memory, Host, Print; the disk-process client
//! (09 §6; 02 §8).
//!
//! What this carries as far as the device's path goes: the sticks through the disk process
//! (`Ask::Storage`), the carry across a lock in the RAM directory (`Keep`, `Forget`,
//! `Start::carried`) and the memory read (`Memory`). `Host` and `Print` are the desktops' and
//! answer `Unsupported`.

pub mod atomic;
mod disk;
mod keep;
mod memory;
mod serve;
pub mod sync;
pub mod sysfs;
mod worker;

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;

use faraday_crypto::work::Compute;
use faraday_port::bytes::Bytes;
use faraday_port::storage::{
    self, Carry, Codes, NameRefused, Room, Sha256, StickId, Unrenamed, Wiped, Written, Zeroing,
};
use faraday_port::{Adapters, Answer, Ask, AskId, Effect, Event, Failure, Waker};
use faraday_text::Text;

pub use disk::failure_of;
pub use serve::unsupported;

use crate::keep::Keeping;
use crate::worker::Worker;

/// The storage adapter: folders as sticks, or the disk process.
pub struct Storage {
    keeping: Keeping,
    worker: Worker,
    /// The memory free now, in MiB, where the system this runs on has no reading here.
    free_memory: fn() -> Option<u32>,
    /// Answers made on the caller's thread, and the worker's, in the order they are taken.
    ready: VecDeque<Event>,
}

impl Storage {
    /// The device: the disk process over its FIFO, with a RAM directory.
    ///
    /// `fifo` is the directory of the disk process's two pipes, `requests` and `responses`;
    /// `ram_dir` is where the carry waits between processes.
    pub fn disk_process(fifo: Text, ram_dir: Text) -> Result<Self, Failure> {
        let dir: &Path = Path::new(fifo.as_str());
        let sticks = disk::DiskSticks::open(&dir.join("requests"), &dir.join("responses"))?;
        Ok(Self::over(Box::new(sticks), Keeping::dir(ram_dir.as_str())))
    }

    /// The desktops: sticks as given by `sticks`.
    #[must_use]
    pub fn folders(sticks: Box<dyn Sticks>) -> Self {
        Self::over(sticks, Keeping::memory())
    }

    fn over(sticks: Box<dyn Sticks>, keeping: Keeping) -> Self {
        Self::with_worker(Worker::start(sticks), keeping)
    }

    fn with_worker(worker: Worker, keeping: Keeping) -> Self {
        Storage {
            keeping,
            worker,
            free_memory: || None,
            ready: VecDeque::new(),
        }
    }

    /// The free memory is read by `read` where this crate has no reading (Windows, whose call
    /// needs `unsafe`, which this crate denies).
    pub fn free_memory_by(&mut self, read: fn() -> Option<u32>) {
        self.free_memory = read;
    }

    /// Lets the worker's thread wake the root's loop when it has an answer.
    pub fn wake_with(&mut self, waker: Arc<dyn Waker>) {
        self.worker.wake_with(waker);
    }

    /// Whether the app is clean (`Order::Clean`): only a clean app has a stick the grant has not
    /// handed out yet kept from it, for the grant hands it over within a moment; one that is not
    /// clean is told of every stick at once, to lock first.
    pub fn clean(&self, on: bool) {
        self.worker.clean(on);
    }

    /// Has the sticks' thread look at the sticks now and tell the app of every one again, as
    /// when a new session starts.
    pub fn relist(&self) {
        self.worker.relist();
    }

    /// What the previous process kept for this one (02 §4.2): moved out once, the files read
    /// and removed, so the adapter keeps no copy after handing it over.
    pub fn take_carried(&mut self) -> Option<Carry> {
        self.keeping.take()
    }
}

/// Where the sticks' files are.
pub trait Sticks: Send {
    /// Every stick present now.
    fn list(&mut self, c: &Compute) -> Vec<storage::StickInfo>;
    /// The sticks the last listing found unusable: the id, and whether the reason is that the
    /// stick is read-only (else it is not FAT).
    fn problems(&mut self) -> Vec<(StickId, bool)> {
        Vec::new()
    }
    /// The sticks the last listing found in but not handed out yet, by id: nothing on them can
    /// be read until the grant hands them over, so they are listed with no files.
    fn waiting(&mut self) -> Vec<StickId> {
        Vec::new()
    }
    /// Reads a file.
    fn read(&mut self, ask: storage::Read) -> Result<Bytes, Failure>;
    /// Reads the codes in a picture on the stick.
    fn read_codes(&mut self, c: &Compute, ask: storage::ReadCodes) -> Result<Codes, Failure>;
    /// Writes a file.
    fn write(&mut self, c: &Compute, ask: storage::Write) -> Result<Written, Failure>;
    /// Wipes a file.
    fn wipe(&mut self, ask: storage::Wipe) -> Result<Wiped, Failure>;
    /// Asks a stick's free space.
    fn space(&mut self, ask: storage::Space) -> Result<Room, Failure>;
    /// Zeroes a stick's free space.
    fn zero_free(&mut self, ask: storage::ZeroFree) -> Result<Zeroing, Failure>;
    /// Makes a stick's files empty.
    fn make_empty(&mut self, ask: storage::MakeEmpty) -> Result<(), Failure>;
    /// Renames a file.
    fn rename(&mut self, c: &Compute, ask: storage::Rename) -> Result<(), Unrenamed>;
    /// Names a stick.
    fn name(&mut self, ask: storage::Name) -> Result<(), NameRefused>;
    /// Hashes a file on the stick.
    fn hash(&mut self, ask: storage::Hash) -> Result<Sha256, Failure>;
    /// The stick a folder stands for, by id.
    fn has(&self, stick: &StickId) -> bool;
}

impl Adapters for Storage {
    fn carry(&mut self, effect: Effect) {
        let Effect::Ask(id, ask) = effect else {
            return;
        };
        match ask {
            Ask::Storage(ask) => self.worker.send(id, ask),
            Ask::Keep(carry) => {
                let answer = self.keeping.keep(carry);
                self.answer(id, Answer::Kept(answer));
            }
            Ask::Forget => {
                self.keeping.forget();
                self.answer(id, Answer::Forgotten(Ok(())));
            }
            Ask::Memory => self.answer(
                id,
                Answer::Memory(memory::available_mib().or_else(self.free_memory)),
            ),
            Ask::Host(ask) => self.answer(id, Answer::Host(serve::host_unsupported(&ask))),
            Ask::Print(_) => self.answer(id, Answer::Printed(Err(Failure::Unsupported))),
            // Not this adapter's: the root routes these elsewhere.
            Ask::Camera(_) | Ask::Clipboard | Ask::Entropy | Ask::Settings(_) | Ask::System(_) => {}
        }
    }

    fn poll(&mut self) -> Option<Event> {
        if let Some(event) = self.ready.pop_front() {
            return Some(event);
        }
        self.worker.poll()
    }
}

impl Storage {
    fn answer(&mut self, id: AskId, answer: Answer) {
        self.ready.push_back(Event::Answer(id, answer));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use faraday_crypto::Secret;
    use faraday_port::event;
    use faraday_port::storage::{StickInfo, StickMake};

    use super::*;

    fn no<T>() -> Result<T, Failure> {
        Err(Failure::Unsupported)
    }

    /// The boot stick, which the grant hands out at look `hand_at`: before it, the stick is in and
    /// holds nothing readable.
    struct Late {
        looks: Arc<AtomicUsize>,
        hand_at: usize,
    }

    impl Late {
        fn handed(&self) -> bool {
            self.looks.load(Ordering::SeqCst) >= self.hand_at
        }
    }

    impl Sticks for Late {
        fn list(&mut self, _: &Compute) -> Vec<StickInfo> {
            self.looks.fetch_add(1, Ordering::SeqCst);
            vec![StickInfo {
                id: StickId(Text::of("boot")),
                label: Text::of("BOOT"),
                boot: true,
                serial: None,
                files: if self.handed() {
                    vec![(Text::of("a.txt"), 3)]
                } else {
                    Vec::new()
                },
                vaults: Vec::new(),
                make: StickMake::default(),
            }]
        }
        fn waiting(&mut self) -> Vec<StickId> {
            if self.handed() {
                Vec::new()
            } else {
                vec![StickId(Text::of("boot"))]
            }
        }
        fn read(&mut self, _: storage::Read) -> Result<Bytes, Failure> {
            no()
        }
        fn read_codes(&mut self, _: &Compute, _: storage::ReadCodes) -> Result<Codes, Failure> {
            no()
        }
        fn write(&mut self, _: &Compute, _: storage::Write) -> Result<Written, Failure> {
            no()
        }
        fn wipe(&mut self, _: storage::Wipe) -> Result<Wiped, Failure> {
            no()
        }
        fn space(&mut self, _: storage::Space) -> Result<Room, Failure> {
            no()
        }
        fn zero_free(&mut self, _: storage::ZeroFree) -> Result<Zeroing, Failure> {
            no()
        }
        fn make_empty(&mut self, _: storage::MakeEmpty) -> Result<(), Failure> {
            no()
        }
        fn rename(&mut self, _: &Compute, _: storage::Rename) -> Result<(), Unrenamed> {
            Err(Unrenamed::Failed(Failure::Unsupported))
        }
        fn name(&mut self, _: storage::Name) -> Result<(), NameRefused> {
            Err(NameRefused::Failed(Failure::Unsupported))
        }
        fn hash(&mut self, _: storage::Hash) -> Result<Sha256, Failure> {
            no()
        }
        fn has(&self, stick: &StickId) -> bool {
            stick.0.as_str() == "boot"
        }
    }

    /// The listings the app is told of, up to the first that `last` accepts.
    fn told(storage: &mut Storage, last: fn(&[StickInfo]) -> bool) -> Vec<Vec<StickInfo>> {
        let mut all = Vec::new();
        for _ in 0..1000 {
            while let Some(event) = storage.poll() {
                if let Event::Sticks(event::SticksFact::Listed(list)) = event {
                    let done = last(&list);
                    all.push(list);
                    if done {
                        return all;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        all
    }

    fn holds_files(list: &[StickInfo]) -> bool {
        list.iter().any(|s| !s.files.is_empty())
    }

    fn a_stick(list: &[StickInfo]) -> bool {
        !list.is_empty()
    }

    fn late(hand_at: usize, hide: Duration, looks: &Arc<AtomicUsize>) -> Storage {
        let stick = Late {
            looks: Arc::clone(looks),
            hand_at,
        };
        let worker = Worker::start_with(Box::new(stick), hide, Duration::from_millis(10));
        Storage::with_worker(worker, Keeping::memory())
    }

    /// Invariant: a stick the grant has not handed out yet is not told to a clean app; the app's first listing of it already holds its files.
    /// Regression: the stick was listed as it came, with nothing on it, so the app's first look at the boot stick saw an empty one and took it for a stick put in (main 9e202fcff).
    /// Owner: adapter
    #[test]
    fn a_stick_not_handed_out_yet_is_kept_from_a_clean_app_until_it_is() {
        let mut s = late(4, Duration::from_secs(30), &Arc::default());
        let listings = told(&mut s, holds_files);
        assert!(
            listings.iter().all(|l| l.is_empty() || holds_files(l)),
            "an empty stick was told to the app: {listings:?}"
        );
        assert!(
            listings.last().is_some_and(|l| holds_files(l)),
            "the stick was never told once handed out"
        );
    }

    /// Invariant: a stick not handed out yet is told at once to an app that is not clean, and to a clean one once the time it is kept for has passed.
    /// Regression: a stick put in while a secret is held went unseen, so the lock that must come first did not.
    /// Owner: adapter
    #[test]
    fn a_stick_not_handed_out_yet_is_told_to_an_app_that_is_not_clean() {
        // Never handed out, so no number of looks before `clean` is heard changes the answer.
        let mut s = late(usize::MAX, Duration::from_secs(30), &Arc::default());
        s.clean(false);
        let listings = told(&mut s, a_stick);
        assert!(
            listings.last().is_some_and(|l| a_stick(l)),
            "an app that is not clean was not told of the stick: {listings:?}"
        );
        let mut s = late(usize::MAX, Duration::ZERO, &Arc::default());
        let listings = told(&mut s, a_stick);
        assert!(
            listings.first().is_some_and(|l| a_stick(l)),
            "the stick stayed hidden past its time: {listings:?}"
        );
    }

    /// Invariant: a listing that has not changed is told once, and a relist tells it again, as a new session needs.
    /// Regression: a session built again after a lock is never told of the sticks that are in, or every look is told and the app is woken for nothing.
    /// Owner: adapter
    #[test]
    fn an_unchanged_listing_is_told_once_and_again_on_a_relist() {
        let looks = Arc::default();
        let mut s = late(0, Duration::ZERO, &looks);
        while looks.load(Ordering::SeqCst) < 5 {
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut listings = 0;
        while let Some(event) = s.poll() {
            listings += usize::from(matches!(event, Event::Sticks(_)));
        }
        assert_eq!(listings, 1);
        s.relist();
        assert_eq!(told(&mut s, a_stick).len(), 1);
    }

    fn carry(names: &[&str]) -> Carry {
        Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: names
                .iter()
                .map(|n| (Text::of(n), Secret::new(n.as_bytes().to_vec())))
                .collect(),
        }
    }

    /// Invariant: a carry kept in the RAM directory goes through a file each, is read back once and leaves no file.
    /// Regression: carried files left in the RAM directory after the next process took them, or a bad name written.
    /// Owner: adapter
    #[test]
    fn the_ram_directory_hands_the_carry_over_and_is_left_empty() {
        // Over a tenth of a second: each file is made durable.
        let dir = std::env::temp_dir().join(format!("faraday-keep-{}", std::process::id()));
        let mut keeping = keep::Keeping::dir(dir.to_str().unwrap_or_default());
        assert!(keeping.keep(carry(&["gate", "flow"])).is_ok());
        assert!(dir.join("kept").join("gate").is_file());
        let got = keeping.take().expect("a carry");
        assert_eq!(got.kept.len(), 2);
        assert!(!dir.join("kept").join("gate").exists());
        assert!(keeping.take().is_none());
        // A name that cannot be a file fails the keep and the carry comes back, nothing left behind.
        let bad = keeping.keep(carry(&["fine", "../escape"]));
        let Err((why, back)) = bad else {
            panic!("a bad name is refused");
        };
        assert_eq!(why, Failure::Adapter);
        assert_eq!(back.kept.len(), 2);
        assert!(!dir.join("kept").join("fine").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}

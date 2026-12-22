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
    use faraday_crypto::Secret;
    use faraday_port::ask::Request;
    use faraday_port::event;
    use faraday_port::storage::{StickInfo, StickMake};

    use super::*;

    /// A stick that holds one file.
    struct One;

    fn no<T>() -> Result<T, Failure> {
        Err(Failure::Unsupported)
    }

    impl Sticks for One {
        fn list(&mut self, _: &Compute) -> Vec<StickInfo> {
            vec![StickInfo {
                id: StickId(Text::of("one")),
                label: Text::of("ONE"),
                boot: false,
                serial: None,
                files: vec![(Text::of("a.txt"), 3)],
                vaults: Vec::new(),
                make: StickMake::default(),
            }]
        }
        fn read(&mut self, ask: storage::Read) -> Result<Bytes, Failure> {
            if ask.name.as_str() == "a.txt" {
                Ok(Secret::new(b"abc".to_vec()))
            } else {
                Err(Failure::Gone)
            }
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
            stick.0.as_str() == "one"
        }
    }

    fn id(n: u32) -> AskId {
        AskId { generation: 0, n }
    }

    fn next(storage: &mut Storage, want: AskId) -> Answer {
        for _ in 0..400 {
            while let Some(event) = storage.poll() {
                if let Event::Answer(got, answer) = event
                    && got == want
                {
                    return answer;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("no answer");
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

    /// Invariant: a read of a stick's file is answered to the ask that made it, in the read's own variant.
    /// Regression: an answer that reaches another ask, or one in a variant the request does not take.
    /// Owner: adapter
    #[test]
    fn an_answer_reaches_the_ask_that_made_it() {
        let mut s = Storage::folders(Box::new(One));
        let read = |name: &str| {
            Ask::Storage(storage::StorageAsk::Read {
                stick: StickId(Text::of("one")),
                name: Text::of(name),
            })
        };
        s.carry(Effect::Ask(id(1), read("a.txt")));
        s.carry(Effect::Ask(id(2), read("missing")));
        // The asks are answered in the order given (P19), each to its own id.
        let first = next(&mut s, id(1));
        let second = next(&mut s, id(2));
        assert!(matches!(
            <storage::Read as Request>::take(first),
            Ok(Ok(bytes)) if bytes.expose() == b"abc"
        ));
        assert!(matches!(
            <storage::Read as Request>::take(second),
            Ok(Err(Failure::Gone))
        ));
    }

    /// Invariant: the sticks present are told to the app as a listing, once, and again when they change.
    /// Regression: an app that never learns which sticks are plugged in.
    /// Owner: adapter
    #[test]
    fn the_sticks_present_are_listed() {
        let mut s = Storage::folders(Box::new(One));
        for _ in 0..400 {
            if let Some(Event::Sticks(event::SticksFact::Listed(list))) = s.poll() {
                assert_eq!(list.len(), 1);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("no listing");
    }

    /// A stick that the grant hands out at its fourth look: before it, the stick is in and holds
    /// nothing readable.
    struct Late {
        looks: usize,
    }

    impl Late {
        fn handed(&self) -> bool {
            self.looks > 3
        }
    }

    impl Sticks for Late {
        fn list(&mut self, _: &Compute) -> Vec<StickInfo> {
            self.looks += 1;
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

    /// Every listing the app is told of, until the stick holds its file or `tries` run out.
    fn told(storage: &mut Storage, tries: usize) -> Vec<Vec<StickInfo>> {
        let mut all = Vec::new();
        for _ in 0..tries {
            while let Some(event) = storage.poll() {
                if let Event::Sticks(event::SticksFact::Listed(list)) = event {
                    let done = list.iter().any(|s| !s.files.is_empty());
                    all.push(list);
                    if done {
                        return all;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        all
    }

    fn late(hide: std::time::Duration) -> Storage {
        let worker = Worker::start_with(
            Box::new(Late { looks: 0 }),
            hide,
            std::time::Duration::from_millis(10),
        );
        Storage::with_worker(worker, Keeping::memory())
    }

    /// Invariant: a stick the grant has not handed out yet is not told to a clean app; the app's first listing of it already holds its files.
    /// Regression: the stick was listed as it came, with nothing on it, so the app's first look at the boot stick saw an empty one and took it for a stick put in (main 9e202fcff).
    /// Owner: adapter
    #[test]
    fn a_stick_not_handed_out_yet_is_kept_from_a_clean_app_until_it_is() {
        let mut s = late(std::time::Duration::from_secs(30));
        let listings = told(&mut s, 1000);
        assert!(
            listings
                .iter()
                .all(|l| l.is_empty() || l.iter().all(|s| !s.files.is_empty())),
            "an empty stick was told to the app: {listings:?}"
        );
        assert!(
            listings
                .last()
                .is_some_and(|l| l.iter().any(|s| !s.files.is_empty())),
            "the stick was never told once handed out"
        );
    }

    /// Invariant: a stick not handed out yet is told at once to an app that is not clean, and to a clean one once the time it is kept for has passed.
    /// Regression: a stick put in while a secret is held went unseen, so the lock that must come first did not.
    /// Owner: adapter
    #[test]
    fn a_stick_not_handed_out_yet_is_told_to_an_app_that_is_not_clean() {
        let mut s = late(std::time::Duration::from_secs(30));
        s.clean(false);
        let listings = told(&mut s, 1000);
        assert!(
            listings
                .iter()
                .any(|l| l.iter().any(|s| s.files.is_empty())),
            "an app that is not clean was not told of the stick: {listings:?}"
        );
        let mut s = late(std::time::Duration::from_millis(0));
        let listings = told(&mut s, 1000);
        assert!(
            listings
                .first()
                .is_some_and(|l| l.iter().any(|s| s.files.is_empty())),
            "the stick stayed hidden past its time: {listings:?}"
        );
    }

    /// Invariant: a keep is answered `Kept`, and what it kept is handed over once, whole and in its own order.
    /// Regression: a carry that is lost across a lock, handed over twice, or kept as a copy beside the hand-over.
    /// Owner: adapter
    #[test]
    fn a_kept_carry_is_handed_over_once() {
        let mut s = Storage::folders(Box::new(One));
        s.carry(Effect::Ask(id(3), Ask::Keep(carry(&["b", "a"]))));
        let answer = next(&mut s, id(3));
        assert!(matches!(
            <faraday_port::ask::Keep as Request>::take(answer),
            Ok(Ok(()))
        ));
        let carried = s.take_carried().expect("a carry");
        let names: Vec<&str> = carried.kept.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["b", "a"]);
        assert!(s.take_carried().is_none());
    }

    /// Invariant: a carry kept in the RAM directory goes through a file each, is read back once and leaves no file.
    /// Regression: carried files left in the RAM directory after the next process took them, or a bad name written.
    /// Owner: adapter
    #[test]
    fn the_ram_directory_hands_the_carry_over_and_is_left_empty() {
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

    /// Invariant: forgetting removes every carried file and is answered `Forgotten`.
    /// Regression: a carry that outlives the app's end.
    /// Owner: adapter
    #[test]
    fn forgetting_empties_the_carry() {
        let mut s = Storage::folders(Box::new(One));
        s.carry(Effect::Ask(id(4), Ask::Keep(carry(&["x"]))));
        let _ = next(&mut s, id(4));
        s.carry(Effect::Ask(id(5), Ask::Forget));
        let answer = next(&mut s, id(5));
        assert!(matches!(
            <faraday_port::ask::Forget as Request>::take(answer),
            Ok(Ok(()))
        ));
        assert!(s.take_carried().is_none());
    }
}

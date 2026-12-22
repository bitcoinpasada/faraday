//! One device over its locks: the process that runs, the sticks beside it and what a lock carries.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_keys::job::StretchJob;
use faraday_port::bytes::Bytes;
use faraday_port::event::Input;
use faraday_port::storage::{Carry, StickId};
use faraday_port::{Adapters, Waker};
use faraday_runtime::{Addr, Phase, Runtime, Workers};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_wallets_area::Msg as AreaMsg;

use crate::look::Look;
use crate::read;
use crate::root::{self, Do, Model, Msg};

struct NoWake;

impl Waker for NoWake {
    fn wake(&self) {}
}

/// The files of a stick, by name.
pub type Stick = BTreeMap<String, Vec<u8>>;

/// A device, its sticks and its files.
pub struct Machine {
    runtime: Runtime<Model>,
    fixtures: Fixtures,
    /// Each stick's name and files, as they are now.
    pub sticks: Vec<(String, Stick)>,
    /// The folder the sticks are read from at a start.
    dir: PathBuf,
    /// How many times random bytes were given.
    draws: u64,
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Machine {
    /// A device started with `files` in its Outbox and the empty sticks `sticks`, none put in.
    pub fn start(files: &[(&str, Vec<u8>)], sticks: &[&str]) -> Machine {
        use std::sync::atomic::{AtomicU32, Ordering};
        static MADE: AtomicU32 = AtomicU32::new(0);
        let n = MADE.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("backup-model-{}-{n}", std::process::id()));
        let outbox = files
            .iter()
            .map(|(name, b)| (Text::of(name), Bytes::new(b.clone())));
        let carry = Carry {
            inbox: Vec::new(),
            outbox: outbox.collect(),
            kept: Vec::new(),
        };
        let sticks: Vec<_> = sticks
            .iter()
            .map(|s| ((*s).to_string(), Stick::new()))
            .collect();
        let (runtime, fixtures) = process(&dir, &sticks, carry);
        let mut machine = Machine {
            runtime,
            fixtures,
            sticks,
            dir,
            draws: 0,
        };
        machine.begin();
        machine
    }

    /// The process begun by [`process`] settles, every stick out.
    fn begin(&mut self) {
        self.settle();
        for (name, _) in &self.sticks {
            let out = Scripted::Stick(StickId(Text::of(name)), false);
            self.fixtures.input(&[out]);
        }
        self.settle();
    }

    /// Every event and answer that waits, until nothing moves.
    pub fn settle(&mut self) {
        for _ in 0..10_000 {
            let mut moved = false;
            while let Some(event) = self.fixtures.poll() {
                moved = true;
                for effect in self.runtime.event(event) {
                    self.fixtures.carry(effect);
                }
            }
            for effect in self.runtime.woken() {
                moved = true;
                self.fixtures.carry(effect);
            }
            if !moved {
                break;
            }
        }
        let _ = self.runtime.frame();
    }

    /// Sends `addr` in, and lets it settle.
    pub fn send(&mut self, addr: Addr<Model>) {
        root::queue(addr);
        for _ in 0..4 {
            self.input();
            if !root::queued() {
                return;
            }
        }
        panic!("the message was not taken");
    }

    /// Other random bytes at every step, as a real system gives: the same ones twice give two
    /// entries of a vault one identifier, and its file keeps one of them.
    fn draw(&mut self) {
        self.draws += 1;
        let bytes = faraday_crypto::sha256(&self.draws.to_le_bytes());
        self.fixtures.randomness(bytes);
    }

    fn input(&mut self) {
        self.draw();
        for effect in self
            .runtime
            .event(faraday_port::Event::Input(Input::Forward))
        {
            self.fixtures.carry(effect);
        }
        self.settle();
    }

    /// A message for the wallets area.
    pub fn area(&mut self, msg: AreaMsg) {
        self.send(Addr::App(Msg::Area(msg)));
    }

    /// A step in another part of the app.
    pub fn act(&mut self, step: Do) {
        self.send(Addr::App(Msg::Do(Box::new(step))));
    }

    /// What stands now.
    pub fn look(&mut self) -> Look {
        root::want_look();
        self.input();
        root::take_look().expect("what stands")
    }

    /// The bytes of file `name` of the Inbox or the Outbox.
    pub fn bytes(&mut self, name: &str) -> Option<Vec<u8>> {
        let look = self.look();
        let file = look.files.iter().rev().find(|f| f.1 == name)?.0;
        self.act(Do::Read(file));
        root::take_read()
    }

    /// Unlocks the vault in file `name` of the Inbox or the Outbox.
    pub fn unlock(&mut self, name: &str) {
        let Some(bytes) = self.bytes(name) else {
            return;
        };
        let look = self.look();
        let Some(file) = look.files.iter().rev().find(|f| f.1 == name) else {
            return;
        };
        let sha = faraday_crypto::sha256(&bytes);
        let stretched = StretchJob::open(bytes, SecretText::of(read::PASS))
            .run(faraday_app_test::test_compute());
        let opened = faraday_vault_unlock::Opened {
            stretched,
            file: file.0,
            name: Text::of(name),
            key_file: None,
            sha: Some(sha),
        };
        self.send(Addr::Vaults(faraday_vaults::Msg::Opened(Box::new(opened))));
    }

    /// Whether the process has ended, at a lock.
    pub fn ended(&self) -> bool {
        matches!(
            self.runtime.phase(),
            Phase::Locking | Phase::Ending | Phase::Ended
        )
    }

    /// The process after a lock: what the lock carried, and the sticks as they were left, each out.
    pub fn next_process(&mut self) {
        self.sticks_now();
        let kept = self.fixtures.kept();
        let again = |files: &faraday_port::storage::Files| {
            files
                .iter()
                .map(|(n, b)| (n.clone(), Bytes::new(b.expose().clone())))
                .collect()
        };
        let carry = Carry {
            inbox: kept.map(|c| again(&c.inbox)).unwrap_or_default(),
            outbox: kept.map(|c| again(&c.outbox)).unwrap_or_default(),
            kept: kept.map(|c| again(&c.kept)).unwrap_or_default(),
        };
        let (runtime, fixtures) = process(&self.dir, &self.sticks, carry);
        self.runtime = runtime;
        self.fixtures = fixtures;
        self.begin();
    }

    /// The files the last lock kept for the next process's Outbox and Inbox.
    pub fn carried(&self) -> Vec<(String, Vec<u8>)> {
        let kept = self.fixtures.kept();
        let files = kept
            .into_iter()
            .flat_map(|c| c.outbox.iter().chain(&c.inbox));
        files
            .map(|(n, b)| (n.to_string(), b.expose().clone()))
            .collect()
    }

    /// Stick `n` put in or pulled.
    pub fn stick(&mut self, n: usize, attached: bool) {
        let id = StickId(Text::of(&self.sticks[n].0));
        self.fixtures.input(&[Scripted::Stick(id, attached)]);
        self.stick_settles();
    }

    /// What a stick put in begins goes on to its end.
    pub fn stick_settles(&mut self) {
        for _ in 0..6 {
            self.settle();
            self.fixtures.advance(1_000);
        }
        self.settle();
        self.sticks_now();
    }

    /// The sticks' files read again from the device's side.
    fn sticks_now(&mut self) {
        let written: Vec<_> = self.fixtures.written().to_vec();
        for (stick, name, _) in &written {
            let Some(bytes) = self.fixtures.on_stick(stick, name.as_str()) else {
                continue;
            };
            let bytes = bytes.to_vec();
            if let Some(s) = self.sticks.iter_mut().find(|s| s.0 == stick.0.as_str()) {
                s.1.insert(name.to_string(), bytes);
            }
        }
    }
}

/// A process begun with `carry`, the sticks laid out in `dir`.
fn process(dir: &PathBuf, sticks: &[(String, Stick)], carry: Carry) -> (Runtime<Model>, Fixtures) {
    let _ = std::fs::remove_dir_all(dir);
    for (name, files) in sticks {
        let at = dir.join(name);
        std::fs::create_dir_all(&at).expect("a stick's folder");
        for (file, bytes) in files {
            std::fs::write(at.join(file), bytes).expect("a stick's file");
        }
    }
    let mut fixtures = Fixtures::device(dir);
    fixtures.display_of(480, 640, 286);
    fixtures.randomness([7; 32]);
    fixtures.carrying(carry);
    let mut runtime = Runtime::new(Model, Arc::new(NoWake), Workers::Inline);
    runtime.leave_unpainted(true);
    (runtime, fixtures)
}

//! The real binary, over the two pipes the image gives it.

use std::fs;
use std::path::Path;

use faraday_files::proto::{self, Request, Response};
use faraday_text::Text;

use crate::machine::{Machine, fat16, sticks};

/// The real binary on two fifos over the machine's stand-in tree; killed when dropped.
struct Served {
    child: std::process::Child,
    tx: fs::File,
    rx: fs::File,
}

impl Served {
    fn start(m: &Machine) -> Served {
        let req = m.root.join("requests");
        let resp = m.root.join("responses");
        for p in [&req, &resp] {
            let ok = std::process::Command::new("mkfifo")
                .arg(p)
                .status()
                .unwrap();
            assert!(ok.success());
        }
        let child = std::process::Command::new(env!("CARGO_BIN_EXE_faraday-disk"))
            .arg(&req)
            .arg(&resp)
            .arg(m.sys())
            .arg(m.dev())
            .spawn()
            .unwrap();
        Served {
            child,
            tx: open(&req),
            rx: open(&resp),
        }
    }

    /// The next shell: its own ends of the pipes, the last one's closed.
    fn next_shell(&mut self, m: &Machine) {
        self.tx = open(&m.root.join("requests"));
        self.rx = open(&m.root.join("responses"));
    }

    /// One request's frame and its answer, which must come within ten seconds.
    fn ask(&mut self, seq: u32, request: Vec<u8>) -> Response {
        let mut tx = self.tx.try_clone().unwrap();
        let mut rx = self.rx.try_clone().unwrap();
        let (done, got) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            proto::send(&mut tx, seq, &request).unwrap();
            let answer = proto::receive(&mut rx).unwrap().unwrap();
            let _ = done.send(answer);
        });
        let (got_seq, frame) = got
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the disk process did not answer");
        assert_eq!(got_seq, seq);
        Response::decode(&frame).unwrap()
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One end of a pipe, which waits for no other end.
fn open(p: &Path) -> fs::File {
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(p)
        .unwrap()
}

/// Invariant: The disk process answers each request under its number, says a request it cannot read failed, and serves the next shell after a conversation ends.
/// Regression: A process that ends with its first shell, or at a malformed request, leaves the app with no disk after a lock.
/// Owner: adapter
#[test]
fn the_binary_answers_over_its_pipes_and_serves_the_next_shell() {
    let m = Machine::new("pipes");
    m.disk("sdb", 7, &[("", fat16("TESTSTICK"), true)]);
    let mut s = Served::start(&m);
    for shell in 0..2 {
        if shell > 0 {
            s.next_shell(&m);
        }
        let list = sticks(s.ask(41, Request::List.encode()));
        assert_eq!(list[0].label, "TESTSTICK");
        // It ends this conversation.
        let malformed = s.ask(42, vec![9, 9, 9]);
        assert!(
            matches!(malformed, Response::Failed { .. }),
            "{malformed:?}"
        );
    }
}

/// Invariant: An app that opens its conversation gets the answer to everything it asks after, a picture's codes among them, and so does the next app after a lock.
/// Regression: Opening starts a new conversation and the pipe is left to the old one, so every later answer is dropped and the app has no disk.
/// Owner: adapter
#[test]
fn an_app_that_opens_is_answered_from_then_on() {
    let m = Machine::new("opens");
    let mut v = faraday_fat::Volume::open(fat16("TESTSTICK")).unwrap();
    v.create("photo.png", b"not a picture").unwrap();
    m.disk("sdb", 7, &[("", v.into_disk(), true)]);
    let mut s = Served::start(&m);
    for token in [5, 6] {
        let opened = s.ask(1, Request::Open { token }.encode());
        assert_eq!(opened, Response::Opened(token));
        let list = sticks(s.ask(2, Request::List.encode()));
        let codes = Request::ReadQr {
            stick: list[0].id.clone(),
            name: Text::of("photo.png"),
        };
        // It is read on a thread of its own, which answers for itself.
        let codes = s.ask(3, codes.encode());
        let none = Response::Qr {
            bytes: b"not a picture".to_vec(),
            codes: Vec::new(),
        };
        assert_eq!(codes, none);
    }
}

//! The framebuffer write on a thread of its own (`docs/FRAMES.md` §6).
//!
//! On a panel that takes the core's frame as it is, a pass is a draw and
//! then a write: the kernel copies the rows into memory the bus writes
//! slowly, and the main loop has nothing else to do with that time. The
//! main thread compares the frame with the panel's kept copy and copies
//! the rows that differ into it; this thread writes those rows from the
//! kept copy, band by band under the panel's lock, while the loop draws
//! the next frame.
//!
//! Where the machine has a vblank to wait for (`refresh.rs`), the thread
//! waits for one before it writes a frame, on a handle of its own and
//! outside the panel's lock, so the loop keeps drawing and the arrow's
//! thread is never held by the wait. The wait is off for the run on its
//! first error, or when its returns are not on a grid of refreshes. The
//! thread measures the refresh once, with sixteen waits back to back
//! after its first write, between writes; waits that all return at once
//! are tried again after a later write, a few times, and then turn the
//! wait off.
//!
//! At most one write is out. The next frame waits for it before it
//! touches the kept copy, so nothing queues, the loop pays what the write
//! costs beyond the draw, and the pacer (`pace.rs`) sees it in the pass.
//! The thread holds the panel and nothing of the app. A thread that ends
//! without answering ends the loop the way a panic on the main thread
//! does.

use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::panel::{Panel, Sink, write_staged};
use crate::refresh::{Beat, Vblank};

/// Rows of the kept copy to write, and whether that makes the panel whole.
struct Job {
    bands: Vec<(usize, usize)>,
    complete: bool,
}

/// What a write came to.
pub struct Done {
    /// The write's own time, the `pwrite`s and the lock waits between
    /// them.
    pub took: Duration,
    /// How it ended; a failure has marked the panel stale.
    pub result: io::Result<()>,
}

/// The writer thread of one panel.
pub struct Writer {
    /// The panel it writes, as an address, to tell a call for another.
    panel: usize,
    jobs: Option<Sender<Job>>,
    done: Receiver<Done>,
    thread: Option<JoinHandle<()>>,
    out: bool,
    beat: Option<Arc<Beat>>,
    /// Told when the loop next comes to wait for the write that is out.
    #[cfg(test)]
    on_wait: Option<Sender<()>>,
}

impl Writer {
    /// Starts the thread, on a machine with more than one core. `None`
    /// when it has one, or the thread did not start: the caller writes
    /// on its own thread as before.
    pub fn start<S: Sink + Send + 'static>(
        panel: &Arc<Mutex<Panel<S>>>,
        vblank: Option<Box<dyn Vblank>>,
    ) -> Option<Writer> {
        if std::thread::available_parallelism().map_or(1, |n| n.get()) < 2 {
            return None;
        }
        Writer::spawn(panel, vblank, Instant::now)
    }

    /// Starts the thread, which reads the time of each vblank from `clock`.
    fn spawn<S: Sink + Send + 'static>(
        panel: &Arc<Mutex<Panel<S>>>,
        mut vblank: Option<Box<dyn Vblank>>,
        mut clock: impl FnMut() -> Instant + Send + 'static,
    ) -> Option<Writer> {
        let (jobs, rx) = channel::<Job>();
        let (tx, done) = channel::<Done>();
        let id = Arc::as_ptr(panel) as usize;
        let beat = vblank.is_some().then(|| Arc::new(Beat::new()));
        let own_beat = beat.clone();
        let own = panel.clone();
        let thread = std::thread::Builder::new()
            .name("fb-write".into())
            .spawn(move || {
                for job in rx {
                    let mut waited = None;
                    // Until the refresh is measured a frame is written
                    // without a wait: before the first write the call may
                    // return at once.
                    if let (Some(v), Some(b)) = (vblank.as_mut(), own_beat.as_ref())
                        && b.on()
                        && !b.unmeasured()
                    {
                        match v.wait() {
                            Ok(()) => {
                                let now = clock();
                                b.vblank(now);
                                waited = Some(now);
                            }
                            Err(e) => b.off(&format!("error: {e}")),
                        }
                    }
                    let at = Instant::now();
                    let result = write_staged(&own, &job.bands, job.complete);
                    let took = at.elapsed();
                    if let (Some(b), Some(v)) = (own_beat.as_ref(), waited) {
                        b.written(v);
                    }
                    if tx.send(Done { took, result }).is_err() {
                        break;
                    }
                    // The refresh is measured once, between writes, after
                    // the first one: only then can the waits answer.
                    if let (Some(v), Some(b)) = (vblank.as_mut(), own_beat.as_ref())
                        && b.unmeasured()
                    {
                        crate::refresh::measure(v.as_mut(), b, &mut clock);
                    }
                }
            })
            .ok()?;
        Some(Writer {
            panel: id,
            jobs: Some(jobs),
            done,
            thread: Some(thread),
            out: false,
            beat,
            #[cfg(test)]
            on_wait: None,
        })
    }

    /// The refresh as the thread measures it, when it waits for one.
    pub fn beat(&self) -> Option<Arc<Beat>> {
        self.beat.clone()
    }

    /// Whether this writes `panel`.
    pub fn is_for<S: Sink>(&self, panel: &Mutex<Panel<S>>) -> bool {
        std::ptr::eq(panel, self.panel as *const Mutex<Panel<S>>)
    }

    /// Whether a write is out.
    pub fn busy(&self) -> bool {
        self.out
    }

    /// Costs the wait for the write that is out, if one is: how it came
    /// to. A writer that died panics here, as the main thread would have.
    pub fn wait(&mut self) -> Option<Done> {
        if !self.out {
            return None;
        }
        self.out = false;
        #[cfg(test)]
        if let Some(told) = self.on_wait.take() {
            let _ = told.send(());
        }
        match self.done.recv() {
            Ok(done) => Some(done),
            Err(_) => self.died(),
        }
    }

    /// Hands `bands` of the kept copy to the thread. The caller has
    /// waited for the write before.
    pub fn send(&mut self, bands: Vec<(usize, usize)>, complete: bool) {
        debug_assert!(!self.out, "one write at a time");
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|j| j.send(Job { bands, complete }).is_ok());
        if !sent {
            self.died();
        }
        self.out = true;
    }

    /// The thread is gone: raise what it died of.
    fn died(&mut self) -> ! {
        self.jobs = None;
        match self.thread.take().map(JoinHandle::join) {
            Some(Err(payload)) => std::panic::resume_unwind(payload),
            _ => panic!("the framebuffer writer ended"),
        }
    }
}

impl Drop for Writer {
    /// The write that is out finishes before the panel is let go.
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::fb::{Depth, Geometry};
    use crate::orient::Turn;
    use crate::panel::lock;
    use crate::present::Presenter;

    const G: Geometry = Geometry {
        width: 16,
        height: 200,
        depth: Depth::Rgba8888,
        stride: 64,
    };

    fn frame(fill: u8) -> Vec<u8> {
        vec![fill; 64 * 200]
    }

    type Shared<S = Vec<u8>> = Arc<Mutex<Panel<S>>>;

    /// A panel and a presenter that writes it on the thread, after `vblank` if one is given. The
    /// thread's clock goes on by a refresh of 12 ms each time it is read.
    fn rig<S: Sink + Send + 'static>(
        sink: S,
        vblank: Option<Box<dyn Vblank>>,
    ) -> (Shared<S>, Presenter) {
        let panel = Arc::new(Mutex::new(Panel::new(sink, G)));
        let mut now = Instant::now();
        let clock = move || {
            now += Duration::from_millis(12);
            now
        };
        let mut p = Presenter::default();
        p.write_with(Writer::spawn(&panel, vblank, clock).expect("a thread"));
        (panel, p)
    }

    fn put<S: Sink>(p: &mut Presenter, panel: &Shared<S>, f: &[u8]) {
        p.present(f, G, Turn::R0, panel, None).expect("written");
    }

    /// Invariant: On the writer thread, a panel that was blanked takes the next frame whole, the same frame as before it too.
    /// Regression: The frame is compared with the copy kept from before the blanking, so an unchanged screen stays black.
    /// Owner: adapter
    #[test]
    fn a_blanked_panel_takes_the_same_frame_whole() {
        let (panel, mut p) = rig(Vec::new(), None);
        put(&mut p, &panel, &frame(7));
        p.settle(None).expect("written");
        lock(&panel).blank();
        assert!(lock(&panel).sink().iter().all(|&b| b == 0));
        put(&mut p, &panel, &frame(7));
        p.settle(None).expect("written");
        assert_eq!(*lock(&panel).sink(), frame(7));
    }

    /// Invariant: A frame hidden at once by the next one, with no settle between, leaves none of it on the panel.
    /// Regression: The thread drops or skips the newer frame while the older one is out, so the secret stays on the screen.
    /// Owner: adapter
    #[test]
    fn a_hidden_screen_leaves_none_of_the_secret_on_the_panel() {
        let (panel, mut p) = rig(Vec::new(), None);
        put(&mut p, &panel, &frame(0xAA));
        put(&mut p, &panel, &frame(0x11));
        p.settle(None).expect("written");
        assert_eq!(*lock(&panel).sink(), frame(0x11));
    }

    /// Invariant: The arrow stays on the panel through a frame the thread writes.
    /// Regression: The thread puts the kept rows out as they are, so the arrow vanishes at each frame until the mouse moves.
    /// Owner: adapter
    #[test]
    fn the_arrow_is_drawn_into_a_frame_the_thread_writes() {
        let (panel, mut p) = rig(Vec::new(), None);
        put(&mut p, &panel, &frame(0x20));
        p.settle(None).expect("written");
        lock(&panel).move_arrow(Some((4, 100))).expect("moved");
        put(&mut p, &panel, &frame(0x30));
        p.settle(None).expect("written");
        let mut want = frame(0x30);
        crate::cursor::draw_rows(&mut want, G, Turn::R0, (4, 100), 0);
        assert_eq!(*lock(&panel).sink(), want);
    }

    /// A wait the test lets go of by hand, which says when the thread has come to it.
    struct Gate {
        come: Sender<()>,
        go: Receiver<()>,
    }

    impl Vblank for Gate {
        fn wait(&mut self) -> io::Result<()> {
            self.come.send(()).map_err(io::Error::other)?;
            self.go.recv().map_err(io::Error::other)
        }
    }

    /// The panel with its refresh measured and a frame of `fill` handed over, whose write the
    /// thread is waiting for a vblank to start, and what lets that vblank come.
    fn waiting_to_write<S: Sink + Send + 'static>(
        sink: S,
        fill: u8,
    ) -> (Shared<S>, Presenter, Sender<()>) {
        let ((come, came), (go, gone)) = (channel(), channel());
        let (panel, mut p) = rig(sink, Some(Box::new(Gate { come, go: gone })));
        put(&mut p, &panel, &frame(1));
        p.settle(None).expect("written");
        put(&mut p, &panel, &frame(fill));
        // Seventeen waits measure the refresh; the next is the frame's. The limit only ends a
        // thread that never comes to it.
        for wait in 1..=18 {
            came.recv_timeout(Duration::from_secs(60))
                .expect("the thread waits for a vblank");
            if wait < 18 {
                go.send(()).expect("let go");
            }
        }
        (panel, p, go)
    }

    /// Invariant: Once the refresh is measured, a frame is written after the next vblank and not before it.
    /// Regression: The thread writes the frame first and then waits, so each write runs across the screen's refresh and tears.
    /// Owner: adapter
    #[test]
    fn a_frame_is_written_after_the_vblank_and_not_before() {
        let (panel, mut p, go) = waiting_to_write(Vec::new(), 0x42);
        assert_eq!(*lock(&panel).sink(), frame(1), "written before the vblank");
        go.send(()).expect("let go");
        p.settle(None).expect("written");
        assert_eq!(*lock(&panel).sink(), frame(0x42));
    }

    /// Invariant: While a frame waits for its vblank the panel can still be taken, to move the arrow or to blank it.
    /// Regression: The thread takes the panel's lock before it waits, so the arrow stands still until each vblank.
    /// Owner: adapter
    #[test]
    fn a_frame_waiting_for_its_vblank_does_not_hold_the_panel() {
        let (panel, mut p, go) = waiting_to_write(Vec::new(), 0x77);
        assert!(panel.try_lock().is_ok());
        go.send(()).expect("let go");
        p.settle(None).expect("written");
    }

    /// A panel in memory that refuses the next write once `refuse` is set.
    struct RefusesOnce {
        held: Vec<u8>,
        refuse: Arc<AtomicBool>,
    }

    impl Sink for RefusesOnce {
        fn write_at(&mut self, buf: &[u8], offset: u64) -> io::Result<()> {
            if self.refuse.swap(false, Ordering::SeqCst) {
                return Err(io::Error::other("no write"));
            }
            self.held.write_at(buf, offset)
        }
    }

    /// Invariant: A write that fails while the next frame is being handed over is told to the caller, and that next frame is written whole.
    /// Regression: The next frame was compared before the write failed, so only its own changes go out and the rest of the panel keeps the frame before the failed one.
    /// Owner: adapter
    #[test]
    fn a_write_that_fails_under_the_next_frame_makes_that_frame_go_out_whole() {
        let refuse = Arc::new(AtomicBool::new(false));
        let sink = RefusesOnce {
            held: Vec::new(),
            refuse: refuse.clone(),
        };
        let (panel, mut p, go) = waiting_to_write(sink, 0x42);
        refuse.store(true, Ordering::SeqCst);
        // The vblank comes, and the write fails, once the next frame has been compared.
        p.writer().on_wait = Some(go.clone());
        let mut next = frame(0x42);
        next[..64].fill(0x43);
        assert!(p.present(&next, G, Turn::R0, &panel, None).is_err());
        go.send(()).expect("let go");
        p.settle(None).expect("written");
        assert!(lock(&panel).sink().held == next);
    }

    /// A framebuffer without the call.
    struct Refused;

    impl Vblank for Refused {
        fn wait(&mut self) -> io::Result<()> {
            Err(io::Error::other("not a tty"))
        }
    }

    /// Invariant: On a framebuffer with no vblank to wait for, frames handed over one after another are written, the last one staying, and the wait is given up.
    /// Regression: The failed wait drops the frame it was for, or is tried again before every frame.
    /// Owner: adapter
    #[test]
    fn a_wait_that_fails_is_given_up_and_the_frames_still_go_out() {
        let (panel, mut p) = rig(Vec::new(), Some(Box::new(Refused)));
        for fill in [1, 2, 3] {
            put(&mut p, &panel, &frame(fill));
        }
        p.settle(None).expect("written");
        assert_eq!(*lock(&panel).sink(), frame(3));
        assert!(!p.beat().expect("a beat").on());
    }
}

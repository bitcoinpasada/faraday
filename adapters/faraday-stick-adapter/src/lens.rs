//! The camera and the scanner that reads its frames, as the app asks for them: on when the app's
//! scan sheet opens (`camera::On`), the newest frame to the app to draw and to the scanner to read,
//! what the scanner read back to the app, every one tagged with the stream the `On` named.
//!
//! The capture thread has already reduced each frame for the preview ([`crate::camera`]), so the
//! frame the app draws is that one and the scanner is given the captured pixels, which it reads
//! on its own thread in `ReadMode::Reduced` (09 §6).

use std::collections::VecDeque;
use std::path::PathBuf;

use faraday_port::bytes::Bytes;
use faraday_port::camera::{CameraFrame, CameraId, CameraInfo, QrSeen, Started};
use faraday_port::event::CameraFact;
use faraday_port::{Answer, AskId, Event};
use faraday_scanner::{ReadMode, Scanner};
use faraday_text::Text;

use crate::camera::{self, Camera, Capture};

/// The camera and its scanner.
pub struct Lens {
    /// The device, when the app asks for it.
    camera: Camera,
    /// Reads the codes in the camera's frames on its own thread.
    scanner: Option<Scanner>,
    /// The `camera::On` whose stream is running: what each fact names.
    stream: Option<AskId>,
    /// The list of cameras the app was last told.
    pub(crate) known: Option<Vec<(String, String)>>,
}

impl Lens {
    /// A lens on `camera`, off.
    pub fn new(camera: Camera) -> Lens {
        Lens {
            camera,
            scanner: None,
            stream: None,
            known: None,
        }
    }

    /// The cameras this machine has, as the app is told of them: once after its `Start`, so a
    /// screen can offer the camera before any scan opened it, again whenever the list changes
    /// (a webcam the laptop finds after the stick has started), and before each answer to
    /// `camera::On`.
    fn listed(&mut self) -> Event {
        let found = camera::list();
        let cameras = found
            .iter()
            .map(|(path, name)| CameraInfo {
                id: CameraId(Text::of(path)),
                name: Text::of(name),
            })
            .collect();
        self.known = Some(found);
        Event::Camera(CameraFact::Listed(cameras))
    }

    /// The list, sent if it is the first or differs from the one the app was last told.
    pub fn relist(&mut self, out: &mut VecDeque<Event>) {
        if self.camera.disabled() {
            return;
        }
        if self.known.as_ref() != Some(&camera::list()) {
            let listed = self.listed();
            out.push_back(listed);
        }
    }

    /// The app asked for the camera (`camera::On`, named `id`; `chosen` is the camera the person
    /// picked on the scan sheet). Which cameras there are goes to the app first, as of the moment
    /// the sheet opens, and then the one answer: the stream started, or why not. A device that
    /// will not open says so later, as the stream's end.
    pub fn on(&mut self, id: AskId, chosen: Option<CameraId>, out: &mut VecDeque<Event>) {
        if !self.camera.disabled() {
            let listed = self.listed();
            out.push_back(listed);
        }
        if let Some(CameraId(path)) = chosen {
            self.camera.choose(PathBuf::from(path.as_str()));
        }
        let answer = match self.camera.on() {
            Ok(()) => {
                if self.scanner.is_none() {
                    self.scanner = Some(Scanner::new(ReadMode::Reduced));
                }
                self.stream = Some(id);
                Ok(Started { stream: id })
            }
            Err(reason) => {
                // not shown: the stick shell's console, log and timing report; no screen shows it
                eprintln!("camera unavailable: {reason}");
                Err(faraday_port::camera::Failure::Unavailable)
            }
        };
        out.push_back(Event::Answer(id, Answer::Camera(answer)));
    }

    /// Whether a stream is running: its frames are read on each pass.
    pub fn running(&self) -> bool {
        self.stream.is_some()
    }

    /// The app is done with the camera (`Order::CameraOff`), or the scope is dropping.
    pub fn off(&mut self) {
        self.camera.off();
        self.scanner = None;
        self.stream = None;
    }

    /// Queues what the camera and the scanner have for the app: the newest frame (to the scanner
    /// as well), the end of a capture, each code read, and what the scanner saw of a code, for the
    /// outline and for "too fine for this camera". Returns whether it queued anything.
    pub fn pump(&mut self, out: &mut VecDeque<Event>) -> bool {
        let before = out.len();
        // One frame a pass, the newest: decoding costs longer than the tenth of a second between
        // captures on a 3B+, so a loop that took every waiting frame would never reach its tick,
        // its touches or its flush.
        let mut newest = None;
        // A camera that would not open, which the capture thread reports once. It is not a frame
        // and is not dropped for a newer one.
        let mut ended = None;
        while let Some(capture) = self.camera.poll() {
            match capture {
                Capture::Frame(shot) => newest = Some(shot),
                Capture::Unavailable(why) => ended = Some(why),
            }
        }
        if let Some(reason) = self.camera.take_reason() {
            // not shown: the stick shell's console, log and timing report; no screen shows it
            eprintln!("camera unavailable: {reason}");
        }
        let Some(stream) = self.stream else {
            return out.len() > before;
        };
        if let Some(shot) = newest {
            // Each half goes where it is wanted and nothing is copied: the captured luma to the
            // scanner, which reads the codes in it, and the reduced frame to the app, which draws
            // it. The scanner reads every other frame inverted, so a code printed light on dark
            // reads too.
            if let Some(scanner) = self.scanner.as_ref() {
                scanner.offer(shot.full_width, shot.full_height, shot.full_luma);
            }
            out.push_back(Event::Camera(CameraFact::Frame {
                stream,
                frame: CameraFrame {
                    width: shot.width,
                    height: shot.height,
                    luma: Bytes::new(shot.luma),
                    chroma: shot.chroma.map(Bytes::new),
                },
            }));
        }
        while let Some(bytes) = self.scanner.as_ref().and_then(Scanner::poll) {
            out.push_back(Event::Camera(CameraFact::Code {
                stream,
                bytes: Bytes::new(bytes),
            }));
        }
        if let Some(seen) = self.scanner.as_ref().and_then(Scanner::poll_seen) {
            out.push_back(Event::Camera(CameraFact::Seen {
                stream,
                seen: QrSeen {
                    width: seen.width,
                    height: seen.height,
                    corners: seen.corners,
                    module_px: seen.module_px,
                    read: seen.read,
                    whole: seen.whole,
                },
            }));
        }
        if let Some(why) = ended {
            self.scanner = None;
            self.stream = None;
            out.push_back(Event::Camera(CameraFact::Ended {
                stream,
                why: why.unwrap_or(faraday_port::camera::Failure::Unavailable),
            }));
        }
        out.len() > before
    }
}

//! The camera and the scanner that reads its frames, as the app asks for
//! them: on when the app's scan sheet opens (`camera::On`), the newest
//! frame to the app to draw and to the scanner to read, what the scanner
//! read back to the app, every one tagged with the stream the `On` named.

use std::collections::VecDeque;
use std::path::PathBuf;

use faraday_port::bytes::Bytes;
use faraday_port::camera::{CameraFrame, CameraId, CameraInfo, QrSeen, Started};
use faraday_port::event::CameraFact;
use faraday_port::{Answer, AskId, Event};
use faraday_scanner::{ReadMode, Scanner, reduce, reduce_chroma, reduce_factor};
use faraday_text::Text;

use crate::camera::{self, Camera, Captured};

/// The camera and its scanner.
pub struct Lens {
    /// The webcam, when the app asks for it.
    camera: Camera,
    /// Reads the codes in the camera's frames on its own thread.
    scanner: Option<Scanner>,
    /// The `camera::On` whose stream is running: what each fact names.
    stream: Option<AskId>,
}

impl Lens {
    /// A lens on `camera`, off.
    pub fn new(camera: Camera) -> Lens {
        Lens {
            camera,
            scanner: None,
            stream: None,
        }
    }

    /// The cameras this machine has, as the app is told of them: once after its `Start`, so the
    /// Scan button and the camera as a source are offered before any scan opened the camera, and
    /// before each answer to `camera::On`.
    pub fn listed() -> Event {
        let cameras = camera::list()
            .iter()
            .map(|(link, name)| CameraInfo {
                id: CameraId(Text::of(link)),
                name: Text::of(name),
            })
            .collect();
        Event::Camera(CameraFact::Listed(cameras))
    }

    /// The app asked for the camera (`camera::On`, named `id`; `chosen` is
    /// the camera the person picked on the scan sheet). Which cameras
    /// there are goes to the app first, as of the moment the sheet opens,
    /// and then the one answer: the stream started, or why not.
    pub fn on(&mut self, id: AskId, chosen: Option<CameraId>, out: &mut VecDeque<Event>) {
        out.push_back(Lens::listed());
        if let Some(CameraId(link)) = chosen {
            self.camera.choose(PathBuf::from(link.as_str()));
        }
        let answer = match self.camera.on() {
            Ok(()) => {
                if self.scanner.is_none() {
                    self.scanner = Some(Scanner::new(ReadMode::Full));
                }
                self.stream = Some(id);
                Ok(Started { stream: id })
            }
            Err(reason) => {
                eprintln!("faraday: camera unavailable: {reason}");
                Err(reason.failure())
            }
        };
        out.push_back(Event::Answer(id, Answer::Camera(answer)));
    }

    /// Whether a stream is running: its frames are read on each pass.
    pub fn running(&self) -> bool {
        self.stream.is_some()
    }

    /// The app is done with the camera (`Order::CameraOff`), or the
    /// window is closing.
    pub fn off(&mut self) {
        self.camera.off();
        self.scanner = None;
        self.stream = None;
    }

    /// Queues what the camera and the scanner have for the app: the
    /// newest frame (to the scanner as well), the end of a capture, each
    /// code read, and what the scanner saw of a code, for the outline and
    /// for "too fine for this camera".
    pub fn pump(&mut self, out: &mut VecDeque<Event>) {
        let mut newest = None;
        let mut ended = None;
        while let Some(captured) = self.camera.poll() {
            match captured {
                Captured::Frame(f) => newest = Some(f),
                Captured::Ended(why) => ended = Some(why),
            }
        }
        let Some(stream) = self.stream else {
            return;
        };
        if let Some(mut f) = newest {
            let luma = std::mem::take(&mut f.luma);
            let chroma = f.chroma.take();
            let (width, height) = (f.width, f.height);
            // The preview is the reduced frame, as on the stick, and the
            // scanner gets the camera's own pixels: a 1280 × 720 frame
            // is reduced once here and not again by the app's drawing.
            let (w, h) = (usize::from(width), usize::from(height));
            let factor = reduce_factor(w, h);
            let (rw, rh, small) = reduce(w, h, &luma);
            let small_chroma = chroma
                .as_deref()
                .map(|uv| reduce_chroma(w, h, uv, factor))
                .filter(|uv| !uv.is_empty());
            if let Some(scanner) = self.scanner.as_ref() {
                scanner.offer(width, height, luma);
            }
            // A frame shorter than its size says reduces to nothing and
            // is not drawn.
            if (rw, rh) != (0, 0) {
                out.push_back(Event::Camera(CameraFact::Frame {
                    stream,
                    frame: CameraFrame {
                        width: rw,
                        height: rh,
                        luma: Bytes::new(small),
                        chroma: small_chroma.map(Bytes::new),
                    },
                }));
            }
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
            out.push_back(Event::Camera(CameraFact::Ended { stream, why }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_port::camera::Failure;

    /// Invariant: An ask for the camera is told which cameras there are and then answered once, also when no camera starts.
    /// Regression: A camera that does not start gives no answer, and the scan sheet waits on it.
    /// Owner: adapter
    #[test]
    fn an_ask_for_a_camera_that_does_not_start_is_still_answered() {
        let id = AskId {
            generation: 0,
            n: 1,
        };
        let mut lens = Lens::new(Camera::new(None, true));
        let mut out = VecDeque::new();
        lens.on(id, None, &mut out);
        assert!(matches!(
            out.pop_front(),
            Some(Event::Camera(CameraFact::Listed(_)))
        ));
        assert!(matches!(
            out.pop_front(),
            Some(Event::Answer(at, Answer::Camera(Err(Failure::Unavailable)))) if at == id
        ));
        assert!(out.is_empty() && !lens.running());
    }
}

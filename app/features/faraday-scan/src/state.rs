use faraday_kernel::{AtLock, Holds, ScanFor, View, Waiting};
use faraday_port::AskId;
use faraday_port::camera::{CameraFrame, Failure, QrSeen};

/// How many preview frames the outline of a code the scanner saw stays drawn after it was seen
/// (`docs/QR.md` §8 item 4).
const OUTLINE_FRAMES: u8 = 10;

/// The scan sheet's state: the scan under way, the camera stream it reads, and the part that
/// holds what was read.
pub struct State {
    pub(crate) part: faraday_scan_part::State,
    /// What the scan was asked for; `None` while no scan is open.
    pub(crate) ask: Option<ScanFor>,
    /// The camera stream the scan reads, once the camera's answer named it: a code of another
    /// stream, or one after the scan ended, is a late answer and is dropped.
    pub(crate) stream: Option<AskId>,
    /// The scan asked `camera::On` and the camera has not answered.
    pub(crate) starting: bool,
    /// The camera did not start, or its stream ended, or another holder took it, and why: the
    /// scan goes on with Paste and Cancel and its line says why there is no picture.
    pub(crate) failed: Option<Failure>,
    /// The clock when the scan asked the camera: no frame by `NO_PICTURE_MS` after it is a camera
    /// that sends no picture.
    pub(crate) asked_ms: u64,
    /// No frame came by `NO_PICTURE_MS` after the camera was asked; the next frame clears it.
    pub(crate) silent: bool,
    /// The newest frame of the scan's stream, drawn in the viewfinder; wiped as it is replaced and
    /// as the scan ends, the camera goes off or a card takes the picture's place.
    pub(crate) frame: Option<CameraFrame>,
    /// What the scanner last saw of a code, drawn as its outline until it is `OUTLINE_FRAMES`
    /// preview frames old.
    pub(crate) seen: Option<QrSeen>,
    /// The preview frames that came since `seen`.
    pub(crate) seen_age: u8,
    /// The Qr sheet's view, while one is on show.
    pub(crate) qr: Option<crate::QrView>,
    /// The clipboard's answer, while Paste waits for one.
    pub(crate) pasting: Waiting,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            part: faraday_scan_part::State::new(),
            ask: None,
            stream: None,
            starting: false,
            failed: None,
            asked_ms: 0,
            silent: false,
            frame: None,
            seen: None,
            seen_age: 0,
            qr: None,
            pasting: Waiting::default(),
        }
    }

    /// The scan part's view, for `present`.
    pub fn read(&self) -> faraday_scan_part::Read<'_> {
        self.part.read()
    }

    /// The sample PSBT the open scan offers in Practice (`docs/MODES.md` §5.3): Check a signer's
    /// scanner for its side, of sample Spending's pair or of the pair signed elsewhere
    /// (`elsewhere`). `None` on any other scan, and wherever the product gives no samples.
    pub(crate) fn sample(&self, elsewhere: bool, view: &View<'_>) -> Option<&'static [u8]> {
        let pairs = view.mode.samples?.signer?;
        match (self.ask?, elsewhere) {
            (ScanFor::CheckSent, false) => Some(pairs.sent),
            (ScanFor::CheckSent, true) => Some(pairs.elsewhere_sent),
            (ScanFor::CheckReturned, false) => Some(pairs.returned),
            (ScanFor::CheckReturned, true) => Some(pairs.elsewhere_returned),
            _ => None,
        }
    }

    /// Whether the open scan takes Paste: any but a copy check (`ScanFor::Text`,
    /// `ScanFor::CheckCopy`), which compares what the camera reads, and the Krux, vault entry and
    /// GPG paperkey scans, which `main` drew none on.
    pub fn pastes(&self) -> bool {
        self.ask.is_some_and(|ask| {
            !matches!(
                ask,
                ScanFor::Text
                    | ScanFor::CheckCopy
                    | ScanFor::Krux
                    | ScanFor::Entries
                    | ScanFor::Paperkey
            )
        })
    }

    /// The Qr sheet's view, when one is on show.
    pub fn qr(&self) -> Option<&crate::QrView> {
        self.qr.as_ref()
    }

    /// Whether a scan is open.
    pub fn open(&self) -> bool {
        self.ask.is_some()
    }

    /// Whether the scan's camera runs or was asked to start.
    pub(crate) fn camera_on(&self) -> bool {
        self.stream.is_some() || self.starting
    }

    /// The scan ends: the part's parts, code and card are wiped and the stream forgotten.
    pub(crate) fn end(&mut self) {
        self.part.at_lock();
        self.ask = None;
        self.stream = None;
        self.starting = false;
        self.failed = None;
        self.silent = false;
        self.drop_picture();
        self.pasting.forget();
    }

    /// The picture and what was seen in it go: the frame wipes as it drops.
    pub(crate) fn drop_picture(&mut self) {
        self.frame = None;
        self.seen = None;
        self.seen_age = 0;
    }

    /// A frame of the scan's stream came: it replaces the last, which wipes as it drops, and the
    /// camera is no longer silent. A code seen long enough ago has gone from the picture.
    pub(crate) fn take_frame(&mut self, frame: CameraFrame) {
        self.frame = Some(frame);
        self.silent = false;
        self.seen_age = self.seen_age.saturating_add(1);
        if self.seen_age > OUTLINE_FRAMES {
            self.seen = None;
        }
    }

    /// A scan pass of the stream saw a code: its outline is drawn from the next frame on.
    pub(crate) fn take_seen(&mut self, seen: QrSeen) {
        self.seen = Some(seen);
        self.seen_age = 0;
    }

    /// Whether the camera was asked, gave no failure and no frame yet, and has now been silent
    /// for `NO_PICTURE_MS`: the one time a tick changes what the sheet shows.
    pub(crate) fn goes_silent(&self, now_ms: u64) -> bool {
        self.open()
            && self.camera_on()
            && self.failed.is_none()
            && self.frame.is_none()
            && !self.silent
            && self.part.card().is_none()
            && now_ms.saturating_sub(self.asked_ms) >= crate::NO_PICTURE_MS
    }
}

/// A lock drops the scan whole, before anything waits on a seal (`main`'s `scan_drop_at_lock`):
/// the part's state, the ask and the stream.
impl AtLock for State {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        self.part.holds()
    }

    fn hide(&mut self) {
        self.part.hide();
        // A secret's code on show is a secret on the screen: it goes with the idle warning.
        if self.qr.as_ref().is_some_and(|q| q.secret()) {
            self.qr = None;
        }
    }

    fn at_lock(&mut self) {
        self.qr = None;
        self.end();
    }
}

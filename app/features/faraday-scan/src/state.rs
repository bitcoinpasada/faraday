use faraday_kernel::{AtLock, Holds, ScanFor, View, Waiting};
use faraday_port::AskId;
use faraday_port::camera::{CameraFrame, CameraId, CameraInfo, Failure, QrSeen};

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
    /// The camera's answer to the scan's last `camera::On`, awaited: one to an ask before it is
    /// late.
    pub(crate) asking: Waiting,
    /// What the parent knows around the code that is to stand on the card, awaited (`Out::Card`).
    pub(crate) carding: Waiting,
    /// Whether the flow a way over leads to takes the code, awaited (`Out::Way`).
    pub(crate) offering: Waiting,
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
    /// When the scanner first saw a code it could not read at a size it could, and has seen one
    /// without a break since: after `POOR_PICTURE_MS` the line says how to hold it (`docs/QR.md`
    /// §8 item 8).
    pub(crate) poor_since: Option<u64>,
    /// The line about holding the code has been asked for by a tick already.
    pub(crate) hinted: bool,
    /// The camera the person chose, kept until the next lock; `None`: the adapter's first.
    pub(crate) chosen: Option<CameraId>,
    /// The viewfinder is enlarged over the page (`docs/SESSION-PANE.md`, the scan in the pane).
    pub(crate) enlarged: bool,
    /// The page stood the session pane at its last frame (`Laid::Room`, a fact the frame lays).
    pub(crate) room: bool,
    /// The scan stands in the session pane's place, not in the sheet: the sidebar's Scan, begun
    /// where the pane stood and no camera is to be chosen (`docs/SESSION-PANE.md`).
    pub(crate) pane: bool,
    /// The Qr sheet's view, while one is on show.
    pub(crate) qr: Option<crate::QrView>,
    /// The clipboard's answer, while Paste waits for one.
    pub(crate) pasting: Waiting,
    /// The bytes of the file Files shows as a code, while they are asked for.
    pub(crate) reading: Waiting,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            part: faraday_scan_part::State::new(),
            ask: None,
            stream: None,
            asking: Waiting::default(),
            carding: Waiting::default(),
            offering: Waiting::default(),
            failed: None,
            asked_ms: 0,
            silent: false,
            frame: None,
            seen: None,
            seen_age: 0,
            poor_since: None,
            hinted: false,
            chosen: None,
            enlarged: false,
            room: false,
            pane: false,
            qr: None,
            pasting: Waiting::default(),
            reading: Waiting::default(),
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

    /// Whether the open scan offers the code its asker made as its sample: the Krux code item's
    /// Scan my copy, in Practice (`docs/KEF.md` §15.1). The asker holds the code, so none is here.
    pub(crate) fn own_code(&self, view: &View<'_>) -> bool {
        view.mode.samples.is_some() && self.ask == Some(ScanFor::CheckKef)
    }

    /// Whether the open scan takes Paste: any but a copy check (`ScanFor::Text`,
    /// `ScanFor::CheckCopy`, `ScanFor::CheckSeedQr`), which compares what the camera reads, and the Krux, vault entry and
    /// GPG paperkey scans, which `main` drew none on.
    pub fn pastes(&self) -> bool {
        self.ask.is_some_and(|ask| {
            !matches!(
                ask,
                ScanFor::Text
                    | ScanFor::CheckCopy
                    | ScanFor::CheckKef
                    | ScanFor::CheckSeedQr { .. }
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

    /// Whether the open scan stands in the session pane's place.
    #[must_use]
    pub fn in_pane(&self) -> bool {
        self.pane && self.open()
    }

    /// Whether the way over asked by this ticket still waits for its flow's answer.
    #[must_use]
    pub fn offers(&self, ticket: faraday_kernel::Ticket) -> bool {
        self.offering.awaits(ticket)
    }

    /// Whether a scan is open.
    pub fn open(&self) -> bool {
        self.ask.is_some()
    }

    /// Whether the scan's camera runs or was asked to start.
    pub(crate) fn camera_on(&self) -> bool {
        self.stream.is_some() || self.asking.live()
    }

    /// The scan ends: the part's parts, code and card are wiped and the stream forgotten.
    pub(crate) fn end(&mut self) {
        self.part.at_lock();
        self.ask = None;
        self.stream = None;
        self.asking.forget();
        self.carding.forget();
        self.offering.forget();
        self.failed = None;
        self.silent = false;
        self.enlarged = false;
        self.pane = false;
        self.drop_picture();
        self.pasting.forget();
    }

    /// The picture and what was seen in it go: the frame wipes as it drops.
    pub(crate) fn drop_picture(&mut self) {
        self.frame = None;
        self.seen = None;
        self.seen_age = 0;
        self.poor_since = None;
        self.hinted = false;
    }

    /// A frame of the scan's stream came: it replaces the last, which wipes as it drops, and the
    /// camera is no longer silent. A code seen long enough ago has gone from the picture.
    pub(crate) fn take_frame(&mut self, frame: CameraFrame) {
        self.frame = Some(frame);
        self.silent = false;
        self.seen_age = self.seen_age.saturating_add(1);
        if self.seen_age > OUTLINE_FRAMES {
            // Out of view for more than ten preview frames: the wait for the hint starts again.
            self.seen = None;
            self.poor_since = None;
            self.hinted = false;
        }
    }

    /// A scan pass of the stream saw a code: its outline is drawn from the next frame on. A read,
    /// or a whole-frame pass that found it too fine, starts the wait for the hint again; a whole
    /// pass that found it large enough and unread starts it where it has not started. A reduced
    /// copy cannot say how fine the code is and leaves the wait as it is.
    pub(crate) fn take_seen(&mut self, seen: QrSeen, now_ms: u64) {
        let fine_enough = (seen.module_px * 10.0) as u16 >= faraday_scan_part::TOO_FINE_TENTHS;
        if seen.read || (seen.whole && !fine_enough) {
            self.poor_since = None;
            self.hinted = false;
        } else if seen.whole && self.poor_since.is_none() {
            self.poor_since = Some(now_ms);
        }
        self.seen = Some(seen);
        self.seen_age = 0;
    }

    /// Whether the scanner has seen a code at a readable size and not read it for
    /// `POOR_PICTURE_MS`: the line says how to hold it.
    pub(crate) fn poor(&self, now_ms: u64) -> bool {
        self.poor_since
            .is_some_and(|since| now_ms.saturating_sub(since) >= crate::POOR_PICTURE_MS)
    }

    /// Whether the hint is due and no draw asked for it yet: the one time a tick changes what the
    /// sheet shows, where no frame comes to draw it.
    pub(crate) fn hint_due(&mut self, now_ms: u64) -> bool {
        let due = self.open() && self.camera_on() && !self.hinted && self.poor(now_ms);
        self.hinted |= due;
        due
    }

    /// The camera the scan reads from among `cameras`: the one the person chose, if it is still
    /// listed, else the first.
    pub(crate) fn camera_at(&self, cameras: &[CameraInfo]) -> usize {
        self.chosen
            .as_ref()
            .and_then(|id| cameras.iter().position(|c| &c.id == id))
            .unwrap_or(0)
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
        self.chosen = None;
        self.reading.forget();
        self.end();
    }
}

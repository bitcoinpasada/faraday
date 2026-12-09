use faraday_kernel::{AtLock, Holds, ScanFor, View, Waiting};
use faraday_port::AskId;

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
    /// The camera did not start, or its stream ended, or another holder took it: the scan goes on
    /// with Paste and Cancel and its line says there is no camera.
    pub(crate) no_camera: bool,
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
            no_camera: false,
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
        self.no_camera = false;
        self.pasting.forget();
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

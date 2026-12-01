use faraday_kernel::{AtLock, Holds, ScanFor, Waiting};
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
    /// The clipboard's answer, while Paste waits for one.
    pub(crate) pasting: Waiting,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            part: faraday_scan_part::State::new(),
            ask: None,
            stream: None,
            pasting: Waiting::default(),
        }
    }

    /// The scan part's view, for `present`.
    pub fn read(&self) -> faraday_scan_part::Read<'_> {
        self.part.read()
    }

    /// Whether the open scan takes Paste: any but a copy check (`ScanFor::Text`), which compares
    /// what the camera reads.
    pub fn pastes(&self) -> bool {
        self.ask.is_some_and(|ask| ask != ScanFor::Text)
    }

    /// Whether a scan is open.
    pub fn open(&self) -> bool {
        self.ask.is_some()
    }

    /// The scan ends: the part's parts, code and card are wiped and the stream forgotten.
    pub(crate) fn end(&mut self) {
        self.part.at_lock();
        self.ask = None;
        self.stream = None;
        self.pasting.forget();
    }
}

/// A lock drops the scan whole, before anything waits on a seal (`main`'s `scan_drop_at_lock`):
/// the part's state, the ask and the stream.
impl AtLock for State {
    fn holds(&self) -> Holds {
        self.part.holds()
    }

    fn hide(&mut self) {
        self.part.hide();
    }

    fn at_lock(&mut self) {
        self.end();
    }
}

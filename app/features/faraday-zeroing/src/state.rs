use faraday_kernel::{AtLock, Public};
use faraday_port::storage::StickId;
use faraday_text::Text;

use crate::msg::What;

/// The Delete sheet: which stick, what is chosen. Names and sizes only, no secret.
#[derive(Public)]
pub(crate) struct Delete {
    /// What asked for this sheet; its answers carry it.
    pub(crate) ticket: u32,
    pub(crate) stick: StickId,
    pub(crate) label: Text,
    pub(crate) what: What,
    /// The files ticked, by name.
    pub(crate) chosen: Vec<Text>,
    /// For the whole partition: one pass or two.
    pub(crate) passes: u8,
    /// The stick's free space and size, once it says.
    pub(crate) space: Option<(u64, u64)>,
}

/// Zeroing under way, from the sheet's button to the last step's answer.
#[derive(Public)]
pub(crate) struct Zero {
    /// What began it; its answers carry it.
    pub(crate) ticket: u32,
    pub(crate) stick: StickId,
    pub(crate) label: Text,
    /// The whole partition, made empty first.
    pub(crate) whole: bool,
    pub(crate) passes: u8,
    pub(crate) pass: u8,
    /// The next step's first cluster.
    pub(crate) next: u32,
    pub(crate) total: u32,
    /// Stop was pressed: no step after the one under way.
    pub(crate) stop: bool,
    /// When this pass's first answer came, and where it stood then.
    pub(crate) since: Option<(u64, u32)>,
    /// The partition was made empty.
    pub(crate) emptied: bool,
    /// The stick's volume serial, to know its copies by once it is gone.
    pub(crate) serial: Option<u32>,
}

impl Zero {
    /// How far, of every pass, in percent.
    pub(crate) fn percent(&self) -> u32 {
        let pass = if self.total == 0 {
            0
        } else {
            (u64::from(self.next.saturating_sub(2)) * 100 / u64::from(self.total)).min(100)
        };
        let done = u64::from(self.pass.saturating_sub(1)) * 100 + pass;
        u32::try_from((done / u64::from(self.passes.max(1))).min(100)).unwrap_or(100)
    }
}

/// What is held: the Delete sheet, the zeroing under way, the files to delete asked for and not
/// yet answered, and what other areas told this one. No secret: names, sizes and counts, so the
/// derive marks every field public.
#[derive(AtLock)]
pub struct State {
    /// The last ticket given.
    #[lock(public)]
    ticket: u32,
    #[lock(public)]
    ask: Option<Delete>,
    #[lock(public)]
    zeroing: Option<Zero>,
    /// Each file asked to be deleted and not answered: its ticket, stick and name.
    #[lock(public)]
    wiping: Vec<(u32, StickId, Text)>,
    /// The files the boot import still reads: its stick and the file.
    #[lock(public)]
    reading: Vec<(StickId, Text)>,
    /// The files chosen as a key file since power-on.
    #[lock(public)]
    key_files: Vec<Text>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            ticket: 0,
            ask: None,
            zeroing: None,
            wiping: Vec::new(),
            reading: Vec::new(),
            key_files: Vec::new(),
        }
    }

    pub(crate) fn next_ticket(&mut self) -> u32 {
        self.ticket = self.ticket.wrapping_add(1);
        self.ticket
    }

    pub(crate) fn ask(&self) -> Option<&Delete> {
        self.ask.as_ref()
    }

    pub(crate) fn ask_mut(&mut self) -> Option<&mut Delete> {
        self.ask.as_mut()
    }

    pub(crate) fn set_ask(&mut self, ask: Option<Delete>) {
        self.ask = ask;
    }

    pub(crate) fn take_ask(&mut self) -> Option<Delete> {
        self.ask.take()
    }

    pub(crate) fn zeroing(&self) -> Option<&Zero> {
        self.zeroing.as_ref()
    }

    pub(crate) fn zeroing_mut(&mut self) -> Option<&mut Zero> {
        self.zeroing.as_mut()
    }

    pub(crate) fn set_zeroing(&mut self, zeroing: Option<Zero>) {
        self.zeroing = zeroing;
    }

    pub(crate) fn wiping_mut(&mut self) -> &mut Vec<(u32, StickId, Text)> {
        &mut self.wiping
    }

    pub(crate) fn reading(&self) -> &[(StickId, Text)] {
        &self.reading
    }

    pub(crate) fn set_reading(&mut self, reading: Vec<(StickId, Text)>) {
        self.reading = reading;
    }

    pub(crate) fn key_files(&self) -> &[Text] {
        &self.key_files
    }

    pub(crate) fn set_key_files(&mut self, key_files: Vec<Text>) {
        self.key_files = key_files;
    }

    /// Whether a sheet or a zeroing is on show.
    pub fn busy(&self) -> bool {
        self.ask.is_some() || self.zeroing.is_some()
    }
}

use faraday_kernel::View;
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, FileId, Flow, Public, Waiting};
use faraday_pass_field::{Kind, State as Pass};

use crate::read::Read;
use crate::rules::Options;
use crate::update::Step;

/// Which passphrase field a message or a press is for.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The passphrase a code is opened with.
    Read,
    /// The text to put in a code.
    Text,
    /// The passphrase the code is made under, typed twice.
    Make,
}

/// The flow's own state: the read, the text, the passphrases and the options. Every typed secret
/// is held by a passphrase field (A3) or by the read.
#[derive(AtLock)]
pub struct Krux {
    #[lock(public)]
    pub(crate) at: Step,
    /// The code being read, once a file gave one.
    #[lock(typed)]
    pub(crate) read: Option<Read>,
    #[lock(typed)]
    pub(crate) read_pass: Pass,
    #[lock(typed)]
    pub(crate) text: Pass,
    #[lock(typed)]
    pub(crate) make_pass: Pass,
    #[lock(public)]
    pub(crate) options: Options,
    /// The file asked for from Files, awaited.
    #[lock(session)]
    pub(crate) file: Waiting,
    /// The last file read was not a Krux code.
    #[lock(public)]
    pub(crate) not_code: bool,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Krux>;

impl Krux {
    pub(crate) fn new() -> Krux {
        Krux {
            at: Step::Read,
            read: None,
            read_pass: Pass::new(Kind::KefRead),
            text: Pass::new(Kind::Vault),
            make_pass: Pass::pair(Kind::KefMake),
            options: Options::default(),
            file: Waiting::default(),
            not_code: false,
        }
    }

    /// Everything the flow holds goes; the awaited file's ticket is forgotten and its count goes
    /// on, so a late answer is never taken for a newer ask's.
    pub(crate) fn reset(&mut self) {
        let mut file = core::mem::take(&mut self.file);
        file.forget();
        *self = Krux {
            file,
            ..Krux::new()
        };
    }

    pub(crate) fn pass_mut(&mut self, slot: Slot) -> &mut Pass {
        match slot {
            Slot::Read => &mut self.read_pass,
            Slot::Text => &mut self.text,
            Slot::Make => &mut self.make_pass,
        }
    }

    pub(crate) fn pass(&self, slot: Slot) -> &Pass {
        match slot {
            Slot::Read => &self.read_pass,
            Slot::Text => &self.text,
            Slot::Make => &self.make_pass,
        }
    }

    /// The step open.
    pub fn step(&self) -> Step {
        self.at
    }

    /// The code being read.
    pub fn read(&self) -> Option<&Read> {
        self.read.as_ref()
    }

    /// The files on offer to read: held files that may be a Krux code (`main`'s kinds Text, Other
    /// and KruxCode), by their place among them.
    pub(crate) fn files(view: &View<'_>) -> Vec<FileId> {
        view.session
            .inbox()
            .iter()
            .filter(|f| {
                matches!(
                    f.kind,
                    FileKind::KruxCode | FileKind::Text | FileKind::Other
                )
            })
            .map(|f| f.id)
            .collect()
    }
}

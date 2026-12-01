use faraday_kernel::Message;
use faraday_port::Failure;
use faraday_port::storage::{Room, StickId, Wiped, Zeroing};
use faraday_port::values::Medium;
use faraday_present::Pressed;
use faraday_text::Text;

/// What the Delete sheet deletes.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum What {
    /// The files ticked.
    Files,
    /// Every part of the files partition no file uses.
    Free,
    /// Every file, then all of the files partition.
    Whole,
}

#[derive(Message)]
pub enum Msg {
    Press(Press),
    /// Delete files, or the visit's notice of secret files, or the file menu's Delete, or the
    /// boot import's list: the sheet opens on `stick` with `chosen` ticked.
    Open {
        stick: StickId,
        chosen: Vec<Text>,
    },
    /// The files the boot import still reads, as it tells them whenever they change.
    Reading(Vec<(StickId, Text)>),
    /// The files chosen as a key file since power-on, as the vaults tell them.
    KeyFiles(Vec<Text>),
    /// The stick's space, for the sheet that asked (`ticket`).
    Space {
        ticket: u32,
        room: Result<Room, Failure>,
    },
    /// A file's delete, answered; `ticket` is the sheet's that asked.
    Wiped {
        ticket: u32,
        stick: StickId,
        name: Text,
        done: Result<Wiped, Failure>,
    },
    /// The partition was made empty, for the zeroing that asked (`ticket`).
    Emptied {
        ticket: u32,
        done: Result<(), Failure>,
    },
    /// A step of zeroing, answered, for the zeroing that asked (`ticket`).
    Step {
        ticket: u32,
        done: Result<Zeroing, Failure>,
    },
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A file was deleted from `stick`: the backup flow forgets its copies, the boot import drops
    /// the name, the visit clears its chosen entry and its notice of it. `zeroed` is whether its
    /// bytes were overwritten first.
    Deleted {
        stick: StickId,
        name: Text,
        zeroed: bool,
    },
    /// The whole partition of `stick` was emptied, or may have been: the backup flow forgets the
    /// copies it wrote there, known by the label and the volume serial once the stick is gone.
    Emptied {
        stick: StickId,
        label: Text,
        serial: Option<u32>,
    },
    /// A line for the visit's log; `true` when it went well.
    Log(Said, bool),
}

/// What the feature tells in the visit's log.
#[derive(Clone, Debug)]
pub enum Said {
    Deleted(Text),
    NameOnly(Text),
    NotDeleted(Text, Failure),
    FreeZeroed(Text),
    PartitionZeroed(Text),
    PartitionPasses(Text, u8),
    Stopped(u32),
    StoppedBy(u32, Why),
}

/// Why zeroing stopped.
#[derive(Clone, Debug)]
pub enum Why {
    /// The stick went; the medium's noun names what was pulled.
    Pulled(Medium),
    Failed(Failure),
}

/// What a press on this feature's sheets sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The file at this place of the stick's listing, ticked or unticked.
    Pick(usize),
    /// Chosen files.
    Files,
    /// The free space.
    Free,
    /// The whole partition.
    Whole,
    /// One pass or two, for the whole partition.
    Passes(u8),
    /// The sheet's button, tapped.
    Go,
    /// The sheet's button, held.
    Held,
    /// Cancel.
    Cancel,
    /// Stop, while zeroing.
    Stop,
}

use faraday_kernel::{Ending, FlowMsg, Message};
use faraday_port::Text;
use faraday_port::event::Typed;
use faraday_port::system::{BootFile, BootSigner, ImageFinding, Reason, WriteStage};
use faraday_present::Pressed;

use crate::pick::Making;
use crate::state::{Boot, Write};
use crate::{Page, Step};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// Begin afresh, making a stick or a Pi card: Home's Make a Faraday stick and Make a Pi card.
    Begin(Making),
    /// A press of the flow's own.
    Press(Press),
    /// A file dropped on the window, by its path: the finder looks at it, and What to write? with
    /// One I signed ticked checks it as one tapped. Withheld: it names a path.
    #[withheld]
    Dropped(Text),
    /// The finder's answer: each image file found, with its verdict. Withheld: it names paths.
    #[withheld]
    Images(Vec<ImageFinding>),
    /// The `.efi` files in the folder looked in. Withheld: it names paths.
    #[withheld]
    BootFiles(Text, Vec<Text>),
    /// The check of the boot file at this path: the file and who signed it, or why not.
    #[withheld]
    BootChecked(Text, Result<(BootFile, BootSigner), Reason>),
    /// The adapter's read of a stick's version, for Keep data ticked on a stick whose listing did
    /// not carry it: the disk, its serial and size, and the release on its boot partition with
    /// that partition's SHA-256, or why not.
    VersionRead(
        Text,
        Text,
        u64,
        Result<(Option<Text>, Option<Text>), Reason>,
    ),
    /// Check this stick's answer, asked with the release to judge by: the disk, its serial and
    /// size, the release on its boot partition with that partition's SHA-256 or why not, and
    /// whether a partition that is not the release's is it with a boot file the person signed.
    Checked(
        Text,
        Text,
        u64,
        Result<(Option<Text>, Option<Text>), Reason>,
        Option<bool>,
    ),
    /// The adapter's judgement of a boot partition that is not the release's: the disk, its serial
    /// and size, the partition's sum, the release's boot sum asked about, and whether it is the
    /// release's with a boot file the person signed (`None`: it could not be judged).
    BootJudged(Text, Text, u64, Text, Text, Option<bool>),
    /// The window was asked to close: while a write runs it closes when the write ends.
    CloseAsked,
    /// How far the write has gone: its stage, bytes done and in all (`SystemFact::WriteProgress`,
    /// which the root routes here while the write's ask is out).
    Progress(WriteStage, u64, u64),
    /// The write's answer: written, or why not.
    #[withheld]
    Written(Result<(), Reason>),
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// The flow ended.
    Leave(Ending),
    /// Start this computer from the stick just written (STARTER §3.2 Done, §3.4).
    Start,
    /// The write ended after the window was asked to close: the Starter ends.
    Quit,
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// An image of the Image list, by its `.img` SHA-256.
    Image(Text),
    /// A disk's row, by the adapter's identifier: it is chosen and the flow goes on.
    Disk(Text),
    /// What to write.
    Write(Write),
    /// Which boot file.
    Boot(Boot),
    /// An `.efi` file of One I signed, by its path: it is checked against the release.
    BootFile(Text),
    /// Clear the whole stick first, on or off.
    Clear,
    /// The Name field's box: typing goes to it.
    NameField,
    /// A press on the Name's text: the caret goes where it landed (the text-field part's own).
    NameAt(faraday_text_field::Press),
    /// A key typed in the Name.
    NameKey(Typed),
    /// Choose again: back to the disks when the disk is no longer the one confirmed.
    ChooseAgain,
    /// Check this stick (Windows): its boot partition is read by the elevated copy and judged
    /// against the release.
    CheckStick,
    /// Start this computer from the stick, from Done.
    Start,
    /// Try again, after a write that failed: back to the disks.
    TryAgain,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        Own::Press(press)
    }
}

use faraday_kernel::{Ending, FrameSheet, Message, Top};
use faraday_present::{FlowPress, Pressed};

use crate::Page;

/// A message the area's update takes.
#[derive(Message)]
pub enum Msg {
    /// A message from the home page.
    Home(faraday_starter_home::Msg),
    /// A message from the install page.
    Install(faraday_install::Msg),
    /// A message from the appearance page.
    Appearance(faraday_starter_appearance::Msg),
    /// A message from the templates page.
    Templates(faraday_print_templates::Msg),
    /// A message from the guide page.
    Guide(faraday_starter_guide::Msg),
    /// A message from the make page.
    Make(faraday_make_stick::Msg),
    /// A message from the start page.
    Start(faraday_starter_start::Msg),
    /// A message from the transfer page.
    Transfer(faraday_transfer::Msg),
    /// A message from the scan page.
    Scan(faraday_scan::Msg),
    /// A message from the sheet that asks for the hold before a received secret is saved.
    Secrets(faraday_secrets::Msg),
    /// The camera came on for a scan that ended before it answered: it is turned off, as nothing else
    /// of the Starter's holds it.
    CameraLate,
    /// A camera fact of the stream the Starter's own scan holds, from the root. Withheld: a frame.
    #[withheld]
    CameraFact(faraday_port::event::CameraFact),
    /// A press on a drawn hit.
    Press(Press),
    /// Show one of the area's pages: the child that draws it is told which, then the page opens.
    Show(Page),
    /// Show the Start page.
    ShowStart,
    /// The Start page came to the screen, from wherever it was opened: BitLocker is read again.
    StartShown,
    /// Another page took the Start page's place.
    StartLeft,
    /// Another page took the Transfer page's place: its code is put away, its scan and
    /// its question end, and a received secret not saved goes.
    TransferLeft,
    /// Show the guide page at this place, from a link on a page.
    ShowGuide(faraday_port::Text),
    /// Update the installed Faraday, from Home's card: the install runs and its page shows.
    Update,
    /// Begin making a stick or a Pi card and show its flow; a write under way is shown instead.
    Begin(faraday_make_stick::Making),
    /// The frame's Back over the make flow: a step back, or the end of the flow at its Done.
    Back,
    /// The frame's Forward (the mouse's forward button) over the make flow: opens again the step
    /// Back left, except Confirm, which is made afresh.
    Forward,
    /// Home's Make row is told what Make's stick card judged of the boot partition.
    Boot,
    /// The window was asked to close.
    Closing,
}

impl Msg {
    /// A file dropped on the window while Transfer is shown, by its path and size: it is sent.
    #[must_use]
    pub fn file_dropped(path: faraday_port::Text, size: u64) -> Msg {
        Msg::Transfer(faraday_transfer::Msg::Dropped(path, size))
    }

    /// A file dropped on the window while Transfer is not shown, by its path: Make's finder
    /// looks at it with the images in Downloads, and What to write? with One I signed ticked
    /// checks it as a boot file.
    #[must_use]
    pub fn image_dropped(path: faraday_port::Text) -> Msg {
        Msg::Make(faraday_kernel::FlowMsg::Own(
            faraday_make_stick::Own::Dropped(path),
        ))
    }

    /// How far the write has gone, from the system's stream (`SystemFact::WriteProgress`).
    #[must_use]
    pub fn write_progress(stage: faraday_port::system::WriteStage, done: u64, total: u64) -> Msg {
        Msg::Make(faraday_kernel::FlowMsg::Own(
            faraday_make_stick::Own::Progress(stage, done, total),
        ))
    }
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        match press {
            Press::Home(p) => Msg::Home(p.into()),
            Press::Install(p) => Msg::Install(p.into()),
            Press::Appearance(p) => Msg::Appearance(p.into()),
            Press::Templates(p) => Msg::Templates(p.into()),
            Press::Guide(p) => Msg::Guide(p.into()),
            Press::Make(p) => Msg::Make(p.into()),
            Press::Start(p) => Msg::Start(p.into()),
            Press::Transfer(p) => Msg::Transfer(p.into()),
            Press::Scan(p) => Msg::Scan(p.into()),
            Press::Secrets(p) => Msg::Secrets(p.into()),
            // The bar's install action is Home's Update card's press.
            Press::InstallAction => Msg::Update,
            press => Msg::Press(press),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// Leaves the area with the given ending.
    Leave(Ending),
    /// A child turned the camera on or off (06 §6.2).
    Camera(bool),
    /// A frame sheet (06 §4.4).
    Front(Option<FrameSheet>),
    /// A frame sheet taken out of the stack, whatever is over it.
    TakeOut(FrameSheet),
    /// A lock, an end, a broadcast.
    Top(Top),
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the home page.
    Home(faraday_starter_home::Press),
    /// A press on the install page.
    Install(faraday_install::Press),
    /// A press on the appearance page.
    Appearance(faraday_starter_appearance::Press),
    /// A press on the templates page.
    Templates(faraday_print_templates::Press),
    /// A press on the guide page.
    Guide(faraday_starter_guide::Press),
    /// A press on the make page.
    Make(FlowPress<faraday_make_stick::Step, faraday_make_stick::Press>),
    /// A press on the start page.
    Start(faraday_starter_start::Press),
    /// A press on the transfer page.
    Transfer(faraday_transfer::Press),
    /// A press on the scan page.
    Scan(faraday_scan::Press),
    /// A press on the sheet that asks for the hold before a received secret is saved.
    Secrets(faraday_secrets::Press),
    /// A card's button on the Tools destination.
    Tool(Tool),
    /// A card's button on the Make destination: a stick or a Pi card is begun.
    Begin(faraday_make_stick::Making),
    /// The top app bar's back arrow: the product's frame takes it, as it takes the Back key.
    Back,
    /// A destination of the navigation rail or bar: its page is shown.
    Open(Page),
    /// The top app bar's install action, Install or Update (§3.5): the same press as Home's
    /// Update card.
    InstallAction,
    /// The top app bar's ⋮: its menu comes up.
    Menu,
    /// The ⋮'s Uninstall row: the Install page, which holds the installed record and its ask.
    Uninstall,
    /// The ⋮'s Remove the boot entry row: the removal runs and the Install page shows its line.
    RemoveEntry,
    /// The Guide icon on a task page's bar: the guide opens at the section the page names, which
    /// the frame put in the press.
    Help(faraday_port::Text),
    /// The window's own close button on Linux (F266): the product ends the Starter.
    Close,
}

/// The Tools destination's cards (`docs/STARTER.md` §3.1d): Transfer and Blank templates.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Open Transfer.
    Transfer,
    /// Open blank templates.
    Templates,
}

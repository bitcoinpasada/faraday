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
    /// A press on a drawn hit.
    Press(Press),
}

impl From<Press> for Msg {
    fn from(_press: Press) -> Msg {
        todo!()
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
}

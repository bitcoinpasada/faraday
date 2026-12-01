use faraday_kernel::{Message, ScanFor, Tool};
use faraday_present::Pressed;

use crate::{Backup, Page};

#[derive(Message)]
pub enum Msg {
    SeedChecks(faraday_seed_checks::Msg),
    Press(Press),
}

impl From<Press> for Msg {
    /// A press of a child's page reaches its child.
    fn from(press: Press) -> Msg {
        match press {
            // The seed checks have no press yet: when they do, this arm is theirs.
            Press::SeedChecks(p) => match p {},
            Press::Check(_) | Press::Backup | Press::Form(_) | Press::Other | Press::Cancel => {
                Msg::Press(press)
            }
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    Open(Page),
    Scan(ScanFor),
    Go(Tool),
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A row that opens a tool.
    Check(Tool),
    /// The Check a backup row: opens the menu of forms.
    Backup,
    /// A form in the backup menu.
    Form(Backup),
    /// The menu's Other forms: opens or closes its rows.
    Other,
    /// The menu's Cancel, and a press beside it.
    Cancel,
    SeedChecks(faraday_seed_checks::Press),
}

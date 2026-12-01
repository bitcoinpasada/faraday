use faraday_kernel::{Ending, Message, ScanFor, Tool};
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::{Backup, Page};

#[derive(Message)]
pub enum Msg {
    /// Withheld: the seed checks' own message carries typed keys, words and a passphrase.
    #[withheld]
    SeedChecks(faraday_seed_checks::Msg),
    Press(Press),
    /// The seed checks asked for a scan: the answer comes back to them.
    SeedAsked(ScanFor),
    /// The camera's answer to the scan in flight.
    #[withheld]
    Scanned(SecretText),
}

impl From<Press> for Msg {
    /// A press of a child's page reaches its child.
    fn from(press: Press) -> Msg {
        match press {
            Press::SeedChecks(p) => Msg::SeedChecks(p.into()),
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
    Leave(Ending),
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
    SeedChecks(faraday_present::PressOf<faraday_seed_checks::SeedChecks>),
}

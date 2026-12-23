//! What the open vaults keep of each wallet's backup, as the parent read it when a vault or the
//! session changed: the page is drawn from it and works nothing of it out.

use faraday_kernel::Public;
use faraday_plan::Note;
use faraday_plan::age::Interval;
use faraday_text::Text;

use crate::Record;

/// A wallet of the session or of an open vault. RAM only: it holds the places' names, which are in
/// no bytes a lock keeps.
#[derive(Public)]
pub struct Read {
    /// Which wallet: its policy's id in hex.
    pub id: Text,
    /// Its descriptor checksum.
    pub sum: Text,
    /// The name the vault's record gives it (a loaded wallet goes by the session's).
    pub name: Text,
    /// Its shape in a few words.
    pub shape: Text,
    /// The interval its copies are checked within.
    pub interval: Interval,
    /// What its plan maps, as a record not checked here yet; `None` where no open vault keeps one.
    pub plan: Option<Record>,
    /// The names the plan keeps for its places, by number.
    pub names: Vec<Text>,
    /// What the plan notes: the checks' dates among it.
    pub notes: Vec<Note>,
}

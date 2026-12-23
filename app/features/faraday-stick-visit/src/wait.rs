//! A "Lock and write": the files For the stick, by name and SHA-256, kept across the lock that the
//! press asks for. No bytes cross: the Outbox carries the files, and the next process writes only
//! a file whose name and hash both match (`main`'s fix 7e7cfa757).

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_text::Text;

/// The entry a lock carries.
pub const WRITE_WAITING: CarryName = CarryName::new("stick_visit.write-waiting", false, false);

/// The files a "Lock and write", or a take-away's write through the lock, writes to the stick, and
/// which stick.
#[derive(Public, CarryValue, Default, PartialEq, Eq)]
#[carry(check = sound)]
pub struct WriteWait {
    /// The stick in when it was pressed, by its identity (`stick_identity`); none when no stick
    /// was in.
    pub stick: Option<Text>,
    /// The stick's label, for the sheet that asks; not kept across the lock.
    #[carry(skip)]
    pub label: Text,
    /// The spend's own wait: its write ends on the spend's end card.
    pub spend: bool,
    /// The files, by name.
    pub names: Vec<Text>,
    /// Each file's SHA-256, in the order of `names`: with the name, which file it is.
    pub hashes: Vec<[u8; 32]>,
}

impl WriteWait {
    /// The wait, to be kept: none when the counts differ, when a file has no name, or when the stick's identity or a name
    /// holds a control character, as `main` kept none: a file with one in its name stays in the Outbox.
    #[must_use]
    pub fn sound(self) -> Option<WriteWait> {
        let control = |t: &Text| t.chars().any(char::is_control);
        let clean = !self.stick.iter().chain(&self.names).any(control)
            && !self.names.iter().any(|n| n.is_empty());
        (clean && self.names.len() == self.hashes.len() && !self.names.is_empty()).then_some(self)
    }
}

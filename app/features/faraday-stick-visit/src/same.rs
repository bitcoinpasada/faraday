//! A file in Faraday and on the stick shown, the same file: the same name (as FAT compares names)
//! and the same bytes. It is known when the bytes were last seen alike, never worked out while
//! drawing: when a file is copied in, when a write was read back and compared, and, for a file
//! already on both, when the disk process hashed the stick's file and Faraday compared it with its
//! own copy. Only names and sizes are kept, no hash and no bytes.

use faraday_kernel::Public;
use faraday_port::storage::StickId;
use faraday_text::Text;

/// One file known to be the same on a stick.
#[derive(Public, PartialEq, Eq)]
pub struct Mark {
    /// The stick the file is on.
    pub stick: StickId,
    /// The file's name.
    pub name: Text,
    /// The file's size in bytes.
    pub size: u64,
    /// A row For the stick may show it: false for a file written from the Outbox, which a later
    /// file of the same name and size is not.
    pub out_row: bool,
}

/// A stick file already sent to be hashed, so it is asked once.
#[derive(Public, PartialEq, Eq)]
pub struct Asked {
    pub stick: StickId,
    pub name: Text,
    pub size: u64,
}

/// The files known the same, and the stick files already sent to be hashed.
#[derive(Public, Default, PartialEq, Eq)]
pub struct SameFiles {
    marks: Vec<Mark>,
    asked: Vec<Asked>,
}

impl SameFiles {
    /// `name` of `size` bytes is the same on `stick`; one of that name before it is replaced.
    pub fn put(&mut self, stick: &StickId, name: &str, size: u64, out_row: bool) {
        self.marks
            .retain(|m| !(m.stick == *stick && faraday_fat::same_name(&m.name, name)));
        self.marks.push(Mark {
            stick: stick.clone(),
            name: Text::of(name),
            size,
            out_row,
        });
    }

    #[must_use]
    /// The mark of the file of this name on this stick, if there is one.
    pub fn find(&self, stick: &StickId, name: &str) -> Option<&Mark> {
        self.marks
            .iter()
            .find(|m| m.stick == *stick && faraday_fat::same_name(&m.name, name))
    }

    /// Forgets the sticks no longer listed.
    pub fn keep(&mut self, listed: &[StickId]) {
        self.marks.retain(|m| listed.contains(&m.stick));
        self.asked.retain(|a| listed.contains(&a.stick));
    }

    /// Notes that the hash of this stick file is asked; whether it was not asked already.
    pub fn ask(&mut self, stick: &StickId, name: &str, size: u64) -> bool {
        let known = |a: &Asked| {
            a.stick == *stick && faraday_fat::same_name(&a.name, name) && a.size == size
        };
        if self.asked.iter().any(known) {
            return false;
        }
        self.asked.push(Asked {
            stick: stick.clone(),
            name: Text::of(name),
            size,
        });
        true
    }

    /// The size of the stick file whose hash was asked and is awaited.
    #[must_use]
    pub fn asked_size(&self, stick: &StickId, name: &str) -> Option<u64> {
        self.asked
            .iter()
            .find(|a| a.stick == *stick && faraday_fat::same_name(&a.name, name))
            .map(|a| a.size)
    }

    /// Every ask is forgotten, so the files are asked again at the next listing: their answers,
    /// still in flight, carry a ticket that is no longer the listing's and are dropped.
    pub fn forget_asks(&mut self) {
        self.asked.clear();
    }

    /// A hash that failed to read is asked again.
    pub fn unask(&mut self, stick: &StickId, name: &str) {
        self.asked
            .retain(|a| !(a.stick == *stick && faraday_fat::same_name(&a.name, name)));
    }
}

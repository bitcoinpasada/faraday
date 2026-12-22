//! A file in Faraday and on the stick shown, the same file: the same name (as FAT compares names)
//! and the same bytes. It is known when the bytes were last seen alike, never worked out while
//! drawing: when a file is copied in, when a write was read back and compared, and, for a file
//! already on both, when the disk process hashed the stick's file and Faraday compared it with its
//! own copy. Only names, sizes and the session's handles are kept, no hash and no bytes: a file's
//! bytes never change under its handle, so another file of the name is never taken for it.

use faraday_kernel::{FileId, Public};
use faraday_port::storage::{StickId, StickInfo};
use faraday_text::Text;

/// One file known to be the same on a stick.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Mark {
    /// The stick the file is on.
    stick: StickId,
    /// The file's name.
    name: Text,
    /// The file's size in bytes.
    size: u64,
    /// The files of Faraday's it is the same as, the Outbox's or the Inbox's.
    files: Vec<FileId>,
}

/// A stick file already sent to be hashed, so it is asked once.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Asked {
    stick: StickId,
    name: Text,
    size: u64,
}

/// The files known the same, and the stick files already sent to be hashed.
#[derive(Public, Default, PartialEq, Eq)]
pub(crate) struct SameFiles {
    marks: Vec<Mark>,
    asked: Vec<Asked>,
}

impl SameFiles {
    /// `file`, of `size` bytes, was just written to `stick` as `name`: whatever that name was the
    /// same as before is gone.
    pub(crate) fn written(&mut self, stick: &StickId, name: &str, size: u64, file: FileId) {
        self.forget(stick, name);
        self.marks.push(Mark {
            stick: stick.clone(),
            name: Text::of(name),
            size,
            files: vec![file],
        });
    }

    /// The stick's `name`, of `size` bytes, was seen to be the same as `file`, beside any it is
    /// known the same as already.
    pub(crate) fn alike(&mut self, stick: &StickId, name: &str, size: u64, file: FileId) {
        let at = (self.marks.iter_mut())
            .find(|m| m.stick == *stick && faraday_fat::same_name(&m.name, name));
        match at.filter(|m| m.size == size) {
            Some(m) if m.files.contains(&file) => {}
            Some(m) => m.files.push(file),
            None => self.written(stick, name, size, file),
        }
    }

    /// The file `name` is gone from `stick`, or is another now.
    pub(crate) fn forget(&mut self, stick: &StickId, name: &str) {
        self.marks
            .retain(|m| !(m.stick == *stick && faraday_fat::same_name(&m.name, name)));
    }

    /// Whether `file` is the same as the file `name` of `stick`, which lists it at the size it
    /// was seen at.
    #[must_use]
    pub(crate) fn on(&self, stick: &StickInfo, name: &str, file: FileId) -> bool {
        self.find(&stick.id, name).is_some_and(|m| {
            m.files.contains(&file)
                && (stick.files.iter())
                    .any(|(n, size)| faraday_fat::same_name(n, name) && *size == m.size)
        })
    }

    /// The mark of the file of this name on this stick, if there is one.
    fn find(&self, stick: &StickId, name: &str) -> Option<&Mark> {
        self.marks
            .iter()
            .find(|m| m.stick == *stick && faraday_fat::same_name(&m.name, name))
    }

    /// Forgets the sticks no longer listed.
    pub(crate) fn keep(&mut self, listed: &[StickId]) {
        self.marks.retain(|m| listed.contains(&m.stick));
        self.asked.retain(|a| listed.contains(&a.stick));
    }

    /// Notes that the hash of this stick file is asked; whether it was not asked already.
    pub(crate) fn ask(&mut self, stick: &StickId, name: &str, size: u64) -> bool {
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
    pub(crate) fn asked_size(&self, stick: &StickId, name: &str) -> Option<u64> {
        self.asked
            .iter()
            .find(|a| a.stick == *stick && faraday_fat::same_name(&a.name, name))
            .map(|a| a.size)
    }

    /// Every ask is forgotten, so the files are asked again at the next listing: their answers,
    /// still in flight, carry a ticket that is no longer the listing's and are dropped.
    pub(crate) fn forget_asks(&mut self) {
        self.asked.clear();
    }

    /// A hash that failed to read is asked again.
    pub(crate) fn unask(&mut self, stick: &StickId, name: &str) {
        self.asked
            .retain(|a| !(a.stick == *stick && faraday_fat::same_name(&a.name, name)));
    }
}

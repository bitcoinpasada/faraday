//! The names of the files the app's states hold for something under way: a file in a backup, a
//! signed message waiting for its key's backup. The runtime fills it from `AtLock::held_files`
//! and the visit reads it through `Facts::held_files` (03 §2.3). It states a fact and changes
//! nothing; file names are public.

use faraday_text::Text;

/// File names held now, as FAT compares names (`faraday_fat::same_name`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HeldFiles {
    names: Vec<Text>,
}

impl HeldFiles {
    /// Nothing held.
    #[must_use]
    pub fn none() -> HeldFiles {
        HeldFiles::default()
    }

    /// `name` is held.
    pub fn add(&mut self, name: &str) {
        if !self.holds(name) {
            self.names.push(Text::of(name));
        }
    }

    /// Whether a file of this name is held.
    #[must_use]
    pub fn holds(&self, name: &str) -> bool {
        self.names.iter().any(|n| faraday_fat::same_name(n, name))
    }

    /// Forget every name, before the next collection.
    pub fn clear(&mut self) {
        self.names.clear();
    }
}

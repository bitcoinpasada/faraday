//! What the flow on screen tells the stick pills (`main`'s `sticks_wanted` and `device_pills`): how
//! many sticks it uses, the one it asks for now, and which of the sticks in read as one of its own.

use faraday_port::storage::StickInfo;

use crate::flow::BackupFlow;
use crate::kind::Step;

/// The sticks a backup flow waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SticksWanted {
    /// How many sticks the flow uses, the boot stick not counted.
    pub count: usize,
    /// The stick it asks for now, by its pill's number (the boot stick is 1, the first other 2);
    /// none while it asks for none (making the keys, locking).
    pub now: Option<usize>,
}

impl BackupFlow {
    /// The sticks the flow waits for: none once it is done or before it has a slot.
    #[must_use]
    pub fn sticks_wanted(&self) -> Option<SticksWanted> {
        if self.step == Step::Done || self.slots.is_empty() {
            return None;
        }
        let slot = match self.step {
            Step::Sticks => self.wanted_to_bind(),
            Step::Write => (0..self.slots.len()).find(|&s| self.slots[s].written.is_none()),
            _ => None,
        };
        Some(SticksWanted {
            count: self.own_sticks(),
            now: slot.map(|k| self.stick_number(k)),
        })
    }

    /// The numbers of the pills whose stick is in: a stick in reads as the slot it was written as
    /// (its label and serial) or was brought in as (its label, serial and files). A stick that
    /// matches no slot, or several alike, lights none.
    #[must_use]
    pub fn sticks_in(&self, listed: &[StickInfo]) -> Vec<usize> {
        let mut lit = Vec::new();
        for st in listed {
            let mut files = st.files.clone();
            files.sort();
            let matches = |k: usize| -> bool {
                let s = &self.slots[k];
                if let Some(w) = &s.written {
                    return w.label == st.label && w.serial == st.serial;
                }
                let Some(b) = &s.bound else {
                    return false;
                };
                let mut was = b.listing.clone();
                was.sort();
                b.label == st.label && b.serial == st.serial && was == files
            };
            let mut found = (0..self.slots.len()).filter(|&k| matches(k));
            if let (Some(k), None) = (found.next(), found.next()) {
                lit.push(self.stick_number(k));
            }
        }
        lit
    }
}

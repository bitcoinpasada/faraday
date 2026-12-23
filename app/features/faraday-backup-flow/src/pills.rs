//! What the flow on screen tells the stick pills (`main`'s `sticks_wanted` and `device_pills`): how
//! many sticks it uses, the one it asks for now, and which of the sticks in read as one of its own.

use faraday_kernel::View;
use faraday_port::storage::StickInfo;
use faraday_text::Text;

use crate::flow::BackupFlow;
use crate::kind::Step;
use crate::live::Purpose;
use crate::sticks::Problem;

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

    /// The one slot whose record the stick `st` matches: the slot it was written as (its label and
    /// serial) or was brought in as (its label, serial and files); none where it matches none, or
    /// several alike.
    fn record_slot(&self, st: &StickInfo) -> Option<usize> {
        let mut files = st.files.clone();
        files.sort();
        // The vault files read off the stick now, but those its own write has changed since.
        let reading = self.live.reading.as_ref();
        let read = reading.filter(|r| r.id == st.id.0 && r.pending.is_empty() && !r.bound);
        let other = |name: &Text, sha: &[u8; 32]| {
            let mut files = read.into_iter().flat_map(|r| r.files.iter());
            files.any(|(f, _)| f.name == *name && f.sha != *sha)
        };
        let matches = |k: usize| -> bool {
            let s = &self.slots[k];
            if let Some(w) = &s.written {
                let changed = w.files.iter().any(|(n, sha)| other(n, sha));
                return w.label == st.label && w.serial == st.serial && !changed;
            }
            let Some(b) = &s.bound else {
                return false;
            };
            let mut was = b.listing.clone();
            was.sort();
            let changed = b.vaults.iter().any(|f| other(&f.name, &f.sha));
            b.label == st.label && b.serial == st.serial && was == files && !changed
        };
        let mut found = (0..self.slots.len()).filter(|&k| matches(k));
        let k = found.next()?;
        found.next().is_none().then_some(k)
    }

    /// The numbers of the pills whose stick is in: a stick in reads as one slot's ([`Self::record_slot`]).
    /// A stick that matches no slot, or several alike, lights none.
    #[must_use]
    pub fn sticks_in(&self, listed: &[StickInfo]) -> Vec<usize> {
        let slots = listed.iter().filter_map(|st| self.record_slot(st));
        slots.map(|k| self.stick_number(k)).collect()
    }

    /// The number of the pill of slot `k`'s stick on a device, which every line that names the stick
    /// leads with; none where the sticks are folders with names of their own (Faraday Demo).
    pub(crate) fn pill_of(&self, k: usize, view: &View<'_>) -> Option<usize> {
        let numbered = view.facts.abilities.names_sticks && k < self.slots.len();
        numbered.then(|| self.stick_number(k))
    }

    /// The stick being read, as the machine lists it.
    fn read_now<'v>(&self, view: &View<'v>) -> Option<&'v StickInfo> {
        let id = &self.live.reading.as_ref()?.id;
        let listed = &view.facts.sticks.listed;
        listed.iter().find(|st| st.id.0 == *id)
    }

    /// The other slot's stick a stick not yet settled reads as: a blank stick read alike.
    pub(crate) fn reads_as_other(&self, view: &View<'_>) -> Option<usize> {
        let r = self.live.reading.as_ref()?;
        let settled = r.problem.is_some() || r.bound || r.purpose != Purpose::Bind;
        if settled || !r.pending.is_empty() || r.space_pending {
            return None;
        }
        let other = self.record_slot(self.read_now(view)?)?;
        (other != r.slot).then_some(other)
    }

    /// Which stick a refused one is, where the refusal is about which it is: another slot's, or none
    /// of this backup's (`Some(None)`). None where it is the stick wanted.
    pub(crate) fn refused_as(&self, view: &View<'_>) -> Option<Option<usize>> {
        let r = self.live.reading.as_ref()?;
        let is = match r.problem.as_ref()? {
            Problem::BoundTo(t) => self.slots.iter().position(|s| s.target == *t),
            Problem::NotRead(_) | Problem::HasFirst | Problem::HasFilesOf(_) => {
                self.record_slot(self.read_now(view)?)
            }
            _ => return None,
        };
        (is != Some(r.slot)).then_some(is)
    }
}

//! A copy the flow wrote that is gone from its stick: a file deleted there, or the stick's whole
//! partition emptied. The slot that wrote it is not written any more, and a flow at Done goes
//! back to its Write card, so a backup never reads Done once a copy of it is gone (`main`'s
//! `flow_copy_gone`; BACKUP-FLOW §9, "A stick's first copy deleted").

use faraday_text::Text;

use crate::BackupFlow;
use crate::kind::Step;

/// The stick a copy went from: its id now, and the label and volume serial a written slot is
/// known by once the stick that was written is gone (a stick put back is another id).
pub(crate) struct OnStick<'a> {
    pub(crate) stick: &'a Text,
    pub(crate) label: &'a Text,
    pub(crate) serial: Option<u32>,
}

impl BackupFlow {
    /// The copies on `from` are gone: the one file `name` (FAT names, so ignoring ASCII case), or
    /// every file where `name` is `None`. Applies to this flow and to every flow beside it, and
    /// says whether a written slot was undone.
    pub(crate) fn copies_gone(&mut self, from: &OnStick<'_>, name: Option<&Text>) -> bool {
        let mut undone = self.copies_gone_here(from, name);
        for other in &mut self.beside {
            undone |= other.copies_gone_here(from, name);
        }
        undone
    }

    fn copies_gone_here(&mut self, from: &OnStick<'_>, name: Option<&Text>) -> bool {
        let hits: Vec<usize> = (0..self.slots.len())
            .filter(|&k| {
                self.slots[k].written.as_ref().is_some_and(|w| {
                    w.label == *from.label
                        && w.serial == from.serial
                        && w.files
                            .iter()
                            .any(|(n, _)| name.is_none_or(|x| faraday_fat::same_name(x, n)))
                })
            })
            .collect();
        // Where the stick written is the one in the machine, only it: two sticks may share a
        // label and have no serial.
        let exact: Vec<usize> = hits
            .iter()
            .copied()
            .filter(|&k| {
                self.slots[k]
                    .written
                    .as_ref()
                    .is_some_and(|w| w.stick == *from.stick)
            })
            .collect();
        let hits = if exact.is_empty() { hits } else { exact };
        for &k in &hits {
            self.slots[k].written = None;
        }
        if !hits.is_empty() && self.step == Step::Done {
            self.step = Step::Write;
            self.live.open = Some(Step::Write);
        }
        !hits.is_empty()
    }
}

use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::Content;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};

use crate::{Answer, Press, Refusal, SpendBackup, Step};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NotASeed => Line::Fixed(s.spend_backup_not_a_seedqr),
            Refusal::KeyNotTaken => Line::Fixed(s.seeds_not_taken),
        }
    }
}

impl Refused for Refusal {}

impl ShowFlow for SpendBackup {
    type Press = Press;

    fn title(&self, _s: Step, _show: &Show<'_>) -> Line {
        todo!()
    }

    fn choice(&self, _a: &Answer, _show: &Show<'_>) -> ChoiceLine {
        todo!()
    }

    fn card<'s>(
        &'s self,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> Content<'s, FlowPress<Step, Press>> {
        todo!()
    }
}

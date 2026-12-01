use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::Content;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_text::Text;

use crate::{Answer, BackupFlow, Press, Refusal, Step};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::AtLeast(n) => {
                Line::Filled(Text::fill(s.backup_flow_at_least, &[&Text::num(*n as u64)]))
            }
            Refusal::Waiting => Line::Fixed(s.backup_flow_figure_waiting),
        }
    }
}

impl Refused for Refusal {}

impl ShowFlow for BackupFlow {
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

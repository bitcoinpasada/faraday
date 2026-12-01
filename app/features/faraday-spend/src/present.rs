use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::Content;
use faraday_port::Text;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};

use crate::{Answer, Press, Refusal, Said, Spend, Step};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            // A press with no spend open: no PSBT is there to act on.
            Refusal::NoSpend => Line::Fixed(show.strings().start_spend_not_a_psbt),
        }
    }
}

impl Refused for Refusal {}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::Registered(name) => {
                Line::Filled(Text::fill(show.strings().register_added, &[name.as_str()]))
            }
        }
    }
}

impl ShowFlow for Spend {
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

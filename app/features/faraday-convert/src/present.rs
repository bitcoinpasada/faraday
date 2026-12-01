use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::Content;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};

use faraday_text::Text;

use crate::{Answer, Convert, Press, Refusal, Said, Step};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NoKey | Refusal::NoTarget => Line::Fixed(s.convert_not_chosen),
            Refusal::NotOffered => Line::Fixed(s.flow_refused_not_offered),
            Refusal::Waiting => Line::Fixed(s.flow_refused_running),
            Refusal::Stick => Line::Filled(Text::fill(
                s.stick_keys_keys_load,
                &[s.medium_stick_inline],
            )),
        }
    }
}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::NoRandomness => Line::Fixed(show.strings().no_randomness),
        }
    }
}

impl Refused for Refusal {}

impl ShowFlow for Convert {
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

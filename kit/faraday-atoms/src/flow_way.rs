//! A step flow's ways from its open step, or a page of cards' open card's, which the template
//! records as it draws and the screen template's top app bar carries
//! (`docs/FLOW-CONTAINER.md` §2, `docs/MENU-PAGE.md` §7, `docs/DESIGN.md` §4.1).

use crate::Shown;

/// What the bar does over a step flow: its way back opens the step before, named after it, or
/// leaves the flow from the first step; Cancel stands at its right end while the flow can be
/// left; the mouse's forward button opens again the step Back left. A page of cards' card
/// opened alone on a compact window gives the bar its name and a way back to the list.
pub struct FlowWay<A> {
    /// The name the bar shows in place of the page's: the open card's; none for a step flow.
    pub title: Option<Shown<'static>>,
    /// The step before's name and "Back to" it; none on the first step, whose Back leaves the
    /// flow for the page the bar's own way back names.
    pub before: Option<(Shown<'static>, Shown<'static>)>,
    /// What the way back presses: the flow's Back, or none, and the page's own way back stays
    /// (a first step the flow cannot be left from by Back).
    pub back: Option<A>,
    /// Cancel's label and its press, while the flow can be left.
    pub cancel: Option<(Shown<'static>, A)>,
    /// What the mouse's forward button presses, while there is a step Back left.
    pub again: Option<A>,
}

impl<A> FlowWay<A> {
    /// The same ways, their presses lifted into the page's caller's.
    pub fn lifted<B>(self, lift: impl Fn(A) -> B) -> FlowWay<B> {
        FlowWay {
            title: self.title,
            before: self.before,
            back: self.back.map(&lift),
            cancel: self.cancel.map(|(label, press)| (label, lift(press))),
            again: self.again.map(&lift),
        }
    }
}

impl<A: Clone> Clone for FlowWay<A> {
    fn clone(&self) -> Self {
        FlowWay {
            title: self.title.clone(),
            before: self.before.clone(),
            back: self.back.clone(),
            cancel: self.cancel.clone(),
            again: self.again.clone(),
        }
    }
}

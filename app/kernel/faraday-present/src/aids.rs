//! Practice's aids (`docs/MODES.md` §6.3, `docs/DESKTOP-HOST.md` §3): what a page or a sheet
//! offers only in Practice (a sample, the sample passphrase, a line saying what Practice puts in
//! place of the person's own). Nothing practice-only is drawn in a page: the page declares its
//! aids ([`crate::Present::aids`]), each composite hands those of what it holds ([`Hands`]), and the frame stands
//! the aids of the sheet on show, else the page, in Faraday Demo's host strip, in their section
//! after Size. Practice is the one condition:
//! off it the aids are gone, so a page hands them whatever the mode and the channel drops them.

use faraday_kernel::{Show, View};
use faraday_organisms::{Offered, Pressed, Shown};

/// One button a page hands the strip: the flow template's, so a step flow's model carries it.
pub use faraday_templates::flow::{Aid, DieAid, Handed};

/// The aids a page or sheet hands the frame: its buttons and its lines, in the order handed.
pub struct Aids<'s, A> {
    practice: bool,
    buttons: Vec<Aid<'s, A>>,
    lines: Vec<Shown<'s>>,
    die: Option<DieAid<'s, A>>,
}

impl<'s, A: Pressed> Aids<'s, A> {
    /// The aids a page hands in the mode `view` shows: in Practice what it offers stands, in any
    /// other mode nothing does.
    #[must_use]
    pub fn new(view: &View<'_>) -> Self {
        Aids {
            practice: view.mode.practice,
            buttons: Vec::new(),
            lines: Vec::new(),
            die: None,
        }
    }

    /// No aids: the page or sheet on show hands none.
    #[must_use]
    pub fn none() -> Self {
        Aids {
            practice: false,
            buttons: Vec::new(),
            lines: Vec::new(),
            die: None,
        }
    }

    /// The aids of what a variant holds that is no page ([`NoPage`]): none.
    #[must_use]
    pub fn of_no_page(_held: &impl NoPage) -> Self {
        Self::none()
    }

    /// The aids a step flow's model carried, as its [`crate::ShowFlow::aids`] handed them
    /// (already only in Practice): what the flow template's page hands, and what a page drawn
    /// with the flow template hands for its flow.
    #[must_use]
    pub fn flow(model: &faraday_templates::flow::FlowModel<'s, A>) -> Self {
        let handed = model.aids().clone();
        Aids {
            practice: true,
            buttons: handed.buttons,
            lines: handed.lines,
            die: handed.die,
        }
    }

    /// The press an aid sends, offered or refused.
    fn press(offered: &Offered<A>) -> Option<&A> {
        match offered {
            Offered::Yes(a) | Offered::Refused(a, _) => Some(a),
            Offered::No => None,
        }
    }

    fn hand(&mut self, label: Shown<'s>, short: Shown<'s>, offered: Offered<A>, main: bool) {
        if !self.practice {
            return;
        }
        // One however often the page offers it: an aid that presses what one already presses is
        // not added again.
        let known = Self::press(&offered).is_some_and(|p| {
            self.buttons
                .iter()
                .any(|b| Self::press(&b.offered) == Some(p))
        });
        if !known {
            self.buttons.push(Aid {
                label,
                short,
                offered,
                main,
            });
        }
    }

    /// Hands the frame a button, `short` its words where the strip is narrow.
    pub fn offer(&mut self, label: Shown<'s>, short: Shown<'s>, offered: Offered<A>) {
        self.hand(label, short, offered, false);
    }

    /// Hands the frame the step's main press (codex32's Next, Roll), which keeps its place in
    /// the strip after every other aid has gone into More.
    pub fn main(&mut self, label: Shown<'s>, short: Shown<'s>, offered: Offered<A>) {
        self.hand(label, short, offered, true);
    }

    /// Hands the frame a line saying what Practice puts in place of the person's own, once
    /// however often the page offers it.
    pub fn line(&mut self, text: Shown<'s>) {
        if self.practice && !self.lines.iter().any(|l| l.as_str() == text.as_str()) {
            self.lines.push(text);
        }
    }

    /// Hands the frame Faraday Demo's one die, which stands first among the aids with the choices
    /// of rolls per click; its Roll is [`Aids::main`].
    pub fn die(&mut self, die: DieAid<'s, A>) {
        if self.practice {
            self.die = Some(die);
        }
    }

    /// Hands the frame **Use faraday** for a passphrase field, "Sample" where the strip is
    /// narrow, while the field offers it (`faraday_pass_field::Read::chip`: in Practice, empty
    /// and untouched this visit). A pair hands one, which fills both.
    pub fn pass_chip(
        &mut self,
        field: &faraday_pass_field::Read<'_>,
        offered: Offered<A>,
        show: &Show<'_>,
    ) {
        if field.chip() {
            let s = show.strings();
            self.offer(
                Shown::plain(s.demo_use_faraday),
                Shown::plain(s.samples_aid_short),
                offered,
            );
        }
    }

    /// Whether the page hands nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buttons.is_empty() && self.lines.is_empty() && self.die.is_none()
    }

    /// The buttons handed, in order.
    #[must_use]
    pub fn buttons(&self) -> &[Aid<'s, A>] {
        &self.buttons
    }

    /// The lines handed, in order.
    #[must_use]
    pub fn lines(&self) -> &[Shown<'s>] {
        &self.lines
    }

    /// The buttons, the lines and the die, taken: the frame stands them in the strip.
    #[must_use]
    pub fn into_parts(self) -> Handed<'s, A> {
        Handed {
            buttons: self.buttons,
            lines: self.lines,
            die: self.die,
        }
    }

    /// The aids with their presses lifted into a parent's, as a composite lifts a child's page.
    #[must_use]
    pub fn lifted<B: Pressed>(self, lift: impl Fn(A) -> B) -> Aids<'s, B> {
        let offered = |o: Offered<A>| match o {
            Offered::Yes(a) => Offered::Yes(lift(a)),
            Offered::Refused(a, drawn) => Offered::Refused(lift(a), drawn),
            Offered::No => Offered::No,
        };
        Aids {
            practice: self.practice,
            buttons: self
                .buttons
                .into_iter()
                .map(|b| Aid {
                    label: b.label,
                    short: b.short,
                    offered: offered(b.offered),
                    main: b.main,
                })
                .collect(),
            lines: self.lines,
            die: self.die.map(|d| DieAid {
                face: d.face,
                tumble: d.tumble,
                per: d.per,
                choices: d
                    .choices
                    .into_iter()
                    .map(|(label, o, on)| (label, offered(o), on))
                    .collect(),
            }),
        }
    }
}

/// What a composite holds under a variant that is no page: a dialog, the composite's own menu
/// page, the failed self-test, the strip itself, a page drawn by a function of its own (Explore). It offers no aid, so a [`Hands`] arm hands
/// [`Aids::of_no_page`] of what it holds; a page's model is none of these, so an arm that holds a
/// page cannot hand nothing in place of the page's [`crate::Present::aids`].
pub trait NoPage {}

impl<A> NoPage for faraday_organisms::sheet::DialogModel<'_, A> {}

impl<A: Pressed> NoPage for faraday_templates::menu_page::MenuPageModel<'_, A> {}

/// A body or sheet enum hands the aids of the variant it holds, each page's presses lifted into
/// `R` as its [`crate::Drawn`] lifts them: a composite answers for every variant it draws, each
/// variant that holds a page through that page's [`crate::Present::aids`], so the frame reads whatever is on
/// show without naming a page, and an aid a page declares reaches the strip through each composite
/// above it.
pub trait Hands<'s, R: Pressed> {
    /// The aids of the page or sheet this holds.
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, R>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_app_test::TestView;

    /// A press of the tests' own.
    #[derive(Clone, PartialEq)]
    struct P(u8);

    impl Pressed for P {
        fn hides(&self) -> bool {
            false
        }
    }

    fn handed(view: &TestView) -> (usize, usize) {
        let mut aids = Aids::new(&view.ctx().view);
        for _ in 0..3 {
            aids.offer(
                Shown::plain("Use a sample"),
                Shown::plain("Sample"),
                Offered::Yes(P(1)),
            );
            aids.line(Shown::plain(
                "Practice puts a sample in place of these strings",
            ));
        }
        aids.main(
            Shown::plain("Next"),
            Shown::plain("Next"),
            Offered::Yes(P(2)),
        );
        (aids.buttons().len(), aids.lines().len())
    }

    /// Invariant: In Practice a page's aids reach the frame once each however often the page hands them, and in any other mode none reaches it.
    /// Regression: The strip grows an aid each frame a page hands it, or a Testnet session is offered a public sample by a page that hands its aids whatever the mode.
    /// Owner: app
    #[test]
    fn aids_reach_the_frame_once_and_only_in_practice() {
        assert_eq!(handed(&TestView::demo()), (2, 1));
        assert_eq!(handed(&TestView::device()), (0, 0));
        assert!(Aids::<P>::none().is_empty());
    }
}

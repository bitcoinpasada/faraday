//! The step-flow template filled from `StepFlow` (04 §5).

use faraday_kernel::{
    CancelOffer, Flow, FlowMsg, Line, Loss, Onward, Reach, Show, StepFlow, View, Width, Worded,
};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, Head, HeadTone, SheetModel};
use faraday_organisms::{
    BODY_M, ButtonModel, ButtonsModel, FlowText, HoldModel, HoldTone, Offered, Pressed, Shown,
    Style, Ui,
};
use faraday_port::values::Anchor;
use faraday_templates::flow::{self, ChoiceRow, ChoicesSheet, FlowModel, FlowWords, SubRow};
use faraday_text::Text;

use crate::help::offer;
use crate::stages::{Page, Present};

/// What only the flow can say: written in its present module.
pub trait ShowFlow: StepFlow
where
    <Self as StepFlow>::Own: From<<Self as ShowFlow>::Press>,
{
    /// What a press on the flow's own controls sends.
    type Press: Pressed;

    /// The title of the given step.
    fn title(&self, s: Self::Step, show: &Show<'_>) -> Line;

    /// The question on the Cancel sheet, in the flow's own words ("Cancel making this wallet?");
    /// the sheet asks the generic question where the flow words none.
    fn cancel_question(&self, show: &Show<'_>) -> &'static str {
        show.strings().flow_cancel_this
    }

    /// The word on the container's Continue where the step has one; the step names its own
    /// where the specification does (Spend's signers count).
    fn onward_label(&self, _at: Self::Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        show.strings().flow_continue
    }

    /// The word on the Continue where it carries a value (Vanity's "Search for {prefix}"); the
    /// step's `onward_label` stands where this says none.
    fn onward_text(&self, _at: Self::Step, _view: &View<'_>, _show: &Show<'_>) -> Option<Text> {
        None
    }

    /// Whether the step's onward act is a hold (DESIGN §2 principle 7: signing from a vault,
    /// deleting, writing a secret without encryption...). The container then draws its button as
    /// the hold control in the button's place, worded by `onward_label`, and the runner moves on
    /// only when the hold completes: a tap or a key sends nothing (V31).
    fn onward_held(&self, _at: Self::Step, _view: &View<'_>, _show: &Show<'_>) -> bool {
        false
    }

    /// Whether the step is read to its end before it moves on (Spend's review: the fee, every
    /// recipient, every warning). On the small panel the container then keeps the forward action
    /// back while the card's end is out of view: the foot reads **Scroll to the end** and scrolls
    /// a view down. The wide layout draws the forward action at the card's end, after it all.
    fn read_to_end(&self, _at: Self::Step) -> bool {
        false
    }

    /// A second action the step keeps at its foot beside Continue (Material 3's card and dialog
    /// actions: a text button before the filled one), with its press: Back up's **Keep the words
    /// only** after three scans of a SeedQR copy without a match. The container draws it in the
    /// forward action's row, on the card's end and in the small panel's pin bar, and alone where
    /// the step has no Continue. A step whose onward act is a hold declares none: the hold stands
    /// alone, so nothing pressed beside it is taken for it.
    fn onward_beside(
        &self,
        _at: Self::Step,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<(&'static str, <Self as ShowFlow>::Press)> {
        None
    }

    /// What Back does where it stays on the open step, in place of the step before's name: none
    /// where it goes back.
    fn back_says(&self) -> Option<&'static str> {
        None
    }

    /// One line of Your choices: never a secret (`Answer: Public`).
    fn choice(&self, a: &Self::Answer, show: &Show<'_>) -> ChoiceLine;

    /// The current step's card: the content organism's blocks.
    fn card<'s>(
        &'s self,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Content<'s, FlowPress<Self::Step, <Self as ShowFlow>::Press>>;

    /// The chip at the card's head: the wallet the flow is on, a press where it opens that
    /// wallet. The template draws none where the pair stands and `lead` is given.
    fn chip(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<ChipLine<<Self as ShowFlow>::Press>> {
        None
    }

    /// A notice the flow opens over its card, with its one action (Create's BIP-85 child seed
    /// notice, F166). The template places it as the flow's dialog, where Cancel's question does
    /// not stand; the action's press and closing the dialog send the flow's own press.
    fn notice_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<NoticeLine<<Self as ShowFlow>::Press>> {
        None
    }

    /// The register sheet the flow has open over its card (`docs/SPEND-FROM-BACKUP.md` §8,
    /// Spend's **Register this wallet**): the wallet's shape, its readings, the name, the refusal
    /// of the last hold and the keys with their ticks, with the flow's presses for each. The
    /// template places it as the flow's dialog, drawn as the wallet confirmation sheet
    /// (`crate::confirm`), where Cancel's question and a confirmation sheet do not stand; the
    /// flow draws none of it.
    fn register_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<RegisterLine<'_, <Self as ShowFlow>::Press>> {
        None
    }

    /// The wallet the session held back for its confirmation sheet (F254, F132), with the
    /// flow's presses for the sheet's hold and its Cancel. The template places the sheet as the
    /// flow's dialog, where Cancel's question does not stand; the flow draws none of it.
    fn confirm_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<ConfirmLine<'_, <Self as ShowFlow>::Press>> {
        None
    }

    /// The Coldcard export of two accounts the flow holds for the account sheet (**Which
    /// account?**), with the flow's presses for a choice and for Cancel. The template places the
    /// sheet as the flow's dialog, where Cancel's question does not stand; the flow draws none of
    /// it ([`crate::account`] is the one that reads such a file and draws the sheet).
    fn account_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<AccountLine<'_, <Self as ShowFlow>::Press>> {
        None
    }

    /// The seeds a save into a vault waits on, each with what its record may leave out
    /// (`docs/VAULT.md` §7), with the flow's presses for a tick, Save and Cancel. The template
    /// places the sheet as the flow's dialog ([`crate::keep`]); the flow draws none of it.
    fn keep_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<KeepLine<'_, <Self as ShowFlow>::Press>> {
        None
    }

    /// A secret file the flow saves unencrypted once the person holds for it (F129). The template places
    /// **Save without encryption?** as the flow's dialog ([`crate::plain_sheet`]); the flow draws none
    /// of it.
    fn plain_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<PlainLine<<Self as ShowFlow>::Press>> {
        None
    }

    /// The next things a person would do from the flow's end card (Back up this wallet, Make
    /// another, Wallets), each a label and the flow's own press. The template draws them under the
    /// card's blocks, all secondary, since the container's Done is the step's one primary
    /// (FLOW-CONTAINER §7); no card draws a way on of its own.
    fn ways_on(
        &self,
        _at: Self::Step,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Vec<(&'static str, <Self as ShowFlow>::Press)> {
        Vec::new()
    }

    /// The ways on whose label carries a value ("Unlock {vault}"), before those of
    /// [`ShowFlow::ways_on`] and drawn as they are.
    fn ways_named(
        &self,
        _at: Self::Step,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Vec<(Text, <Self as ShowFlow>::Press)> {
        Vec::new()
    }

    /// What the open step could not do, in the error role (a make the session refused, a path
    /// that is not one): the step's own refusal. The template stands it at the step's foot, as it
    /// does the refusal of a press (§12.6.2), where the runner holds none: a card never draws one.
    /// A field's own refusal stays under its field (`FieldModel::error`).
    fn failure(&self, _view: &View<'_>, _show: &Show<'_>) -> Option<Line> {
        None
    }

    /// The line under the chip, with a primary bar at its left (Sign a transaction's sequence).
    fn note(&self, _view: &View<'_>, _show: &Show<'_>) -> Option<Line> {
        None
    }

    /// The wallet the flow is on as Your choices' first row, where the pair stands.
    fn lead(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<LeadLine<<Self as ShowFlow>::Press>> {
        None
    }

    /// The steps before step 1, each read by its title alone in Your choices.
    fn heads(&self, _show: &Show<'_>) -> Vec<Line> {
        Vec::new()
    }

    /// The flow's own page title, which the container's heading carries before the step count.
    fn page_title(&self, _show: &Show<'_>) -> Option<Text> {
        None
    }

    /// Which of its faces step `at` shows, where one step stands for several screens in turn (Back
    /// up's quick paper backup, then its board): a face of its own is a card of its own, which
    /// opens at its top as a step opened does (FLOW-CONTAINER §1, a tall card). Most steps have
    /// one: 0.
    fn face(&self, _at: Self::Step) -> u16 {
        0
    }

    /// The step whose row stands for `step` in Your choices: its own where it has a row, another's
    /// where one row stands for several steps (the rows of the others are not drawn, and the
    /// row opens that step).
    fn row_of(&self, step: Self::Step) -> Self::Step {
        step
    }

    /// Whether `step` counts in the heading's "Step 2 of 3": a question of a flow run inside
    /// this one (F351 point 7: Check a seed against it's Seed and Passphrase) does not, and reads
    /// as the main step it stands under.
    fn counted(&self, _step: Self::Step) -> bool {
        true
    }

    /// The step the bar's way back from `at` is named after: the step before it in `steps`, where
    /// the flow names no other (Back up's items name the checklist). None: the page's own way back.
    fn before(&self, at: Self::Step, steps: &[Self::Step]) -> Option<Self::Step> {
        let n = steps.iter().position(|s| *s == at)?;
        steps.get(n.checked_sub(1)?).copied()
    }

    /// Rows under `step`'s own in Your choices (keys under Signers, a made key under its slot), each
    /// opening that step or sending its own press.
    fn rows_under(
        &self,
        _step: Self::Step,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Vec<KeyLine<Self::Press>> {
        Vec::new()
    }

    /// Addresses under `step`'s own row in Your choices, before its keys (Sign a transaction's
    /// verified change under Transaction): each a label and the address whole, opening that step
    /// and taking no press while it is the open one.
    fn addresses_under(
        &self,
        _step: Self::Step,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Vec<AddressLine> {
        Vec::new()
    }

    /// Practice's aids of the step on show (`crate::aids`), which the frame stands in the host
    /// strip: a flow hands them here and never draws them in its card.
    fn aids<'s>(
        &'s self,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> crate::aids::Aids<'s, PressOf<Self>>
    where
        Self: Sized,
    {
        crate::aids::Aids::none()
    }

    /// What stands pinned at the foot of Your choices' pane.
    fn foot<'s>(
        &'s self,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> Option<Content<'s, FlowPress<Self::Step, <Self as ShowFlow>::Press>>> {
        None
    }

    /// What the last step gives to take away: its files with their receipt, the code and the one
    /// button that writes them, declared as data. The template places it in the pane in place
    /// of Your choices, and under the card where no pane stands.
    fn take<'s>(
        &'s self,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> Option<flow::Take<'s, FlowPress<Self::Step, <Self as ShowFlow>::Press>>> {
        None
    }

    /// What the open step takes of what the session holds (04 §12.6.10): `None`, the default,
    /// where the step takes nothing loaded. The flow declares; the fill builds the rows, in the
    /// pane's order, and the template draws them in the pane's place or in the card.
    fn pick<'s>(
        &'s self,
        _at: Self::Step,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> Option<crate::pick::PickDecl<'s, <Self as ShowFlow>::Press>> {
        None
    }

    /// What stands under Your choices' rows.
    fn under<'s>(
        &'s self,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> Option<Content<'s, FlowPress<Self::Step, <Self as ShowFlow>::Press>>> {
        None
    }

    /// A sheet the flow holds open over its card: its head, what it holds and the press of its
    /// way out (New key's BIP-39 list, open at a word of the key being made). The fill places it
    /// as a dialog with Close at its foot; a press beside it closes it too.
    fn sheet<'s>(
        &'s self,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> Option<FlowSheet<'s, Self::Step, <Self as ShowFlow>::Press>> {
        None
    }

    /// A question the flow waits on, drawn over its card as a basic dialog where the Cancel
    /// sheet stands (BIP-85's "Record it as a child seed?").
    fn question(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<Question<<Self as ShowFlow>::Press>> {
        None
    }
}

/// A sheet a flow holds open over its card: what the fill places as a dialog.
pub struct FlowSheet<'s, S, P> {
    /// The sheet's head.
    pub head: &'static str,
    /// What it holds.
    pub body: Content<'s, FlowPress<S, P>>,
    /// Its way out: Close, a press beside it, Back and Escape.
    pub close: P,
    /// Which opening of the sheet this is: what it holds scrolls apart for each, so each
    /// opening starts at its top.
    pub opening: u32,
}

/// A question a flow asks over its card: what the fill places as a basic dialog. Its answers
/// stand alike, so none is the default; a press beside it sends `close`.
pub struct Question<P> {
    /// The question, filled with what it is about where it names it.
    pub head: Line,
    /// What each answer does, one paragraph each.
    pub lines: Vec<Text>,
    /// Each answer's label and press, in order.
    pub answers: Vec<(&'static str, P)>,
    /// What a press beside the dialog sends: the question put away unanswered.
    pub close: P,
}

impl<P: Clone> Question<P> {
    /// The question as a basic dialog, each press sent as `own` makes it: the one place it is
    /// laid out, for a flow's card and for a sheet that asks.
    #[must_use]
    pub fn dialog<'s, Q: Clone>(self, own: impl Fn(P) -> Q) -> DialogModel<'s, Q> {
        let close = own(self.close);
        DialogModel {
            sheet: SheetModel {
                head: None,
                body: Content(
                    core::iter::once(Block::Headline(shown(self.head)))
                        .chain(self.lines.into_iter().map(|line| {
                            Block::Para(FlowText {
                                runs: vec![(Shown::made(line), false)],
                                role: BODY_M,
                            })
                        }))
                        .collect(),
                ),
                foot: ButtonsModel::row(
                    self.answers
                        .into_iter()
                        .map(|(label, press)| ButtonModel {
                            label: Shown::plain(label),
                            style: Style::Text,
                            offered: Offered::Yes(own(press)),
                            chosen: false,
                            icon: None,
                        })
                        .collect(),
                ),
                beside: Some(close.clone()),
                close: faraday_organisms::Close::Press(close),
                scroll: Anchor {
                    scope: "flow question",
                    n: 0,
                },
            },
            want: 0.0,
        }
    }
}

/// One line of Your choices, worded: the answer, and the face it is set in.
pub struct ChoiceLine {
    /// The answer.
    pub line: Line,
    /// The answer is data: set in the mono face.
    pub mono: bool,
    /// The answer is an address: drawn whole in the narrow form, the row growing.
    pub address: bool,
    /// The answer wraps where it does not fit, the row growing, where cutting it would drop what
    /// it says (`main`'s `wrap_closed`).
    pub wrap: bool,
}

impl ChoiceLine {
    /// An answer in the body face.
    pub fn plain(line: Line) -> Self {
        Self {
            line,
            mono: false,
            address: false,
            wrap: false,
        }
    }

    /// An answer in the body face that wraps rather than being cut: its end says what is so
    /// (Check a signer's "changed or no longer in Files").
    pub fn wrapped(line: Line) -> Self {
        Self {
            line,
            mono: false,
            address: false,
            wrap: true,
        }
    }

    /// An answer that is data (a transaction id, a fingerprint): the mono face.
    pub fn mono(line: Line) -> Self {
        Self {
            line,
            mono: true,
            address: false,
            wrap: false,
        }
    }

    /// An answer that is an address: whole, in groups of four, never cut.
    pub fn address(line: Line) -> Self {
        Self {
            line,
            mono: true,
            address: true,
            wrap: false,
        }
    }
}

/// A key under a step's row in Your choices: its fingerprint, its name and its mark.
pub struct KeyLine<P> {
    /// The fingerprint, eight hex digits.
    pub fingerprint: Line,
    /// The name, cut to fit; left out where it could read as the mark.
    pub name: Line,
    /// "Signs here" or "Signed", where the key is one of these.
    pub mark: Option<Line>,
    /// The flow's own press the row sends (a made key's row reopens its question); none: the row
    /// opens the step it is under, and takes no press while that step is the open one.
    pub press: Option<P>,
}

/// An address under a step's row in Your choices: what it is, over the address drawn whole in the
/// narrow form (a verified change output with its path, under Sign a transaction's Transaction).
pub struct AddressLine {
    /// What the address is, with its path ("Change 1/0").
    pub label: Line,
    /// The address, whole: never cut, the row growing in height.
    pub address: Line,
}

/// The chip at the card's head: its label, and the flow's own press it sends, none for a chip
/// that only says.
pub struct ChipLine<P> {
    /// The text shown.
    pub label: Line,
    /// What a press on it sends.
    pub press: Option<P>,
}

/// A notice over the card: its head, its text and its one action, with the flow's own press
/// that action (and closing the notice) sends.
pub struct NoticeLine<P> {
    /// The notice's head.
    pub head: &'static str,
    /// The notice's text.
    pub body: Text,
    /// The action's label.
    pub action: &'static str,
    /// What the action sends.
    pub press: P,
}

/// The wallet confirmation sheet a flow declares: the wallet held back, and the flow's own
/// presses its hold and its Cancel (and closing the sheet) send.
pub struct ConfirmLine<'a, P> {
    /// The wallet held back, with its rows worked out.
    pub sheet: &'a crate::confirm::WalletConfirm,
    /// What the hold sends.
    pub hold: P,
    /// What Cancel and closing the sheet send.
    pub cancel: P,
    /// The keys the person may tick on the sheet (Check a multisig setup's, F286): which are
    /// ticked, and the press that ticks the key at a place. None where the flow keeps no ticks.
    pub ticks: Option<ConfirmTicks<'a, P>>,
}

/// What a flow's confirmation sheet needs to draw the keys with their ticks.
pub struct ConfirmTicks<'a, P> {
    /// One flag per key: whether the person ticked it.
    pub ticked: &'a [bool],
    /// The press that ticks the key at a place.
    pub press: fn(usize) -> P,
}

/// The register sheet a flow declares (`main`'s `register::sheet`): what it says, worded by the
/// flow, and the flow's own presses. Nothing here is a secret: the name is a wallet's.
pub struct RegisterLine<'a, P> {
    /// The wallet's shape: "2 of 3, P2WSH, sorted".
    pub shape: Text,
    /// Where the spend cannot tell `sortedmulti` from `multi`: the reading chosen (0 sorted, 1 in
    /// the PSBT's order) and what a press of each sends, sorted first.
    pub readings: Option<(usize, [P; 2])>,
    /// The name as typed, the text-field part's.
    pub name: faraday_text_field::Read<'a>,
    /// Typing goes to the name.
    pub typing: bool,
    /// What a press on the name's box sends: typing goes to it.
    pub field: P,
    /// What a press on the name's words sends: the caret goes where it landed.
    pub placed: fn(faraday_text_field::Press) -> P,
    /// What a key typed in the name sends.
    pub key: fn(faraday_port::values::Typed) -> P,
    /// Why the last hold registered nothing, worded.
    pub refused: Option<Text>,
    /// The keys of the wallet the reading writes, each with the press that ticks it, and its
    /// descriptor checksum; none where the descriptor does not read as a wallet.
    pub keys: Option<(Vec<crate::key_block::KeyEntry<P>>, Text)>,
    /// What the hold sends: it registers.
    pub hold: P,
    /// What Cancel and closing the sheet send.
    pub cancel: P,
}

/// The account sheet a flow declares: the export held and the flow's own presses a choice of an
/// account and its Cancel (and closing the sheet) send.
pub struct AccountLine<'a, P> {
    /// The export of two accounts the flow waits on.
    pub ask: &'a crate::account::AccountAsk,
    /// What a choice of an account sends.
    pub choose: fn(crate::account::Account) -> P,
    /// What Cancel and closing the sheet send.
    pub cancel: P,
}

/// The sheet a flow declares before seeds are saved into a vault: what their records keep.
pub struct KeepLine<'a, P> {
    /// The seeds asked about.
    pub asks: &'a [crate::keep::KeepAsk],
    /// The name of the vault they go into.
    pub into: Text,
    /// What a tick sends: the seed's place in `asks`, and the field's in its `keeps`.
    pub tick: fn(usize, usize) -> P,
    /// What Save sends.
    pub save: P,
    /// What Cancel and closing the sheet send.
    pub cancel: P,
}

/// A secret file about to be saved unencrypted, with the flow's presses.
pub struct PlainLine<P> {
    /// What goes where.
    pub plain: faraday_kernel::Plain,
    /// What the hold held to its end sends.
    pub hold: P,
    /// What Cancel and closing the sheet send.
    pub cancel: P,
}

/// The lead row of Your choices: a title over an answer, and the flow's own press a row on it
/// sends, none for a row that only says.
pub struct LeadLine<P> {
    /// The row's title.
    pub title: Line,
    /// The row's answer.
    pub answer: Line,
    /// What a press on the row sends.
    pub press: Option<P>,
}

/// What only the flow container can make: it stands in `FlowPress::Forward`, so no page can build
/// a Continue of its own (A42; a card holds `FlowPress::Own` and the like, never this).
///
/// A feature cannot build a Forward, with or without a value to put in it:
///
/// ```compile_fail
/// let _ = faraday_present::FlowPress::<(), ()>::Forward(());
/// ```
///
/// ```compile_fail
/// let _ = faraday_present::flow::Seal(());
/// ```
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seal(());

impl Seal {
    fn drawn() -> Seal {
        Seal(())
    }
}

impl<S, P> FlowPress<S, P> {
    /// The Continue the container draws, for a test to find among the drawn hits and press. Only
    /// a test builds it (`test-support` is on for dev-dependencies alone); a page never does (A42).
    #[cfg(any(test, feature = "test-support"))]
    pub fn continue_hit() -> Self {
        FlowPress::Forward(Seal::drawn())
    }
}

/// A step flow's presses.
#[derive(Clone, PartialEq, Pressed)]
pub enum FlowPress<S, P> {
    /// The container's Continue. Holds a `Seal` only this crate can make, so a card cannot build it.
    Forward(Seal),
    /// Go back.
    Back,
    /// Go forward again after a refusal.
    ForwardAgain,
    /// Open the given step from Your choices.
    Open(S),
    /// Ask to cancel.
    Cancel,
    /// Confirm the cancel.
    CancelSure,
    /// Decline the cancel.
    CancelNot,
    /// Confirm the move that clears work.
    ClearSure,
    /// Decline the move that clears work.
    ClearNot,
    /// Open the sheet of Your choices from the bar's button.
    ChoicesOpen,
    /// Shut the sheet of Your choices.
    ChoicesClose,
    /// Scroll the card named a view down, in place of Continue.
    ReadOn(Anchor),
    /// One of the flow's own presses.
    Own(P),
}

impl<S, M: From<P>, P> From<FlowPress<S, P>> for FlowMsg<S, M> {
    fn from(press: FlowPress<S, P>) -> Self {
        match press {
            FlowPress::Forward(_) => FlowMsg::Forward,
            FlowPress::Back => FlowMsg::Back,
            FlowPress::ForwardAgain => FlowMsg::ForwardAgain,
            FlowPress::Open(step) => FlowMsg::Open(step),
            FlowPress::Cancel => FlowMsg::Cancel,
            FlowPress::CancelSure => FlowMsg::CancelSure,
            FlowPress::CancelNot => FlowMsg::CancelNot,
            FlowPress::ClearSure => FlowMsg::ClearSure,
            FlowPress::ClearNot => FlowMsg::ClearNot,
            FlowPress::ChoicesOpen => FlowMsg::ChoicesOpen,
            FlowPress::ChoicesClose => FlowMsg::ChoicesClose,
            FlowPress::ReadOn(card) => FlowMsg::ReadOn(card),
            FlowPress::Own(own) => FlowMsg::Own(own.into()),
        }
    }
}

/// The press of a flow's step, or of the flow itself.
pub type PressOf<F> = FlowPress<<F as StepFlow>::Step, <F as ShowFlow>::Press>;

impl<F: ShowFlow> Present for F
where
    <F as StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    type Model<'s>
        = FlowModel<'s, PressOf<F>>
    where
        Self: 's;

    fn present<'s>(s: &'s Flow<F>, view: &View<'s>, show: &Show<'s>) -> Self::Model<'s> {
        fill(s, view, show)
    }

    /// The aids its [`ShowFlow::aids`] handed, carried in its model.
    fn aids<'s>(
        model: &Self::Model<'s>,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> crate::aids::Aids<'s, <Self as Page>::Press>
    where
        Self: Page,
    {
        flow_aids::<F>(model)
    }
}

/// A step flow's aids in its page's press: outside the method above, whose `Self: Page` bound
/// keeps the compiler from seeing that its model and press are the flow's own.
fn flow_aids<'s, F: ShowFlow + 's>(
    model: &<F as Present>::Model<'s>,
) -> crate::aids::Aids<'s, <F as Page>::Press>
where
    <F as StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    crate::aids::Aids::flow(model)
}

impl<F: ShowFlow> Page for F
where
    <F as StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    type Press = PressOf<F>;

    /// The step-flow template.
    fn draw(model: &Self::Model<'_>, ui: &mut Ui<'_, PressOf<F>>) {
        flow::draw(model, ui);
    }
}

/// The onward hold's place in the motion store (K10).
const ONWARD_HOLD: Anchor = Anchor {
    scope: "flow onward",
    n: 0,
};

/// The word on the step's Continue: its filled text where it has one, else its label.
fn onward_shown<'s, F: ShowFlow>(
    inner: &F,
    at: F::Step,
    view: &View<'_>,
    show: &Show<'s>,
) -> Shown<'s>
where
    <F as StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    match inner.onward_text(at, view, show) {
        Some(text) => Shown::made(text),
        None => Shown::plain(inner.onward_label(at, view, show)),
    }
}

/// The step's pick as the fill builds it, from the step's own state, for a feature's tests: the
/// press of each row as the flow's gate offers it.
#[cfg(feature = "test-support")]
pub(crate) fn pick_of<'s, F: ShowFlow>(
    inner: &'s F,
    at: F::Step,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<flow::Pick<'s, PressOf<F>>>
where
    <F as StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    let decl = inner.pick(at, view, show)?;
    let own = |press: <F as ShowFlow>::Press| match <F as StepFlow>::refuses(
        inner,
        &press.clone().into(),
        view,
    ) {
        None => Offered::Yes(FlowPress::Own(press)),
        Some(why) => Offered::Refused(FlowPress::Own(press), crate::help::refused(&why)),
    };
    Some(crate::pick::build(decl, view, show, &own, FlowPress::Own))
}

/// The register sheet as the fill places it, each press offered by the flow's own refusals (the
/// fill puts the flow's gate on them too). Private to the crate: outside it only a test reaches
/// it, through the `test-support` wrapper in `lib.rs`.
#[cfg(feature = "test-support")]
pub(crate) fn register_sheet_of<'s, F: ShowFlow>(
    inner: &'s F,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<DialogModel<'s, PressOf<F>>>
where
    <F as StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    let line = inner.register_line(view, show)?;
    let own = |press: <F as ShowFlow>::Press| match <F as StepFlow>::refuses(
        inner,
        &press.clone().into(),
        view,
    ) {
        None => Offered::Yes(FlowPress::Own(press)),
        Some(why) => Offered::Refused(FlowPress::Own(press), crate::help::refused(&why)),
    };
    Some(register_dialog::<F>(line, view, show.strings(), &own))
}

/// The step's Continue as the container draws it, from the step's own state: none for a step of
/// one choice, live where `forward` would accept, refused with its reason otherwise. (`fill`
/// puts the flow's own gate on it too, so it is refused while a step runs.) A feature's tests
/// read the button here, the one place it is made. Private to the crate: outside it only a test
/// reaches it, through the `test-support` wrapper in `lib.rs`.
pub(crate) fn onward_button<'s, F: ShowFlow>(
    inner: &F,
    view: &View<'_>,
    show: &Show<'s>,
) -> Option<ButtonModel<'s, PressOf<F>>>
where
    <F as StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    let offered = match inner.onward(view) {
        Onward::Hidden => return None,
        Onward::Ready => Offered::Yes(FlowPress::Forward(Seal::drawn())),
        Onward::Refused(why) => Offered::Refused(
            FlowPress::Forward(Seal::drawn()),
            crate::help::refused(&why),
        ),
    };
    Some(ButtonModel {
        label: onward_shown(inner, inner.at(), view, show),
        style: Style::Filled,
        offered,
        chosen: false,
        icon: None,
    })
}

/// The dialog a flow asks before it does what loses the person's work: its question over the
/// line naming the loss, and two buttons, the first (Text) keeping the person where they are, the
/// second (Filled) going on. Both asks (cancel the flow, go back over work) are this one.
fn ask_dialog<'s, P: Clone>(
    (question, line): (&'static str, Text),
    ((keep, keep_press), (go, go_press)): ((&'static str, P), (&'static str, P)),
    scroll: u32,
) -> DialogModel<'s, P> {
    let button = |label: &'static str, style: Style, press: P| ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(press),
        chosen: false,
        icon: None,
    };
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(vec![
                Block::Headline(Shown::plain(question)),
                Block::Para(FlowText {
                    runs: vec![(Shown::made(line), false)],
                    role: BODY_M,
                }),
            ]),
            foot: ButtonsModel::row(vec![
                button(keep, Style::Text, keep_press.clone()),
                button(go, Style::Filled, go_press),
            ]),
            beside: Some(keep_press.clone()),
            close: faraday_organisms::Close::Press(keep_press),
            scroll: Anchor {
                scope: "flow asking scroll",
                n: scroll,
            },
        },
        want: 0.0,
    }
}

/// Fills the step-flow template's model from `StepFlow` and `ShowFlow`, once, for every flow.
#[allow(
    clippy::disallowed_methods,
    reason = "V12, V27: this fill is the one caller of FlowModel::new and its with_* methods, and makes the flow's busy line"
)]
pub fn fill<'s, F: ShowFlow>(
    flow: &'s Flow<F>,
    view: &View<'s>,
    show: &Show<'s>,
) -> FlowModel<'s, PressOf<F>>
where
    <F as StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    let inner = flow.inner();
    let strings = show.strings();
    let at = inner.at();
    let steps = inner.steps();
    let place = steps.list.iter().position(|s| *s == at);
    // Only the main steps count: a nested question reads as the main step before it.
    let counted = |list: &[F::Step]| list.iter().filter(|s| inner.counted(**s)).count() as u64;
    let number = place.map_or(1, |n| counted(steps.list.get(..=n).unwrap_or(&[])).max(1));
    let total = counted(&steps.list);
    // A flow of one card known to be its only one reads by its title alone, and lists no rows
    // (Units).
    let alone = steps.known && steps.list.len() == 1;
    let heading = if alone {
        Shown::plain("")
    } else {
        let count = step_heading(strings, number, steps.known.then_some(total));
        match inner.page_title(show) {
            Some(title) => Shown::made(Text::fill(
                strings.flow_titled_step,
                &[title.as_str(), count.as_str()],
            )),
            None => Shown::made(count),
        }
    };
    let gate = |msg: FlowMsg<F::Step, F::Own>, press: PressOf<F>| {
        offer::<PressOf<F>, F>(flow, &msg, press, view)
    };
    let own = |press: <F as ShowFlow>::Press| {
        gate(FlowMsg::Own(press.clone().into()), FlowPress::Own(press))
    };
    let words = FlowWords {
        your_choices: Shown::plain(strings.flow_your_choices),
        cancel: Shown::plain(strings.flow_cancel),
        close: Shown::plain(strings.flow_choices_close),
    };
    let step = Anchor {
        scope: "flow step",
        n: place.map_or(0, |n| {
            u32::try_from(n)
                .unwrap_or(u32::from(u16::MAX))
                .min(u32::from(u16::MAX))
        }) | (u32::from(inner.face(at)) << 16),
    };
    let mut card = inner.card(view, show);
    let named = inner.ways_named(at, view, show).into_iter();
    let fixed = inner.ways_on(at, view, show).into_iter();
    let ways: Vec<_> = named
        .map(|(label, press)| (Shown::made(label), press))
        .chain(fixed.map(|(label, press)| (Shown::plain(label), press)))
        .map(|(label, press)| ButtonModel::new(label, Style::Tonal, own(press)))
        .collect();
    if !ways.is_empty() {
        card.0.push(Block::Buttons(ways));
    }
    let mut model = FlowModel::new(
        heading,
        shown(inner.title(at, show)),
        card,
        gate(FlowMsg::Back, FlowPress::Back),
        reach(inner, at),
        step,
        words,
    );
    // The bar's way back is named after the step before (FLOW-CONTAINER §2); the first step's
    // leaves the flow, named as the page's own.
    if let Some(words) = inner.back_says() {
        model = model.with_before(Shown::plain(words), Shown::plain(words));
    } else if let Some(before) = inner.before(at, &steps.list) {
        let link = crate::way_back(shown(inner.title(before, show)), (), show);
        model = model.with_before(link.name, link.phrase);
    }
    if let Offered::Yes(again) = gate(FlowMsg::ForwardAgain, FlowPress::ForwardAgain) {
        model = model.with_again(again);
    }
    // One row for each step, or for the several a row stands for: the first of them opens.
    let row_of = |s: F::Step| inner.row_of(s);
    let choices = steps
        .list
        .iter()
        .filter(|_| !alone)
        .filter(|&&s| row_of(s) == s)
        .map(|&s| {
            let line = inner.answer(s).map(|a| inner.choice(&a, show));
            let (answer, mono, address, wrap) = match line {
                Some(l) => (shown(l.line), l.mono, l.address, l.wrap),
                None => (
                    Shown::plain(strings.flow_not_chosen_yet),
                    false,
                    false,
                    false,
                ),
            };
            let open = s == at;
            // A row under the step's own opens the step, and takes no press while it is open.
            let opens = || {
                if open {
                    Offered::No
                } else {
                    gate(FlowMsg::Open(s), FlowPress::Open(s))
                }
            };
            let addresses = inner
                .addresses_under(s, view, show)
                .into_iter()
                .map(|a| SubRow {
                    fingerprint: Shown::plain(""),
                    name: shown(a.label),
                    mark: None,
                    address: Some(shown(a.address)),
                    offered: opens(),
                });
            let keys = inner.rows_under(s, view, show).into_iter().map(|k| SubRow {
                fingerprint: shown(k.fingerprint),
                name: shown(k.name),
                mark: k.mark.map(shown),
                address: None,
                // Their own press where the flow gives one; else they open the step.
                offered: match k.press {
                    Some(p) => own(p),
                    None => opens(),
                },
            });
            ChoiceRow {
                title: shown(inner.title(s, show)),
                answer,
                offered: gate(FlowMsg::Open(s), FlowPress::Open(s)),
                current: open || row_of(at) == s,
                mono,
                address,
                wrap,
                subs: addresses.chain(keys).collect(),
            }
        })
        .collect();
    model = model.with_choices(choices);
    model = model.with_pane(flow.pane());
    if let Some(chip) = inner.chip(view, show) {
        model = model.with_chip(flow::Chip {
            label: shown(chip.label),
            offered: chip.press.map(own),
        });
    }
    if let Some(note) = inner.note(view, show) {
        model = model.with_note(shown(note));
    }
    if let Some(lead) = inner.lead(view, show) {
        model = model.with_lead(ChoiceRow {
            title: shown(lead.title),
            answer: shown(lead.answer),
            offered: lead.press.map_or(Offered::No, own),
            current: false,
            mono: false,
            address: false,
            wrap: false,
            subs: Vec::new(),
        });
    }
    let heads = inner.heads(show);
    if !heads.is_empty() {
        model = model.with_heads(heads.into_iter().map(shown).collect());
    }
    if let Some(under) = inner.under(view, show) {
        model = model.with_under(under);
    }
    if let Some(foot) = inner.foot(view, show) {
        model = model.with_foot(foot);
    }
    if let Some(take) = inner.take(view, show) {
        model = model.with_take(take);
    }
    if let Some(decl) = inner.pick(at, view, show) {
        model = model.with_pick(crate::pick::build(decl, view, show, &own, FlowPress::Own));
    }
    model = model.with_choices_sheet(ChoicesSheet {
        open: flow.choices_open(),
        show: FlowPress::ChoicesOpen,
        hide: FlowPress::ChoicesClose,
    });
    let held = inner.onward_held(at, view, show);
    // The step's second action at its foot, a text button before Continue; none beside a hold.
    let beside = inner
        .onward_beside(at, view, show)
        .filter(|_| !held)
        .map(|(label, press)| ButtonModel {
            label: Shown::plain(label),
            style: Style::Text,
            offered: own(press),
            chosen: false,
            icon: None,
        });
    let mut row: Vec<ButtonModel<'s, PressOf<F>>> = beside.into_iter().collect();
    if let Some(mut button) = onward_button(inner, view, show) {
        // The step's own Continue (drawn refused with the step's reason; the press still reaches
        // `forward`, whose refusal fills the foot), unless the flow's gate refuses it first.
        if let other @ (Offered::Refused(..) | Offered::No) =
            gate(FlowMsg::Forward, FlowPress::Forward(Seal::drawn()))
        {
            button.offered = other;
        }
        if held {
            model = model.with_forward_hold(HoldModel {
                label: button.label,
                tone: HoldTone::Primary,
                id: ONWARD_HOLD,
                offered: button.offered,
            });
        } else {
            row.push(button);
        }
    }
    if !row.is_empty() {
        model = model.with_forward(ButtonsModel::row(row));
    }
    if inner.read_to_end(at) {
        model = model.with_read_to_end(Shown::plain(strings.step_scroll_to_end), FlowPress::ReadOn);
    }
    if inner.cancel() != CancelOffer::NotOffered {
        model = model.with_cancel(gate(FlowMsg::Cancel, FlowPress::Cancel));
    }
    if let Some(loss) = flow.asking() {
        model = model.with_asking(Box::new(ask_dialog(
            (inner.cancel_question(show), cancel_line(strings, loss)),
            (
                (strings.flow_keep_going, FlowPress::CancelNot),
                (strings.flow_cancel_the_flow, FlowPress::CancelSure),
            ),
            0,
        )));
    } else if let Some(loss) = flow.clearing() {
        // A Back or a row that would clear work asks first, naming it (F351 point 8).
        model = model.with_asking(Box::new(ask_dialog(
            (
                strings.flow_clears_question,
                Text::fill(strings.flow_clears_line, &[loss.words(strings)]),
            ),
            (
                (strings.flow_keep_going, FlowPress::ClearNot),
                (strings.flow_go_back, FlowPress::ClearSure),
            ),
            1,
        )));
    } else if let Some(line) = inner.confirm_line(view, show) {
        // The sheet is modal: the flow refuses every other press while it stands.
        let ticks = line.ticks.map(|t| {
            let press = t.press;
            (t.ticked, move |i| own(press(i)))
        });
        model = model.with_asking(Box::new(crate::confirm::dialog_ticked(
            (line.sheet, (1, 1)),
            strings,
            own(line.hold),
            FlowPress::Own(line.cancel),
            ticks,
        )));
    } else if let Some(line) = inner.register_line(view, show) {
        // The sheet is modal: the flow refuses every other press while it stands.
        model = model.with_asking(Box::new(register_dialog::<F>(line, view, strings, &own)));
    } else if let Some(line) = inner.account_line(view, show) {
        // The sheet is modal: the flow refuses every other press while it stands.
        let enabled = matches!(
            own((line.choose)(crate::account::Account::SingleSig)),
            Offered::Yes(_)
        );
        let choose = line.choose;
        model = model.with_asking(Box::new(crate::account::dialog(
            line.ask,
            strings,
            (move |a| FlowPress::Own(choose(a)), enabled),
            FlowPress::Own(line.cancel),
        )));
    } else if let Some(line) = inner.keep_line(view, show) {
        model = model.with_asking(Box::new(crate::keep::dialog(
            line.asks.iter().map(|a| (&a.label, a.keeps.as_slice())),
            &line.into,
            strings,
            |i, k| own((line.tick)(i, k)),
            (own(line.save), FlowPress::Own(line.cancel)),
        )));
    } else if let Some(line) = inner.plain_line(view, show) {
        model = model.with_asking(Box::new(crate::plain_sheet::plain_sheet(
            &line.plain,
            view,
            crate::plain_sheet::PlainPresses {
                hold: FlowPress::Own(line.hold),
                cancel: FlowPress::Own(line.cancel),
                vault: None,
                id: Anchor {
                    scope: "flow plain hold",
                    n: 0,
                },
                scroll: Anchor {
                    scope: "flow plain",
                    n: 0,
                },
            },
        )));
    } else if let Some(q) = inner.question(view, show) {
        model = model.with_asking(Box::new(q.dialog(FlowPress::Own)));
    } else if let Some(notice) = inner.notice_line(view, show) {
        let press = FlowPress::Own(notice.press.clone());
        model = model.with_asking(Box::new(DialogModel {
            sheet: SheetModel {
                head: None,
                body: Content(vec![
                    Block::Headline(Shown::plain(notice.head)),
                    Block::Para(FlowText {
                        runs: vec![(Shown::made(notice.body), false)],
                        role: BODY_M,
                    }),
                ]),
                foot: ButtonsModel::row(vec![ButtonModel {
                    label: Shown::plain(notice.action),
                    style: Style::Filled,
                    offered: own(notice.press),
                    chosen: false,
                    icon: None,
                }]),
                beside: Some(press.clone()),
                close: faraday_organisms::Close::Press(press),
                scroll: Anchor {
                    scope: "flow notice",
                    n: 0,
                },
            },
            want: 0.0,
        }));
    } else if let Some(sheet) = inner.sheet(view, show) {
        let close = FlowPress::Own(sheet.close.clone());
        model = model.with_asking(Box::new(DialogModel {
            sheet: SheetModel {
                // The sheet's head: its icon and title, as every sheet's.
                head: Some(Head {
                    icon: faraday_organisms::Icon::List.into(),
                    tone: HeadTone::Plain.paint(),
                    title: Shown::plain(sheet.head),
                }),
                body: sheet.body,
                foot: ButtonsModel::row(vec![ButtonModel {
                    label: Shown::plain(strings.flow_choices_close),
                    style: Style::Text,
                    offered: own(sheet.close),
                    chosen: false,
                    icon: None,
                }]),
                beside: Some(close.clone()),
                close: faraday_organisms::Close::Press(close),
                scroll: Anchor {
                    scope: "flow sheet",
                    n: sheet.opening,
                },
            },
            want: 0.0,
        }));
    }
    if let Some(refusal) = flow.refused() {
        model = model.with_refused(shown(refusal.words(show)));
    } else if let Some(line) = inner.failure(view, show) {
        model = model.with_refused(shown(line));
    }
    // The busy line is the fill's (V27): the first running job of a kind the flow starts.
    if inner.running() || view.running.iter().any(|j| F::JOBS.contains(&j.kind)) {
        let line = view
            .running
            .iter()
            .filter(|j| F::JOBS.contains(&j.kind))
            .find_map(|j| crate::help::busy(view.running, j.kind, show));
        if let Some(busy) = line {
            model = model.with_busy(busy);
        }
    }
    // Practice's aids of the step, carried for the frame's host strip and never drawn here.
    model.with_aids(inner.aids(view, show).into_parts())
}

/// A worded line as the kit's text, owned where the line is made.
/// The register sheet of `line`, each of its presses the flow's own as the fill offers them
/// (`own`), drawn as the wallet confirmation sheet draws ([`crate::confirm::register_dialog`]).
fn register_dialog<'s, F: ShowFlow>(
    line: RegisterLine<'s, F::Press>,
    view: &View<'_>,
    strings: &'static faraday_strings::Strings,
    own: &dyn Fn(F::Press) -> Offered<PressOf<F>>,
) -> DialogModel<'s, PressOf<F>>
where
    <F as StepFlow>::Own: From<<F as ShowFlow>::Press>,
{
    let placed = line.placed;
    // Over the small panel's keyboard the field comes first.
    let typed = line.typing && crate::help::compact_window(view);
    let name = crate::help::text_field_model(
        &line.name,
        Some(Shown::plain(strings.register_name)),
        line.typing,
        own(line.field),
        move |p| FlowPress::Own(placed(p)),
        faraday_organisms::KeyFn::new(
            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Name),
            line.key,
        )
        .lifted(FlowPress::Own),
    );
    let keys = line.keys.map(|(keys, checksum)| {
        let keys = keys
            .into_iter()
            .map(|k| crate::key_block::KeyEntry {
                tick: match k.tick {
                    Offered::Yes(p) | Offered::Refused(p, _) => own(p),
                    Offered::No => Offered::No,
                },
                number: k.number,
                fingerprint: k.fingerprint,
                path: k.path,
                xpub: k.xpub,
                state: k.state,
            })
            .collect();
        (keys, checksum)
    });
    crate::confirm::register_dialog(
        crate::confirm::RegisterSheet {
            shape: (!typed).then_some(line.shape),
            readings: line
                .readings
                .filter(|_| !typed)
                .map(|(chosen, [sorted, in_order])| (chosen, [own(sorted), own(in_order)])),
            name,
            refused: line.refused,
            keys,
            hold: own(line.hold),
            cancel: FlowPress::Own(line.cancel),
        },
        strings,
    )
}

fn shown<'s>(line: Line) -> Shown<'s> {
    match line {
        Line::Fixed(text) => Shown::plain(text),
        Line::Filled(text) => Shown::made(text),
    }
}

/// The flow's reach, with the open step's width, as the template's.
fn reach<F: StepFlow>(inner: &F, at: F::Step) -> flow::Reach {
    match inner.reach() {
        Reach::Column => flow::Reach::Column,
        Reach::Wide(f) => flow::Reach::Wide(width(f(at))),
    }
}

/// The kernel's width as the template's.
fn width(w: Width) -> flow::Width {
    match w {
        Width::Column => flow::Width::Column,
        Width::Wide => flow::Width::Wide,
        Width::Full => flow::Width::Full,
    }
}

/// The Cancel sheet's line: the loss in the words its feature gave it.
pub(crate) fn cancel_line(strings: &faraday_strings::Strings, loss: Loss) -> Text {
    Text::fill(strings.flow_cancel_loses_line, &[loss.words(strings)])
}

/// "Step N of M" where the count is known, else "Step N".
pub(crate) fn step_heading(
    strings: &faraday_strings::Strings,
    number: u64,
    of: Option<u64>,
) -> Text {
    let n = Text::num(number);
    match of {
        Some(of) => Text::fill(
            strings.flow_step_count,
            &[n.as_str(), Text::num(of).as_str()],
        ),
        None => Text::fill(strings.flow_step_number, &[n.as_str()]),
    }
}

//! Lightning node key: from a loaded key (read the way ldk-node or Core Lightning's
//! `lightning-hsmtool generatehsm` reads its words) or from Core Lightning's English words typed
//! here (`main`'s `lightning/mod.rs`, `pane.rs`, `screen.rs`).
//!
//! A node's public key is public; its private key is a secret that is shown only once the device
//! check has cleared the press, and is gone after a lock. The aezeed and `hsm_secret` file
//! sources build stretch jobs, which rule A35 keeps in the shared owners; they are not here.

use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FactsChanged, FlowFx, Gate, Holds, Message,
    Notice, Onward, Public, StepFlow, Steps, View, Width, Wiped,
};
use faraday_keys::Reveal;
use faraday_keys::hsm_node::{NodeRefusal, WordsRefusal};
use faraday_keys::lightning::Node;
use faraday_pass_field::Kind;
use faraday_port::event::Key;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text_field::Rules;

use crate::Out;

/// The gate of Show: the device check answers it before the private key is on screen.
pub const SHOW_GATE: u32 = 3;

/// The most characters Core Lightning's words take: 24 words of the longest length and spaces.
const WORDS_MAX: usize = 250;

/// The card the flow is on.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum LightningStep {
    /// The Lightning keys flow's first step: where the node key comes from.
    Source,
    /// The Lightning keys flow's step for entering the seed words and passphrase.
    Words,
    /// The Lightning keys flow's last step: the node key.
    Node,
}

/// Where the node key comes from.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum NodeSource {
    /// A loaded key, read as ldk-node reads its seed.
    Key([u8; 4]),
    /// A loaded key, read as Core Lightning's `lightning-hsmtool generatehsm` reads its words.
    KeyCln([u8; 4]),
    /// Core Lightning's English words typed here.
    CoreLightning,
}

/// Lightning keys' state.
#[derive(AtLock)]
pub struct LightningFlow {
    #[lock(public)]
    at: LightningStep,
    #[lock(public)]
    source: Option<NodeSource>,
    /// The name of the key chosen, for the answer line.
    #[lock(session)]
    chosen: Option<Text>,
    /// Core Lightning's words, as typed.
    #[lock(typed)]
    words: faraday_text_field::State,
    /// The passphrase; empty is none.
    #[lock(typed)]
    pass: faraday_pass_field::State,
    /// Typing goes to the passphrase, not the words: the last box pressed.
    #[lock(public)]
    pass_focus: bool,
    /// The node key, once found.
    #[lock(typed)]
    node: Wiped<Option<Node>>,
    /// Why there is none.
    #[lock(session)]
    error: Option<Text>,
    /// The private key is on screen.
    #[lock(shown)]
    shown: Shown,
}

/// The flow's own messages.
#[derive(Message)]
pub enum LightningOwn {
    /// A source chosen: a key's row finds its node at once, Core Lightning's words go on to the
    /// words.
    Pick(NodeSource),
    /// A key or a press on the words' field. Withheld: it carries typed characters.
    #[withheld]
    Words(faraday_text_field::Msg),
    /// A key or a press on the passphrase. Withheld.
    #[withheld]
    Pass(faraday_pass_field::Msg),
    /// Read the words typed.
    Read,
    /// Show the private key: asks the device check.
    Show,
    /// The device check answered a gate.
    Cleared(Gate),
    /// Hide the private key.
    Hide,
    /// Another node: the sources again.
    Another,
}

/// The private key is on screen. Unlike a bare `bool`, hiding takes it off.
enum Shown {
    Hidden,
    On,
}

impl AtLock for Shown {
    fn holds(&self) -> Holds {
        Holds::secret(matches!(self, Shown::On))
    }

    fn hide(&mut self) {
        *self = Shown::Hidden;
    }

    fn at_lock(&mut self) {
        *self = Shown::Hidden;
    }
}

/// Why a press is refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum LightningRefusal {
    /// Practice shows no private key.
    Practice,
    /// A stick is in the way of keys.
    Stick,
    /// Show, with no node found.
    NoNode,
    /// The key has no BIP-39 seed, or is gone.
    ThisKey,
}

fn stick(view: &View<'_>) -> bool {
    let sticks = &view.facts.sticks;
    sticks.attached || !sticks.listed.is_empty()
}

fn node_gate() -> Gate {
    Gate::app(SHOW_GATE)
}

impl LightningFlow {
    pub(crate) fn new() -> LightningFlow {
        LightningFlow {
            at: LightningStep::Source,
            source: None,
            chosen: None,
            words: faraday_text_field::State::new(Rules::latin().capped(WORDS_MAX)),
            pass: faraday_pass_field::State::new(Kind::Lightning),
            pass_focus: false,
            node: Wiped::new(None, |n| Holds::secret(n.is_some()), |n| *n = None),
            error: None,
            shown: Shown::Hidden,
        }
    }

    /// The source of the node key picked on the first step, if any.
    pub fn source(&self) -> Option<NodeSource> {
        self.source
    }

    /// The state of the seed words field.
    pub fn words(&self) -> &faraday_text_field::State {
        &self.words
    }

    /// Typing goes to the passphrase, not the words.
    pub fn pass_focus(&self) -> bool {
        self.pass_focus
    }

    /// The state of the passphrase field.
    pub fn pass(&self) -> &faraday_pass_field::State {
        &self.pass
    }

    /// The node key, once found.
    pub fn node(&self) -> Option<&Node> {
        self.node.as_ref()
    }

    /// The refusal shown on the flow, if any.
    pub fn error(&self) -> Option<&Text> {
        self.error.as_ref()
    }

    /// Whether the node key is shown rather than hidden.
    pub fn shown(&self) -> bool {
        matches!(self.shown, Shown::On)
    }

    /// Everything the page held is dropped, as a fresh page: the node, the words, the
    /// passphrase, the error and the source chosen (`main` drops its whole state on leaving).
    fn reset(&mut self) {
        *self = LightningFlow::new();
    }

    /// A node set or dropped: the private key goes back off the screen (`main`'s `set_node`).
    fn set_node(&mut self, node: Option<Node>) {
        self.shown = Shown::Hidden;
        *self.node = node;
    }

    /// The words, the passphrase and the node dropped.
    fn forget(&mut self, cx: &Ctx<'_>) {
        let _ = faraday_text_field::update(&mut self.words, faraday_text_field::Msg::Clear, cx);
        let _ = faraday_pass_field::update(&mut self.pass, faraday_pass_field::Msg::Clear, cx);
        self.set_node(None);
        self.error = None;
    }

    /// Costs a key derivation. Finds the node of the loaded key chosen.
    fn find(&mut self, source: NodeSource, cx: &Ctx<'_>) -> Result<(), LightningRefusal> {
        let keys = cx.view.session.keys();
        let (id, cln) = match source {
            NodeSource::Key(id) => (id, false),
            NodeSource::KeyCln(id) => (id, true),
            NodeSource::CoreLightning => return Ok(()),
        };
        let place = keys.position_of(id).ok_or(LightningRefusal::ThisKey)?;
        let found = if cln {
            match keys.hsm_key_node(cx.compute, place) {
                None => Err(Text::of(EN.lightning_this_key)),
                Some(Ok(node)) => Ok(node),
                Some(Err(WordsRefusal::NotEnglish)) => Err(Text::of(EN.lightning_hsm_not_english)),
                Some(Err(e)) => Err(refusal_line(NodeRefusal::Words(e))),
            }
        } else {
            match keys.lightning_node(cx.compute, place) {
                None => Err(Text::of(EN.lightning_this_key)),
                Some(Ok(node)) => Ok(node),
                Some(Err(e)) => Err(Text::of(&e)),
            }
        };
        self.chosen = keys.info(place).map(|i| {
            Text::fill(
                if cln {
                    EN.lightning_cln_node
                } else {
                    EN.lightning_ldk_node
                },
                &[i.label.as_str()],
            )
        });
        match found {
            Ok(node) => {
                self.set_node(Some(node));
                self.error = None;
            }
            Err(line) => {
                self.set_node(None);
                self.error = Some(line);
            }
        }
        self.at = LightningStep::Node;
        Ok(())
    }

    /// Costs Core Lightning's key derivation from the words typed.
    fn read(&mut self, cx: &Ctx<'_>) {
        let keys = cx.view.session.keys();
        match keys.hsm_words_node(
            cx.compute,
            self.words.secret().as_str(),
            self.pass.secret().as_str(),
        ) {
            Ok(node) => {
                self.set_node(Some(node));
                self.error = None;
                self.chosen = Some(Text::of(EN.lightning_the_words));
                self.at = LightningStep::Node;
            }
            Err(e) => {
                self.set_node(None);
                self.error = Some(refusal_line(e));
            }
        }
    }
}

/// The line for a refusal of Core Lightning's words.
fn refusal_line(r: NodeRefusal) -> Text {
    use faraday_keys::hsm_secret::Refusal as R;
    match r {
        NodeRefusal::File(R::Words) => Text::of(EN.lightning_hsm_words),
        NodeRefusal::File(R::Passphrase) => Text::of(EN.lightning_hsm_passphrase),
        NodeRefusal::File(R::PassphraseTooLong) => Text::of(EN.lightning_hsm_passphrase_long),
        NodeRefusal::File(
            R::Length | R::PassphraseNotNeeded | R::Opening | R::PassphraseNotAscii,
        ) => Text::of(EN.lightning_hsm_opening),
        NodeRefusal::File(R::Memory) => Text::of(EN.lightning_hsm_memory),
        NodeRefusal::Words(WordsRefusal::NotEnglish) => Text::of(EN.lightning_hsm_not_english),
        NodeRefusal::Words(WordsRefusal::Words(line)) | NodeRefusal::Demo(line) => Text::of(&line),
    }
}

impl StepFlow for LightningFlow {
    type Step = LightningStep;
    type Own = LightningOwn;
    type Out = Out;
    type Refusal = LightningRefusal;
    type Answer = Text;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];

    fn steps(&self) -> Steps<LightningStep> {
        let list = match self.source {
            Some(NodeSource::Key(_) | NodeSource::KeyCln(_)) => {
                vec![LightningStep::Source, LightningStep::Node]
            }
            Some(NodeSource::CoreLightning) | None => {
                vec![
                    LightningStep::Source,
                    LightningStep::Words,
                    LightningStep::Node,
                ]
            }
        };
        Steps {
            list,
            known: self.source.is_some(),
        }
    }

    fn at(&self) -> LightningStep {
        self.at
    }

    fn answer(&self, s: LightningStep) -> Option<Text> {
        match s {
            LightningStep::Source => self.chosen.as_ref().map(Text::duplicate),
            LightningStep::Words | LightningStep::Node => None,
        }
    }

    fn back_stop(&self) -> Option<LightningStep> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.source.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn width(&self, _s: LightningStep) -> Width {
        Width::Column
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (LightningFlow, FlowFx<LightningFlow>) {
        (LightningFlow::new(), FlowFx::<LightningFlow>::none())
    }

    fn onward(&self, _view: &View<'_>) -> Onward<LightningRefusal> {
        match self.at {
            // A source is one choice: a press on it moves on.
            LightningStep::Source => Onward::Hidden,
            LightningStep::Words | LightningStep::Node => Onward::Ready,
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<LightningFlow>, LightningRefusal> {
        match self.at {
            LightningStep::Words => self.read(cx),
            LightningStep::Node => {
                return Ok(FlowFx::<LightningFlow>::none().out(Out::Leave(Ending::Finished)));
            }
            LightningStep::Source => {}
        }
        Ok(FlowFx::<LightningFlow>::none())
    }

    fn back(&mut self) -> Back {
        self.shown = Shown::Hidden;
        match self.at {
            LightningStep::Node => {
                self.at = if self.source == Some(NodeSource::CoreLightning) {
                    LightningStep::Words
                } else {
                    LightningStep::Source
                };
                Back::Stepped
            }
            LightningStep::Words => {
                self.at = LightningStep::Source;
                Back::Stepped
            }
            LightningStep::Source => Back::Leave,
        }
    }

    fn open(&mut self, s: LightningStep) -> bool {
        match s {
            LightningStep::Source => {
                self.at = s;
                true
            }
            LightningStep::Words => {
                self.source == Some(NodeSource::CoreLightning) && {
                    self.at = s;
                    true
                }
            }
            LightningStep::Node => {
                self.node.is_some() && {
                    self.at = s;
                    true
                }
            }
        }
    }

    fn own(&mut self, m: LightningOwn, cx: &Ctx<'_>) -> FlowFx<LightningFlow> {
        match m {
            LightningOwn::Pick(source) => {
                self.forget(cx);
                self.source = Some(source);
                match source {
                    NodeSource::CoreLightning => {
                        self.chosen = Some(Text::of(EN.lightning_the_words));
                        self.at = LightningStep::Words;
                    }
                    NodeSource::Key(_) | NodeSource::KeyCln(_) => {
                        if self.find(source, cx).is_err() {
                            self.source = None;
                            self.at = LightningStep::Source;
                        }
                    }
                }
            }
            LightningOwn::Words(m) => {
                if matches!(m, faraday_text_field::Msg::Press(_)) {
                    self.pass_focus = false;
                }
                let _ = faraday_text_field::update(&mut self.words, m, cx);
                self.set_node(None);
                self.error = None;
            }
            LightningOwn::Pass(m) => {
                if matches!(
                    m,
                    faraday_pass_field::Msg::Press(faraday_pass_field::Press::Box(_))
                ) {
                    self.pass_focus = true;
                }
                let _ = faraday_pass_field::update(&mut self.pass, m, cx);
                self.set_node(None);
                self.error = None;
            }
            LightningOwn::Read => self.read(cx),
            LightningOwn::Show => {
                return FlowFx::<LightningFlow>::none().out(Out::Reveal(node_gate()));
            }
            LightningOwn::Cleared(gate) => {
                if gate == node_gate() && self.node.is_some() {
                    self.shown = Shown::On;
                }
            }
            LightningOwn::Hide => self.shown = Shown::Hidden,
            LightningOwn::Another => {
                self.forget(cx);
                self.source = None;
                self.chosen = None;
                self.at = LightningStep::Source;
            }
        }
        FlowFx::<LightningFlow>::none()
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<LightningFlow> {
        match n {
            Notice::Hide => self.shown = Shown::Hidden,
            // A stick arriving: no keys load, and the words, the passphrase and the node go.
            Notice::Facts(FactsChanged::Sticks) if stick(&cx.view) => {
                self.forget(cx);
                self.at = if self.source == Some(NodeSource::CoreLightning) {
                    LightningStep::Words
                } else {
                    LightningStep::Source
                };
            }
            Notice::Left | Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => {}
        }
        FlowFx::<LightningFlow>::none()
    }

    /// Leaving drops the node, the words and the passphrase (A13).
    fn left(&mut self) {
        self.reset();
    }

    fn refuses(&self, m: &LightningOwn, view: &View<'_>) -> Option<LightningRefusal> {
        match m {
            LightningOwn::Show if view.mode.practice => Some(LightningRefusal::Practice),
            LightningOwn::Show if self.node.is_none() => Some(LightningRefusal::NoNode),
            LightningOwn::Words(faraday_text_field::Msg::Key(
                Key::Char(_) | Key::Backspace | Key::Delete | Key::Enter | Key::Tab,
            ))
            | LightningOwn::Pass(faraday_pass_field::Msg::Key(
                Key::Char(_) | Key::Backspace | Key::Delete | Key::Enter | Key::Tab,
                _,
            )) if stick(view) => Some(LightningRefusal::Stick),
            LightningOwn::Pick(NodeSource::Key(id) | NodeSource::KeyCln(id))
                if view.session.keys().position_of(*id).is_none() =>
            {
                Some(LightningRefusal::ThisKey)
            }
            LightningOwn::Pick(_)
            | LightningOwn::Words(_)
            | LightningOwn::Pass(_)
            | LightningOwn::Read
            | LightningOwn::Show
            | LightningOwn::Cleared(_)
            | LightningOwn::Hide
            | LightningOwn::Another => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        self.reset();
        Ending::Cancelled
    }
}

/// What a press on the private key's own text reveals: only the node key's reason.
pub(crate) fn private_hex(node: &Node) -> Option<Text> {
    node.private_hex(Reveal::LightningKey)
}

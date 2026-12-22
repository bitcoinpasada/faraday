//! Lightning node key: from a loaded key (read the way ldk-node or Core Lightning's
//! `lightning-hsmtool generatehsm` reads its words) or from Core Lightning's English words typed
//! here (`main`'s `lightning/mod.rs`, `pane.rs`, `screen.rs`).
//!
//! A node's public key is public; its private key is a secret that is shown only once the device
//! check has cleared the press, and is gone after a lock. LND's aezeed and Core Lightning's
//! `hsm_secret` file are read by the session (`ReadNode`): their stretch jobs are the shared
//! owners' under rule A35, and the answer, the node, comes back under this page's ticket.

use faraday_kernel::reveal::{Answer, Reveal as RevealPart};
use faraday_kernel::session::NodeRefusal as ReadRefusal;
use faraday_kernel::session::{NodeFrom, ReadNode};
use faraday_kernel::vaults::{Put, PutRefusal};
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, CodeOf, Ctx, Ending, FactsChanged, FileId, FlowFx, Holds,
    Message, NodeKind, Notice, Onward, Public, StepFlow, Steps, Ticket, View, Waiting, Wiped,
};
use faraday_keys::hsm_node::{NodeRefusal, WordsRefusal};
use faraday_keys::lightning::Node;
use faraday_keys::{Part, Reveal};
use faraday_pass_field::Kind;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::Rules;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::Out;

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
    /// Core Lightning's English words typed here, or its `hsm_secret` file in Files.
    CoreLightning,
    /// LND's aezeed: its 24 words and passphrase typed here.
    Aezeed,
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
    /// The `hsm_secret` file chosen in Files, for Core Lightning.
    #[lock(session)]
    file: Option<Chosen>,
    /// The chosen file's name, for its lines.
    #[lock(session)]
    file_name: Option<Text>,
    /// The file chosen asks for a passphrase: the passphrase alone is on the card.
    #[lock(session)]
    file_asks: bool,
    /// The session's answer to the node read asked.
    #[lock(session)]
    reading: Waiting,
    /// The vault's answer to the save asked.
    #[lock(session)]
    saving: Waiting,
    /// The node key, once found.
    #[lock(typed)]
    node: Wiped<Option<Node>>,
    /// Why there is none.
    #[lock(session)]
    error: Option<Text>,
    /// The private key's reveal: on screen only once the device check answered its own ask.
    #[lock(shown)]
    reveal: RevealPart<()>,
    /// The private key as hex, made at the device check's answer and held only while it shows.
    #[lock(shown)]
    private: PrivateHex,
}

/// The `hsm_secret` file chosen in Files: the session's name for it, no secret; a lock drops it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Chosen(FileId);

faraday_kernel::plain_at_lock!(Chosen);

/// The private key as hex while it shows: a secret on its way, gone at a hide and at a lock.
enum PrivateHex {
    /// Not made, or gone.
    Off,
    /// Made at the answer, on show.
    On(SecretText),
}

impl AtLock for PrivateHex {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds::secret(matches!(self, PrivateHex::On(_)))
    }

    fn hide(&mut self) {
        *self = PrivateHex::Off;
    }

    fn at_lock(&mut self) {
        *self = PrivateHex::Off;
    }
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
    /// Read Core Lightning's `hsm_secret` file in Files.
    File(FileId),
    /// The session's answer to the node read under this ticket. Withheld: it carries the node's
    /// private key.
    #[withheld]
    Node(Ticket, Result<Node, ReadRefusal>),
    /// The node key into the open vault, as a note.
    Save,
    /// The node key out as a file, which the secrets sheet asks for first.
    Out,
    /// The vaults page, to make or unlock a vault where none is open.
    Vault,
    /// The vault's answer to the save under this ticket.
    Put(Ticket, Result<(), PutRefusal>),
    /// The node id as a code on the QR sheet.
    Code,
    /// Show the private key, which asks the device check, or hide it while it shows.
    Show,
    /// The device check's answer to a reveal ask.
    Reveal(Answer),
    /// Another node: the sources again.
    Another,
}

/// Why a press is refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum LightningRefusal {
    /// Practice shows no private key.
    Practice,
    /// Practice keeps and writes out no node's private key: Save into a vault and Out
    /// unprotected (DEMO §4).
    PracticeKeep,
    /// A stick is in the way of keys.
    Stick,
    /// Show, with no node found.
    NoNode,
    /// The key has no BIP-39 seed, or is gone.
    ThisKey,
    /// The file is no longer in Files.
    NoFile,
    /// Save, with no vault open.
    NoVault,
}

/// What a save into the vault says.
#[derive(Public)]
pub enum Said {
    /// The node key is in the vault.
    InVault,
    /// The vault refused it, and the label of the vault (none where it has none).
    Refused(PutRefusal, Option<Text>),
}

impl LightningFlow {
    pub(crate) fn new() -> LightningFlow {
        LightningFlow {
            at: LightningStep::Source,
            source: None,
            chosen: None,
            words: faraday_text_field::State::new(Rules::secret().latin().capped(WORDS_MAX)),
            pass: faraday_pass_field::State::new(
                Kind::Lightning,
                faraday_pass_field::Where::Lightning,
            ),
            pass_focus: false,
            file: None,
            file_name: None,
            file_asks: false,
            reading: Waiting::default(),
            saving: Waiting::default(),
            node: Wiped::new(None, |n| Holds::secret(n.is_some()), |n| *n = None),
            error: None,
            reveal: RevealPart::new(0),
            private: PrivateHex::Off,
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

    /// The `hsm_secret` file chosen, and whether it asks for a passphrase.
    pub fn file(&self) -> Option<(FileId, bool)> {
        self.file.map(|Chosen(f)| (f, self.file_asks))
    }

    /// The node key, once found.
    pub fn node(&self) -> Option<&Node> {
        self.node.as_ref()
    }

    /// The refusal shown on the flow, if any.
    pub fn error(&self) -> Option<&Text> {
        self.error.as_ref()
    }

    /// Whether the private key's hex is held, which it is only from the device check's answer to
    /// the next hide, lock, reset or node change.
    #[cfg(test)]
    pub(crate) fn holds_private(&self) -> bool {
        matches!(self.private, PrivateHex::On(_))
    }

    /// Whether the node key is shown rather than hidden.
    pub fn shown(&self) -> bool {
        self.node.is_some() && self.reveal.is_open(())
    }

    /// The private key's reveal, for the drawing.
    pub(crate) fn reveal(&self) -> &RevealPart<()> {
        &self.reveal
    }

    /// The private key as hex, lent to the drawing only while it shows.
    pub(crate) fn private(&self) -> Option<&str> {
        match &self.private {
            PrivateHex::On(hex) if self.shown() => Some(hex.as_str()),
            PrivateHex::On(_) | PrivateHex::Off => None,
        }
    }

    /// The private key off the screen. The ask out stays: the Devices sheet it brought up hides
    /// the page, and its answer opens the key once I understand is pressed.
    fn hide_private(&mut self) {
        self.reveal.hide();
        self.private.hide();
    }

    /// The private key off the screen and the ask out dropped, so a late answer opens nothing.
    fn forget_private(&mut self) {
        self.reveal.forget();
        self.private.hide();
    }

    /// Words or a passphrase typed are held.
    pub(crate) fn holds_typed(&self) -> bool {
        !self.words.is_empty() || self.pass.holds_any()
    }

    /// Everything the page held is dropped, as a fresh page: the node, the words, the
    /// passphrase, the error and the source chosen (`main` drops its whole state on leaving).
    /// The counts of asks (the reveal's, the read's and the save's) go on, so a late answer to
    /// an ask made before is never taken for a later one's.
    fn reset(&mut self) {
        self.forget_private();
        let reveal = core::mem::replace(&mut self.reveal, RevealPart::new(0));
        *self = LightningFlow {
            reveal,
            reading: self.reading.carry(),
            saving: self.saving.carry(),
            ..LightningFlow::new()
        };
    }

    /// A node set or dropped: the private key goes back off the screen and an ask made for the
    /// node before opens nothing (`main`'s `set_node`).
    fn set_node(&mut self, node: Option<Node>) {
        self.forget_private();
        *self.node = node;
    }

    /// The words, the passphrase, the file chosen and the node dropped, typing goes to the words
    /// again, and a read out no longer counts: its answer is dropped, wiped.
    fn forget(&mut self, cx: &Ctx<'_>) {
        let _ = faraday_text_field::update(&mut self.words, faraday_text_field::Msg::Clear, cx);
        let _ = faraday_pass_field::update(&mut self.pass, faraday_pass_field::Msg::Clear, cx);
        self.file = None;
        self.file_name = None;
        self.file_asks = false;
        self.pass_focus = false;
        self.reading.forget();
        self.set_node(None);
        self.error = None;
    }

    /// A key or a press on the words or the passphrase. The node found and the refusal go, and
    /// where the text changed a read still out no longer counts: its node would be of what was
    /// typed before.
    fn typed(&mut self, typing: impl FnOnce(&mut Self)) {
        let words = self.words.secret().clone();
        let pass = self.pass.secret().clone();
        typing(self);
        if !words.ct_eq(self.words.secret()) || !pass.ct_eq(self.pass.secret()) {
            self.reading.forget();
        }
        self.set_node(None);
        self.error = None;
    }

    /// The session asked to read the node: the aezeed typed, or the file chosen. Copies of the
    /// words and the passphrase are moved into the read, which wipes them as it ends.
    fn ask(&mut self) -> FlowFx<LightningFlow> {
        let from = match (self.source, self.file) {
            (Some(NodeSource::Aezeed), _) => NodeFrom::Aezeed {
                words: SecretText::of(self.words.secret().as_str()),
                passphrase: SecretText::of(self.pass.secret().as_str()),
            },
            (Some(NodeSource::CoreLightning), Some(Chosen(file))) => NodeFrom::File {
                file,
                passphrase: self
                    .file_asks
                    .then(|| SecretText::of(self.pass.secret().as_str())),
            },
            _ => return FlowFx::<LightningFlow>::none(),
        };
        self.set_node(None);
        self.error = None;
        let ticket = self.reading.begin();
        FlowFx::<LightningFlow>::none().change(ReadNode { from }, ticket, |ticket, answer| {
            faraday_kernel::FlowMsg::Own(LightningOwn::Node(ticket, answer))
        })
    }

    /// The session's answer to the read: the node, a passphrase to ask for, or why there is none.
    /// A stale answer (Back, Another, a newer read, a stick) is dropped, its node wiped.
    fn answered(&mut self, ticket: Ticket, answer: Result<Node, ReadRefusal>) {
        if !self.reading.take(ticket) {
            return;
        }
        match answer {
            Ok(node) => {
                self.set_node(Some(node));
                self.error = None;
                if let Some(name) = &self.file_name {
                    self.chosen = Some(Text::fill(EN.lightning_use_file, &[name.as_str()]));
                }
                self.at = LightningStep::Node;
            }
            Err(ReadRefusal::Asks) => {
                self.file_asks = true;
                self.pass_focus = true;
            }
            // Said by the press that stopped it, or by a session that is moving.
            Err(ReadRefusal::Stopped | ReadRefusal::Moving) => {}
            Err(why) => self.error = Some(read_refusal(why, self.file_name.as_ref())),
        }
    }

    /// Costs a key derivation. Finds the node of the loaded key chosen.
    fn find(&mut self, source: NodeSource, cx: &Ctx<'_>) -> Result<(), LightningRefusal> {
        let keys = cx.view.session.keys();
        let (id, cln) = match source {
            NodeSource::Key(id) => (id, false),
            NodeSource::KeyCln(id) => (id, true),
            NodeSource::CoreLightning | NodeSource::Aezeed => return Ok(()),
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

    /// The source is typed on the words card: Core Lightning's words or file, or LND's aezeed.
    fn typed_here(&self) -> bool {
        matches!(
            self.source,
            Some(NodeSource::CoreLightning | NodeSource::Aezeed)
        )
    }

    /// Read it: the aezeed, or the file chosen with its passphrase, goes to the session; Core
    /// Lightning's words are read here.
    fn read_typed(&mut self, cx: &Ctx<'_>) -> FlowFx<LightningFlow> {
        match (self.source, self.file) {
            (Some(NodeSource::Aezeed), _) | (Some(NodeSource::CoreLightning), Some(_)) => {
                self.ask()
            }
            _ => {
                self.read(cx);
                FlowFx::<LightningFlow>::none()
            }
        }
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

/// The node id and its private key, worded for a vault's note or a file (`main`'s `LVault` and
/// `LOut`); `None` with no node.
fn node_text(node: &Node, why: Reveal) -> Option<(Text, Text)> {
    let id = faraday_crypto::hex::encode_string(node.public());
    node.private_hex(why)
        .map(|private| (Text::of(&id), private))
}

/// The line for a refusal of the session's read of an aezeed or a file.
fn read_refusal(r: ReadRefusal, file: Option<&Text>) -> Text {
    match r {
        ReadRefusal::Count(n) => Text::fill(EN.lightning_an_aezeed, &[&Text::num(n as u64)]),
        ReadRefusal::NotInList(k) => {
            Text::fill(EN.lightning_word_not_in_list, &[&Text::num(k as u64)])
        }
        ReadRefusal::Refused(line) | ReadRefusal::Aezeed(line) => line,
        ReadRefusal::File(r) => refusal_line(r),
        // Gone, and the three the caller says nothing for.
        ReadRefusal::Gone | ReadRefusal::Asks | ReadRefusal::Moving | ReadRefusal::Stopped => {
            Text::fill(EN.lightning_hsm_file_gone, &[file.map_or("", Text::as_str)])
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
            Some(NodeSource::CoreLightning | NodeSource::Aezeed) | None => {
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

    /// Each step's section of the Guide; none where the guide has no section for it.
    fn guide_part(&self, s: LightningStep) -> Option<&'static str> {
        match s {
            LightningStep::Source => Some("lightning.source"),
            LightningStep::Node => Some("lightning.node"),
            LightningStep::Words => None,
        }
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
        self.reading.live()
    }

    fn begun(&self) -> bool {
        self.source.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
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
            LightningStep::Words => return Ok(self.read_typed(cx)),
            LightningStep::Node => {
                return Ok(FlowFx::<LightningFlow>::none().out(Out::Leave(Ending::Finished)));
            }
            LightningStep::Source => {}
        }
        Ok(FlowFx::<LightningFlow>::none())
    }

    fn back(&mut self) -> Back {
        self.hide_private();
        match self.at {
            LightningStep::Node => {
                self.at = if self.typed_here() {
                    LightningStep::Words
                } else {
                    LightningStep::Source
                };
                Back::Stepped
            }
            LightningStep::Words => {
                // A read out no longer counts: its answer is dropped.
                self.reading.forget();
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
                self.typed_here() && {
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
                    NodeSource::Aezeed => {
                        self.chosen = Some(Text::of(EN.lightning_lnd_type));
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
            // With a file chosen no words are drawn: a key routed to them is dropped.
            LightningOwn::Words(_) if self.file.is_some() => {}
            LightningOwn::Words(m) => {
                if matches!(m, faraday_text_field::Msg::Press(_)) {
                    self.pass_focus = false;
                }
                self.typed(|flow| {
                    let _ = faraday_text_field::update(&mut flow.words, m, cx);
                });
            }
            LightningOwn::Pass(m) => {
                if matches!(
                    m,
                    faraday_pass_field::Msg::Press(faraday_pass_field::Press::Box(_))
                ) {
                    self.pass_focus = true;
                }
                self.typed(|flow| {
                    let _ = faraday_pass_field::update(&mut flow.pass, m, cx);
                });
            }
            LightningOwn::Read => return self.read_typed(cx),
            LightningOwn::File(id) => {
                let name = cx
                    .view
                    .session
                    .inbox()
                    .iter()
                    .find(|f| f.id == id)
                    .map(|f| f.name.duplicate());
                let _ =
                    faraday_pass_field::update(&mut self.pass, faraday_pass_field::Msg::Clear, cx);
                self.file = Some(Chosen(id));
                self.file_name = name;
                self.file_asks = false;
                self.pass_focus = false;
                return self.ask();
            }
            LightningOwn::Node(ticket, answer) => self.answered(ticket, answer),
            LightningOwn::Save => {
                let Some((id, private)) = self
                    .node
                    .as_ref()
                    .and_then(|n| node_text(n, Reveal::VaultEntry(Part::NodeKey)))
                else {
                    return FlowFx::<LightningFlow>::none();
                };
                let note = Text::fill(EN.lightning_lightning, &[id.as_str(), private.as_str()]);
                let ticket = self.saving.begin();
                return FlowFx::<LightningFlow>::none().change(
                    Put {
                        vault: None,
                        record: Record::new(kind::NOTE).with(field::NOTE, note.as_bytes()),
                        also: false,
                    },
                    ticket,
                    |ticket, done| faraday_kernel::FlowMsg::Own(LightningOwn::Put(ticket, done)),
                );
            }
            LightningOwn::Put(ticket, done) => {
                if self.saving.take(ticket) {
                    let said = match done {
                        Ok(()) => Said::InVault,
                        Err(why) => {
                            Said::Refused(why, faraday_present::vault_put::vault_label(&cx.view))
                        }
                    };
                    return FlowFx::<LightningFlow>::none().note(said);
                }
            }
            LightningOwn::Out => {
                let Some((id, private)) = self
                    .node
                    .as_ref()
                    .and_then(|n| node_text(n, Reveal::OutboxFile(Part::NodeKey)))
                else {
                    return FlowFx::<LightningFlow>::none();
                };
                let name = Text::formatted(format_args!(
                    "lightning-{}.txt",
                    id.as_str().get(..16).unwrap_or(id.as_str())
                ));
                let mut body = Text::fill(EN.lightning_lightning, &[id.as_str(), private.as_str()]);
                body.push('\n');
                let bytes = faraday_port::bytes::Bytes::new(body.as_bytes().to_vec());
                let out = faraday_kernel::SecretOut::new(
                    name.as_str(),
                    bytes,
                    EN.lightning_a_lightning,
                    EN.lightning_whoever_has,
                );
                return FlowFx::<LightningFlow>::none().out(Out::Secret(Box::new(out)));
            }
            LightningOwn::Vault => {
                if cx.view.vaults.current().is_none() {
                    return FlowFx::<LightningFlow>::none()
                        .out(Out::Go(faraday_kernel::Tool::Vaults));
                }
            }
            LightningOwn::Code => {
                let Some(node) = self.node.as_ref() else {
                    return FlowFx::<LightningFlow>::none();
                };
                let kind = match self.source {
                    Some(NodeSource::Key(fp)) => NodeKind::Ldk(fp),
                    Some(NodeSource::KeyCln(fp)) => NodeKind::CoreLightningKey(fp),
                    Some(NodeSource::Aezeed) => NodeKind::Lnd,
                    Some(NodeSource::CoreLightning) | None => NodeKind::CoreLightning,
                };
                let id = Text::of(&faraday_crypto::hex::encode_string(node.public()));
                return FlowFx::<LightningFlow>::none().out(Out::Code(CodeOf::NodeId(kind), id));
            }
            LightningOwn::Show => match self.reveal.press(()) {
                Some(gate) => return FlowFx::<LightningFlow>::none().out(Out::Reveal(gate)),
                None => self.private.hide(),
            },
            // The hex is made only once the device check answered this page's own ask.
            LightningOwn::Reveal(a) => {
                if self.reveal.answer(a).is_some() {
                    self.private = match self.node.as_ref().and_then(private_hex) {
                        Some(t) => PrivateHex::On(SecretText::of(t.as_str())),
                        None => PrivateHex::Off,
                    };
                }
            }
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
            Notice::Hide => self.hide_private(),
            // A page left drops the reveal's ask out.
            Notice::Left => self.reveal.forget(),
            // A stick arriving: no keys load, and the file and the node go. The words and the
            // passphrase empty through `AtLock::stick_arrived`, told once by the runtime.
            Notice::Facts(FactsChanged::Sticks) if cx.view.facts.stick_in() => {
                self.file = None;
                self.file_name = None;
                self.file_asks = false;
                self.reading.forget();
                self.set_node(None);
                self.error = None;
                self.at = if self.typed_here() {
                    LightningStep::Words
                } else {
                    LightningStep::Source
                };
            }
            Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => {}
        }
        FlowFx::<LightningFlow>::none()
    }

    /// The person ended the flow: the node, the words and the passphrase go.
    fn discard(&mut self) {
        self.reset();
    }

    fn refuses(&self, m: &LightningOwn, view: &View<'_>) -> Option<LightningRefusal> {
        match m {
            LightningOwn::Show if view.mode.practice => Some(LightningRefusal::Practice),
            LightningOwn::Show | LightningOwn::Code if self.node.is_none() => {
                Some(LightningRefusal::NoNode)
            }
            LightningOwn::Save | LightningOwn::Out if view.mode.practice => {
                Some(LightningRefusal::PracticeKeep)
            }
            LightningOwn::Pick(NodeSource::Key(id) | NodeSource::KeyCln(id))
                if view.session.keys().position_of(*id).is_none() =>
            {
                Some(LightningRefusal::ThisKey)
            }
            LightningOwn::File(_) if view.facts.stick_in() => Some(LightningRefusal::Stick),
            LightningOwn::Save | LightningOwn::Out if self.node.is_none() => {
                Some(LightningRefusal::NoNode)
            }
            LightningOwn::Save if view.vaults.current().is_none() => {
                Some(LightningRefusal::NoVault)
            }
            LightningOwn::File(id) if !view.session.inbox().iter().any(|f| f.id == *id) => {
                Some(LightningRefusal::NoFile)
            }
            LightningOwn::Pick(_)
            | LightningOwn::File(_)
            | LightningOwn::Node(..)
            | LightningOwn::Save
            | LightningOwn::Out
            | LightningOwn::Vault
            | LightningOwn::Put(..)
            | LightningOwn::Words(_)
            | LightningOwn::Pass(_)
            | LightningOwn::Read
            | LightningOwn::Show
            | LightningOwn::Code
            | LightningOwn::Reveal(_)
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

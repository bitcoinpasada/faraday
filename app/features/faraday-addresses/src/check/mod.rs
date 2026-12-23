//! Check an address as a step flow: the Address card (the field, the ways in under it, the held
//! text files) and the Result card (the address's answer, or a file's list of them). The flow
//! container draws its cards, Your choices and Continue (`docs/FLOW-CONTAINER.md`).

pub(crate) mod present;
pub(crate) mod update;

use faraday_kernel::session::WalletView;
use faraday_kernel::{AtLock, Ending, FileId, Flow, FlowMsg, Message, Public, Ticket, Waiting};
use faraday_keys::{Keys, Refusal as KeysRefusal};
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Rules, State as Field};

use crate::explore::state::MakeWhy;
use crate::list::{Listed, Outcome};
use crate::look::{Look, Stepped};
use crate::{FIELD_MAX, Why};

/// The cards of Check an address.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum CheckStep {
    /// The address: typed, pasted, scanned or read from a held file.
    Address,
    /// What the check found: the address's answer, or a file's list of addresses.
    Result,
}

/// Where the text checked came from, as Your choices names it: never the text itself, which may
/// be a mistyped secret.
#[derive(Public, PartialEq, Eq)]
pub enum Source {
    /// Typed or pasted.
    Typed,
    /// A scan's answer.
    Scanned,
    /// A held file, by its name.
    File(Text),
}

impl Source {
    pub(crate) fn duplicate(&self) -> Source {
        match self {
            Source::Typed => Source::Typed,
            Source::Scanned => Source::Scanned,
            Source::File(name) => Source::File(name.duplicate()),
        }
    }
}

/// What the flow's `update` takes: the runner's messages and Check an address's own.
pub type CheckMsg = FlowMsg<CheckStep, CheckOwn>;

/// The state of the flow: the kernel's part and Check an address's own.
pub type CheckState = Flow<Check>;

/// Check an address's own messages: a press, a typed key, an answer.
#[derive(Message)]
pub enum CheckOwn {
    /// A press on a drawn control of a card.
    Press(CheckPress),
    /// A key, a pointer press, Shift or what the last frame drew, for the address field: the
    /// text-field part's own message. Withheld: it carries typed characters.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// The clipboard's text (Ctrl+V), checked at once. Withheld, as the text typed is.
    #[withheld]
    Pasted(SecretText),
    /// A scan's answer: the flow starts again on it and it is checked at once.
    #[withheld]
    Scanned(SecretText),
    /// The clipboard's answer to the ask this ticket made.
    #[withheld]
    Clipboard(Ticket, Result<SecretText, Failure>),
    /// The session's answer to the file asked for under this ticket.
    #[withheld]
    Taken(Ticket, FileId, Result<Bytes, KeysRefusal>),
    /// A chunk of the look further, answered under the ticket of the look that asked.
    Looked(Ticket, Stepped),
    /// The session's answer to the wallet a find's account asked to make, under the ticket of
    /// that ask.
    Added(
        Ticket,
        Result<faraday_kernel::WalletId, Box<faraday_kernel::session::AddRefusal>>,
    ),
}

impl From<CheckPress> for CheckOwn {
    fn from(press: CheckPress) -> CheckOwn {
        CheckOwn::Press(press)
    }
}

/// What a press on one of Check an address's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum CheckPress {
    /// Scan an address.
    Scan,
    /// **Open Files**, where a file is brought in.
    Files,
    /// **Bring in from** the stick that is in.
    Stick,
    /// The clipboard's text into the field, checked at once.
    Paste,
    /// The text file held in the Inbox, read for its addresses.
    File(FileId),
    /// The address at this place of a file's list, its answer shown.
    Row(u8),
    /// Back from a row's answer to the list.
    List,
    /// **Look further** to the depth at this place of `DEPTHS`.
    LookTo(u8),
    /// **Stop** the look further.
    Stop,
    /// Check another: the Address card again, empty.
    Another,
    /// The field's box: typing goes to it.
    Field(faraday_text_field::Press),
    /// A key typed in the field, from the route the runtime sends keys through (04 §12.6.7).
    Key(faraday_port::event::Typed),
    /// A way over from the find on show: open its wallet, or make a wallet of its account.
    Way(crate::Way),
}

/// What Check an address holds: the text in its field (typed, pasted or scanned; it may be a
/// secret mistyped, so a lock wipes it), what the check made of it and the card on show.
#[derive(AtLock)]
pub struct Check {
    #[lock(typed)]
    field: Field,
    /// Why the text was not checked, under the field.
    #[lock(public)]
    refusal: Option<Why>,
    /// Why a wallet of the find's account was not made, before the session was asked.
    #[lock(public)]
    make_why: Option<MakeWhy>,
    /// Whether the address was not searched for want of a wallet.
    #[lock(public)]
    load_first: bool,
    /// The check under way or done: where a look further goes on.
    #[lock(public)]
    look: Option<Look>,
    /// The addresses of a file that held several.
    #[lock(public)]
    list: Option<Listed>,
    /// The card on show.
    #[lock(public)]
    step: CheckStep,
    /// Where the text checked came from.
    #[lock(public)]
    source: Option<Source>,
    /// The file asked for.
    #[lock(public)]
    file_ask: Waiting,
    /// The clipboard asked for.
    #[lock(public)]
    paste_ask: Waiting,
    /// The look further under way.
    #[lock(public)]
    look_ask: Waiting,
    /// The wallet made of a find's account.
    #[lock(public)]
    way_ask: Waiting,
}

impl Check {
    pub(crate) fn new() -> Check {
        Check {
            field: Field::new(Rules::public().capped(FIELD_MAX).multiline()),
            refusal: None,
            make_why: None,
            load_first: false,
            look: None,
            list: None,
            step: CheckStep::Address,
            source: None,
            file_ask: Waiting::default(),
            paste_ask: Waiting::default(),
            look_ask: Waiting::default(),
            way_ask: Waiting::default(),
        }
    }

    pub(crate) fn field(&self) -> &Field {
        &self.field
    }

    pub(crate) fn field_mut(&mut self) -> &mut Field {
        &mut self.field
    }

    pub(crate) fn step(&self) -> CheckStep {
        self.step
    }

    pub(crate) fn set_step(&mut self, step: CheckStep) {
        self.step = step;
    }

    pub(crate) fn source(&self) -> Option<&Source> {
        self.source.as_ref()
    }

    pub(crate) fn set_source(&mut self, source: Source) {
        self.source = Some(source);
    }

    pub(crate) fn refusal(&self) -> Option<Why> {
        self.refusal
    }

    pub(crate) fn load_first(&self) -> bool {
        self.load_first
    }

    pub(crate) fn look(&self) -> Option<&Look> {
        self.look.as_ref()
    }

    /// The look on show: a listed row's answer when one is open, the check's own otherwise.
    pub(crate) fn active_mut(&mut self) -> Option<&mut Look> {
        let Some(list) = self.list.as_mut() else {
            return self.look.as_mut();
        };
        match &mut list.rows.get_mut(list.shown?)?.outcome {
            Outcome::Checked(look) => Some(&mut **look),
            Outcome::Unread(_) => None,
        }
    }

    pub(crate) fn list(&self) -> Option<&Listed> {
        self.list.as_ref()
    }

    pub(crate) fn list_mut(&mut self) -> Option<&mut Listed> {
        self.list.as_mut()
    }

    pub(crate) fn make_why(&self) -> Option<&MakeWhy> {
        self.make_why.as_ref()
    }

    pub(crate) fn set_make_why(&mut self, why: MakeWhy) {
        self.make_why = Some(why);
    }

    pub(crate) fn clear_make_why(&mut self) {
        self.make_why = None;
    }

    pub(crate) fn refuse(&mut self, why: Why) {
        self.refusal = Some(why);
    }

    pub(crate) fn set_load_first(&mut self) {
        self.load_first = true;
    }

    pub(crate) fn set_look(&mut self, look: Look) {
        self.look = Some(look);
    }

    pub(crate) fn set_list(&mut self, list: Listed) {
        self.list = Some(list);
    }

    pub(crate) fn file_ask(&mut self) -> &mut Waiting {
        &mut self.file_ask
    }

    pub(crate) fn paste_ask(&mut self) -> &mut Waiting {
        &mut self.paste_ask
    }

    pub(crate) fn way_ask(&mut self) -> &mut Waiting {
        &mut self.way_ask
    }

    pub(crate) fn look_ask(&mut self) -> &mut Waiting {
        &mut self.look_ask
    }

    /// Whether the check has an answer to show on the Result card: an address searched, or a
    /// file's list.
    pub(crate) fn has_result(&self) -> bool {
        self.look.is_some() || self.list.is_some()
    }

    /// Whether an answer held no longer stands beside the keys and wallets loaded: the Result does
    /// not open, and Continue checks again.
    pub(crate) fn stale(&self) -> bool {
        self.look.as_ref().is_some_and(Look::stale) || self.list.as_ref().is_some_and(Listed::stale)
    }

    /// A key or a wallet came or went: each answer held is asked whether it still stands, and what
    /// was refused for want of one is said no more.
    pub(crate) fn loaded_changed(&mut self, wallets: &[WalletView], keys: &Keys) {
        self.load_first = false;
        self.make_why = None;
        let rows = self.list.iter_mut().flat_map(|l| &mut l.rows);
        let listed = rows.filter_map(|r| match &mut r.outcome {
            Outcome::Checked(look) => Some(&mut **look),
            Outcome::Unread(_) => None,
        });
        for look in self.look.iter_mut().chain(listed) {
            look.check_stands(wallets, keys);
        }
    }

    /// The Address card is on show: why a find's wallet was not made is said of the find alone.
    pub(crate) fn back_to_address(&mut self) {
        self.make_why = None;
        self.way_ask.forget();
        self.step = CheckStep::Address;
    }

    /// The clipboard's and the file's late answers are dropped: the person went on without them.
    pub(crate) fn drop_text_asks(&mut self) {
        self.file_ask.forget();
        self.paste_ask.forget();
    }

    /// The look further under way stops where it is, what it went through kept as looked, and the
    /// answer of its chunk is dropped. Whether one was under way: the caller stops the job.
    pub(crate) fn pause(&mut self) -> bool {
        if let Some(look) = self.active_mut() {
            look.stop();
        }
        let under_way = self.look_ask.live();
        self.look_ask.forget();
        under_way
    }

    /// What was checked and found is forgotten, as the text changes, and every answer asked for
    /// before the change is dropped. Whether a look further was under way: the caller stops the job.
    pub(crate) fn forget(&mut self) -> bool {
        self.refusal = None;
        self.make_why = None;
        self.load_first = false;
        self.list = None;
        self.look = None;
        self.source = None;
        self.drop_text_asks();
        let under_way = self.look_ask.live();
        self.look_ask.forget();
        // A late answer to a Make is not worded in the next check.
        self.way_ask.forget();
        under_way
    }

    /// The page is left: every ask out is dropped and a look further under way stops where it is;
    /// the text and what was checked are kept until a lock (A13). Whether a look was under way: the
    /// caller stops the job.
    pub(crate) fn let_go(&mut self) -> bool {
        self.drop_text_asks();
        self.way_ask.forget();
        self.pause()
    }

    /// The flow is ended or starts again: the text and everything asked for are gone, and the
    /// Address card is on show. Whether a look further was under way.
    pub(crate) fn empty(&mut self) -> bool {
        let under_way = self.forget();
        *self = Check {
            file_ask: self.file_ask.clone(),
            paste_ask: self.paste_ask.clone(),
            look_ask: self.look_ask.clone(),
            way_ask: self.way_ask.clone(),
            ..Check::new()
        };
        under_way
    }
}

/// The flow ends: Back from its first card, Escape, a Cancel or Done.
impl From<Ending> for crate::Out {
    fn from(ending: Ending) -> crate::Out {
        crate::Out::Leave(ending)
    }
}

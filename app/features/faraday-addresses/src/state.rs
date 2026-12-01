use faraday_kernel::{AtLock, Waiting};
use faraday_text_field::{Rules, State as Field};

use crate::list::Listed;
use crate::look::Look;
use crate::{FIELD_MAX, Why};

/// What Check an address holds: the text in its field (typed, pasted or scanned; it may be a
/// secret mistyped, so a lock wipes it) and what the check made of it.
#[derive(AtLock)]
pub struct State {
    #[lock(typed)]
    field: Field,
    /// Why the text was not checked, under the field.
    #[lock(public)]
    refusal: Option<Why>,
    /// Whether the address was not searched for want of a wallet.
    #[lock(public)]
    load_first: bool,
    /// The check under way or done: where a look further goes on.
    #[lock(public)]
    look: Option<Look>,
    /// The addresses of a file that held several.
    #[lock(public)]
    list: Option<Listed>,
    /// The file asked for.
    #[lock(public)]
    file_ask: Waiting,
    /// The clipboard asked for.
    #[lock(public)]
    paste_ask: Waiting,
    /// The look further under way.
    #[lock(public)]
    look_ask: Waiting,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            field: Field::new(Rules::any().capped(FIELD_MAX)),
            refusal: None,
            load_first: false,
            look: None,
            list: None,
            file_ask: Waiting::default(),
            paste_ask: Waiting::default(),
            look_ask: Waiting::default(),
        }
    }

    pub(crate) fn field(&self) -> &Field {
        &self.field
    }

    pub(crate) fn field_mut(&mut self) -> &mut Field {
        &mut self.field
    }

    /// What the page draws of the text: the field's window round the caret, and the caret and the
    /// selection in it, as the part worked them out when the field last changed.
    pub(crate) fn drawn(&self) -> (&str, faraday_organisms::FieldEdit) {
        let r = self.field.read(0);
        let e = r.window_edit();
        (
            r.window(),
            faraday_organisms::FieldEdit {
                first: r.first(),
                caret: e.caret,
                anchor: e.anchor,
            },
        )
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

    pub(crate) fn look_mut(&mut self) -> Option<&mut Look> {
        self.look.as_mut()
    }

    pub(crate) fn list(&self) -> Option<&Listed> {
        self.list.as_ref()
    }

    pub(crate) fn list_mut(&mut self) -> Option<&mut Listed> {
        self.list.as_mut()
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

    pub(crate) fn look_ask(&mut self) -> &mut Waiting {
        &mut self.look_ask
    }

    /// What was checked and found is forgotten, as the text changes. Whether a look further was
    /// under way: its answer is dropped and the caller stops the job.
    pub(crate) fn forget(&mut self) -> bool {
        self.refusal = None;
        self.load_first = false;
        self.list = None;
        self.look = None;
        let under_way = self.look_ask.live();
        self.look_ask.forget();
        under_way
    }

    /// The page left: the text and everything asked for are gone. Whether a look further was under
    /// way.
    pub(crate) fn left(&mut self) -> bool {
        let under_way = self.forget();
        self.file_ask.forget();
        self.paste_ask.forget();
        *self = State {
            file_ask: self.file_ask.clone(),
            paste_ask: self.paste_ask.clone(),
            look_ask: self.look_ask.clone(),
            ..State::new()
        };
        under_way
    }
}

//! From's entry cards: an LND aezeed's words and passphrase, or a SLIP-39 set typed one share at
//! a time (`docs/spec/09-manifest.md`, Convert). What is typed is held only until the session
//! holds what was read from it, and goes with the card.

use faraday_kernel::{Ctx, FlowFx};
use faraday_keys::CopyCheck;
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use crate::Convert;
use crate::state::{Differs, Entry, pass_box};
use crate::update::Step;
use crate::value::Value;

impl Convert {
    /// Opens the entry card `entry`, the other one closed and what it held forgotten.
    pub(crate) fn open_entry(&mut self, entry: Entry) {
        if self.entry != Some(entry) {
            self.close_entry();
            self.entry = Some(entry);
            self.open_field();
        }
        self.ways.put_away_other_forms();
    }

    /// Every step change goes through here: leaving From closes the entry cards and forgets what
    /// they hold, whichever way out was taken (Continue, the held row, a row of Your choices).
    pub(crate) fn step_to(&mut self, s: Step) {
        if self.at == Step::From && s != Step::From {
            self.close_entry();
        }
        self.at = s;
    }

    /// Closes the entry card open, and what both cards hold is forgotten.
    pub(crate) fn close_entry(&mut self) {
        self.entry = None;
        self.forget_typed();
    }

    /// What both cards hold is forgotten; the card open stays, its field empty.
    pub(crate) fn forget_typed(&mut self) {
        self.ways = faraday_ways_in::State::new(false);
        self.open_field();
        self.typed_words = false;
        self.pass = pass_box();
        self.pass_focus = false;
    }

    /// The ways-in part's text field types what the card open takes: the aezeed's words, or a
    /// SLIP-39 share (the form of the table of forms Convert takes beyond a loaded key).
    fn open_field(&mut self) {
        match self.entry {
            Some(Entry::Aezeed) => self.ways.open_aezeed(),
            Some(Entry::Set) => self.ways.choose_form(faraday_forms::Form::Slip39),
            None => {}
        }
    }

    /// A key or a press on the ways-in part's field: the aezeed's words or the share, by the card
    /// open.
    pub(crate) fn field_msg(
        &mut self,
        m: faraday_text_field::Msg,
        cx: &Ctx<'_>,
    ) -> FlowFx<Convert> {
        // Ctrl+V asks the clipboard where the host has one and the mode takes a paste.
        if matches!(m, faraday_text_field::Msg::Key(Key::Paste)) {
            return self.paste(cx);
        }
        match self.entry {
            Some(Entry::Aezeed) => self.words_msg(m, cx),
            Some(Entry::Set) => self.share_msg(m, cx),
            None => FlowFx::<Convert>::none(),
        }
    }

    /// Ctrl+V in the field: the clipboard is asked for.
    fn paste(&mut self, cx: &Ctx<'_>) -> FlowFx<Convert> {
        if self.entry.is_none() || !faraday_ways_in::may_paste(&cx.view) {
            return FlowFx::<Convert>::none();
        }
        let ticket = self.pasting.begin();
        FlowFx::<Convert>::none().ask(faraday_port::ask::Clipboard, ticket, |ticket, answer| {
            faraday_kernel::FlowMsg::Own(crate::Own::Pasted(ticket, answer))
        })
    }

    /// The clipboard's answer: its text goes in the field as typed, where the card's field takes
    /// it, and the aid of a sample is gone for the visit.
    pub(crate) fn pasted(
        &mut self,
        ticket: faraday_kernel::Ticket,
        answer: Result<SecretText, faraday_port::Failure>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Convert> {
        if !self.pasting.take(ticket) || self.entry.is_none() {
            return FlowFx::<Convert>::none();
        }
        if let Ok(text) = answer
            && faraday_ways_in::paste(&mut self.ways, &text, cx)
        {
            self.typed_words = true;
            self.pass_focus = false;
        }
        FlowFx::<Convert>::none()
    }

    /// Sends `m` to the part's field.
    fn type_in(&mut self, m: faraday_text_field::Msg, cx: &Ctx<'_>) {
        let _ = faraday_ways_in::update(&mut self.ways, faraday_ways_in::Msg::Field(m), cx);
    }

    /// A key or a press on the aezeed's words: Enter reads them. Escape is the runtime's: it
    /// leaves the field and keeps what is typed.
    fn words_msg(&mut self, m: faraday_text_field::Msg, cx: &Ctx<'_>) -> FlowFx<Convert> {
        if matches!(m, faraday_text_field::Msg::Key(_)) {
            self.typed_words = true;
        }
        match m {
            faraday_text_field::Msg::Key(Key::Enter) => return self.read(),
            faraday_text_field::Msg::Press(_) => {
                self.pass_focus = false;
                self.type_in(m, cx);
            }
            m => self.type_in(m, cx),
        }
        FlowFx::<Convert>::none()
    }

    /// Whether Practice's Use a sample is on offer: the aezeed's box open and empty, not typed in
    /// this visit, in Practice with the samples.
    pub(crate) fn sample_offered(&self, view: &faraday_kernel::View<'_>) -> bool {
        self.entry == Some(Entry::Aezeed)
            && view.mode.practice
            && !self.typed_words
            && self.ways.field().is_empty()
            && view.mode.samples.is_some_and(|s| {
                s.texts
                    .iter()
                    .any(|t| t.form == faraday_kernel::SAMPLE_AEZEED)
            })
    }

    /// Use a sample: the sample cipher seed's words go into the aezeed's box as typed.
    pub(crate) fn use_sample(&mut self, cx: &Ctx<'_>) {
        if !self.sample_offered(&cx.view) {
            return;
        }
        let Some((text, _)) = cx.view.mode.samples.and_then(|s| {
            s.next_text(cx.view.session.keys(), 0, |t| {
                t.form == faraday_kernel::SAMPLE_AEZEED
            })
        }) else {
            return;
        };
        let words = text.parts.first().copied().unwrap_or("");
        let fill = faraday_text_field::Msg::Fill(SecretText::of(words));
        self.type_in(fill, cx);
        self.pass_focus = false;
    }

    /// Whether Practice's Fill words is on offer: Check my copy open and empty over a text value,
    /// in Practice, where every key is a public sample.
    pub(crate) fn fill_offered(&self, view: &faraday_kernel::View<'_>) -> bool {
        view.mode.practice
            && self.check.as_ref().is_some_and(|c| c.text.is_empty())
            && matches!(self.held, Some(Value::Text(_) | Value::Set(_)))
    }

    /// Fill words: the value made, typed into Check my copy as a person writing it back would.
    pub(crate) fn fill_words(&mut self, cx: &Ctx<'_>) {
        if !self.fill_offered(&cx.view) {
            return;
        }
        let first = match self.held.as_ref() {
            Some(Value::Text(t)) => t.as_str().to_owned(),
            Some(Value::Set(parts)) => parts
                .first()
                .map(|p| p.as_str().to_owned())
                .unwrap_or_default(),
            _ => return,
        };
        if let Some(check) = self.check.as_mut() {
            check.text.set(&first);
        }
        self.found = None;
        self.found_part = None;
        self.found_scan = None;
    }

    /// A key or a press on the aezeed's passphrase: Enter reads.
    pub(crate) fn pass_msg(&mut self, m: faraday_pass_field::Msg, cx: &Ctx<'_>) -> FlowFx<Convert> {
        if self.entry != Some(Entry::Aezeed) {
            return FlowFx::<Convert>::none();
        }
        if matches!(
            m,
            faraday_pass_field::Msg::Press(faraday_pass_field::Press::Box(_))
        ) {
            self.pass_focus = true;
        }
        let _ = faraday_pass_field::update(&mut self.pass, m, cx);
        if self.pass.last() == faraday_pass_field::Last::Enter {
            return self.read();
        }
        FlowFx::<Convert>::none()
    }

    /// A key or a press on the share: Tab completes the word it can only be, Enter gives the
    /// share.
    fn share_msg(&mut self, m: faraday_text_field::Msg, cx: &Ctx<'_>) -> FlowFx<Convert> {
        match m {
            faraday_text_field::Msg::Key(Key::Enter) => return self.use_share(),
            faraday_text_field::Msg::Key(Key::Tab) => {
                let typed = self.ways.field().secret();
                if let Some(word) = faraday_word_grid::slip39_completion(typed.as_str()) {
                    let cut = typed.as_str().rfind(' ').map_or(0, |i| i + 1);
                    let mut whole = SecretText::of(&typed.as_str()[..cut]);
                    whole.push_str(&word);
                    whole.push(' ');
                    self.type_in(faraday_text_field::Msg::Fill(whole), cx);
                }
            }
            m => self.type_in(m, cx),
        }
        FlowFx::<Convert>::none()
    }

    /// The words and passphrase typed are given to the session to read; the boxes keep them
    /// until it answers.
    pub(crate) fn read(&mut self) -> FlowFx<Convert> {
        if self.entry != Some(Entry::Aezeed) || self.ways.field().is_empty() {
            return FlowFx::<Convert>::none();
        }
        let words = SecretText::of(self.ways.field().secret().as_str());
        let passphrase = self.pass.job_copy();
        self.read_aezeed(words, passphrase)
    }

    /// The share typed is given to the session to hold; the box keeps it until it answers.
    pub(crate) fn use_share(&mut self) -> FlowFx<Convert> {
        if self.entry != Some(Entry::Set) || self.ways.field().is_empty() {
            return FlowFx::<Convert>::none();
        }
        let share = SecretText::of(self.ways.field().secret().as_str().trim());
        self.hold_share(share)
    }

    /// Costs a parse of the words. Check my copy's scan read `bytes`: whether they are the
    /// code made, and where not, the first word that differs or that it is another seed's.
    /// Taken only on Result with a code held.
    pub(crate) fn scanned(&mut self, bytes: &[u8], cx: &Ctx<'_>) {
        let (Step::Result, Some(Value::Code(..)), Some(_)) =
            (self.at, self.held.as_ref(), self.target)
        else {
            return;
        };
        let keys = cx.view.session.keys();
        let Some((i, _)) = self.source(keys) else {
            return;
        };
        // The scanner took only the form of code made (`ScanFor::CheckSeedQr`): the code is
        // compared word by word in the store, which gives back only the verdict.
        let found = faraday_copy_check::copy_indices(bytes)
            .and_then(|copy| keys.words_match(cx.compute, i, copy.as_slice()));
        self.found = Some(matches!(found, Some(CopyCheck::Matches)));
        self.found_part = None;
        self.found_scan = match found {
            Some(CopyCheck::WrongWord(k)) => Some(Differs::Word(k)),
            Some(CopyCheck::AnotherSeed(_)) => Some(Differs::AnotherSeed),
            Some(CopyCheck::Matches) | None => None,
        };
    }
}

use crate::Press;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Shown, Style};
use faraday_port::Text;
use faraday_present::aids::Aids;
use faraday_present::{
    ChoiceLine, FlowPress, PickDecl, PickTake, Present, ShowFlow, Take, TakeCode, TakeFile,
    TakeState, TakeWrite, WriteState,
};
use faraday_strings::Strings;

use crate::{
    CheckFlow, CheckPress, CheckRefusal, CheckStep, Format, Messages, Model, Outcome, Page,
    SignAnswer, SignFlow, SignPress, SignRefusal, SignStep, Source, State, Verdict, Why,
};

type SignOf = FlowPress<SignStep, SignPress>;
type CheckOf = FlowPress<CheckStep, CheckPress>;

/// A line `present` wrote, as the kit shows it.
fn said(line: Line) -> Shown<'static> {
    match line {
        Line::Fixed(s) => Shown::plain(s),
        Line::Filled(t) => Shown::made(t),
    }
}

fn format_name(f: Format, s: &Strings) -> &'static str {
    match f {
        Format::Bip322 => s.messages_bip_322,
        Format::Bip137 => s.messages_bip_137,
    }
}

fn caution<'s, A>(text: Shown<'s>) -> CautionModel<'s> {
    let _ = core::marker::PhantomData::<A>;
    CautionModel {
        text,
        size: CautionSize::Body,
    }
}

impl Worded for SignRefusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        let named = |line: &str, fp: &[u8; 4]| {
            let hex: String = fp.iter().map(|b| format!("{b:02x}")).collect(); // public text: a fingerprint
            Line::Filled(Text::fill(line, &[&Text::of(&hex)]))
        };
        Line::Fixed(match self {
            SignRefusal::Held(_) => s.message_waits_backup,
            SignRefusal::KeyNotLoaded => s.wallet_the_wallet_s_key,
            SignRefusal::NotYourKey(fp) => return named(s.wallet_not_your_key, fp),
            SignRefusal::CannotDerive(fp) => return named(s.message_key_cannot_derive, fp),
            SignRefusal::NotThisAddress(fp) => return named(s.message_key_not_this_address, fp),
            SignRefusal::Signing(why) => why_text(*why, s),
            SignRefusal::NoSuchWallet => s.wallet_no_such_wallet,
            SignRefusal::NotSingleKey => s.message_single_key_only,
            SignRefusal::MessagesAre => s.wallet_messages_are,
            SignRefusal::Waiting => s.messages_signing_waits,
            SignRefusal::KeyNotHeld => s.message_key_not_held,
            SignRefusal::WaitsBackup => s.message_waits_backup,
            SignRefusal::NoKey => s.wallet_the_wallet_has,
            SignRefusal::NoOrigin => s.wallet_the_wallet_s_xpub,
            SignRefusal::NoPath => s.wallet_the_wallet_s,
            SignRefusal::NoneChosen => s.message_none_chosen,
            SignRefusal::NotWritten => s.message_not_written,
            SignRefusal::FormatNotAllowed => s.message_error_unsupported_format,
            SignRefusal::LockStopped => s.sign_lock_stopped,
            SignRefusal::FileGone => s.decode_file_gone,
            SignRefusal::NotText => s.address_check_not_text,
            SignRefusal::Typed => s.message_clear_typed,
            SignRefusal::TooLong => s.message_too_long,
        })
    }
}

impl Refused for SignRefusal {}

impl Worded for CheckRefusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            CheckRefusal::NoWallet => s.check_not_an_address,
            CheckRefusal::FileGone => s.decode_file_gone,
            CheckRefusal::NotText => s.address_check_not_text,
            CheckRefusal::PastedNothing => s.pasted_nothing,
        })
    }
}

impl Refused for CheckRefusal {}

impl Present for Messages {
    type Model<'s> = Model<'s>;

    /// The page on show: Sign a message, or Check a signed message.
    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        Messages::present_page(state, state.page, view, show)
    }

    /// The aids the flow on show handed (`ShowFlow::aids`), lifted as its presses are.
    fn aids<'s>(model: &Model<'s>, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match model {
            Model::Sign(m) => Aids::flow(m).lifted(Press::Sign),
            Model::Check(m) => Aids::flow(m).lifted(Press::Check),
        }
    }
}

impl Messages {
    /// The page the frame shows, whichever page the feature was last told of: the frame's Back
    /// and Forward reopen a page without telling the feature.
    pub fn present_page<'s>(
        state: &'s State,
        page: Page,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Model<'s> {
        match page {
            Page::Message => Model::Sign(Box::new(<SignFlow as Present>::present(
                &state.sign,
                view,
                show,
            ))),
            Page::CheckMessage => Model::Check(Box::new(<CheckFlow as Present>::present(
                &state.check,
                view,
                show,
            ))),
        }
    }
}

fn sign_button<'s>(
    flow: &SignFlow,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: SignPress,
    chosen: bool,
) -> ButtonModel<'s, SignOf> {
    let own = crate::SignOwn::from(press.clone());
    let offered = match <SignFlow as StepFlow>::refuses(flow, &own, view) {
        None => Offered::Yes(FlowPress::Own(press)),
        Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
    };
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered,
        chosen,
        icon: None,
    }
}

impl SignFlow {
    /// The Address card: the receive index. The wallets are the step's pick (`ShowFlow::pick`).
    fn address_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, SignOf>> {
        let s = show.strings();
        let session = view.session;
        let mut blocks = Vec::new();
        // An address a check found at the key's full path: its path and the address, and no
        // index to step; choosing a wallet above leaves it.
        if let Some(path) = self.key_path() {
            blocks.push(Block::Fact {
                label: Shown::plain(s.address_check_path),
                value: Shown::made(path),
                mono: true,
            });
            if !self.address().is_empty() {
                blocks.push(Block::Fact {
                    label: Shown::plain(s.app_address),
                    value: Shown::plain(self.address()),
                    mono: true,
                });
            }
            return blocks;
        }
        if let Some((id, index)) = self.chosen()
            && let Some(w) = session.wallet(id)
        {
            blocks.push(Block::Fact {
                label: Shown::made(Text::fill(
                    s.message_receive_address,
                    &[&Text::num(u64::from(index))],
                )),
                value: if self.address().is_empty() {
                    Shown::plain(&w.name)
                } else {
                    Shown::plain(self.address())
                },
                mono: !self.address().is_empty(),
            });
            let mut less = sign_button(
                self,
                view,
                s.messages_previous_address,
                Style::Tonal,
                SignPress::Index(-1),
                false,
            );
            if index == 0 {
                less.offered = Offered::No;
            }
            blocks.push(Block::Buttons(vec![
                less,
                sign_button(
                    self,
                    view,
                    s.messages_next_address,
                    Style::Tonal,
                    SignPress::Index(1),
                    false,
                ),
            ]));
        }
        blocks
    }

    /// The Message card: what is written, its length, Scan and Continue.
    fn text_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, SignOf>> {
        let s = show.strings();
        let field = self.message();
        let r = field.read(0);
        let e = r.window_edit();
        let mut blocks = vec![Block::Field(faraday_organisms::FieldModel {
            keys: faraday_organisms::KeyFn::new(
                faraday_organisms::Typing::Public(faraday_organisms::PublicField::Message),
                |t| FlowPress::Own(SignPress::FieldKey(t)),
            )
            .of(faraday_organisms::KeyKind::Text)
            .placed(|p| {
                FlowPress::Own(SignPress::Field(faraday_text_field::Press::placed(
                    p.to, p.double, p.drag,
                )))
            }),
            label: Some(Shown::plain(s.app_message)),
            text: Shown::made(Text::of(&r.shown_window())),
            focused: true,
            error: None,
            offered: Offered::Yes(FlowPress::Own(SignPress::Field(
                faraday_text_field::Press::Field,
            ))),
            edit: Some(faraday_organisms::FieldEdit {
                first: r.first(),
                caret: e.caret,
                anchor: e.anchor,
            }),
        })];
        if !field.is_empty() {
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.message_characters,
                &[&Text::num(field.chars() as u64)],
            ))));
        }
        blocks.push(Block::Buttons(vec![sign_button(
            self,
            view,
            s.message_scan,
            Style::Tonal,
            SignPress::Scan,
            false,
        )]));
        blocks
    }

    /// The Format card: BIP-322 and BIP-137, dimmed where the wallet's script cannot sign in it.
    fn format_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, SignOf>> {
        let s = show.strings();
        let choice = |f: Format| {
            sign_button(
                self,
                view,
                format_name(f, s),
                Style::Tonal,
                SignPress::Format(f),
                self.format() == f,
            )
        };
        vec![Block::Buttons(vec![
            choice(Format::Bip322),
            choice(Format::Bip137),
        ])]
    }

    /// The Signature card: Sign the message, what refused it, and Another message.
    fn signature_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, SignOf>> {
        let s = show.strings();
        let mut blocks = Vec::new();
        if let Some(why) = self.problem() {
            blocks.push(Block::Refused(said(why.words(show))));
        }
        if !self.shown().is_empty() {
            blocks.push(Block::Fact {
                label: Shown::plain(s.app_message),
                value: Shown::secret(self.shown()),
                mono: false,
            });
        }
        if let Some(made) = self.signature() {
            blocks.push(Block::Fact {
                label: Shown::plain(s.message_signature),
                value: Shown::plain(&made.signature),
                mono: true,
            });
        }
        blocks.push(Block::Buttons(vec![
            sign_button(
                self,
                view,
                s.message_sign_the_message,
                Style::Filled,
                SignPress::Sign,
                false,
            ),
            sign_button(
                self,
                view,
                s.catalog_another_message,
                Style::Tonal,
                SignPress::Another,
                false,
            ),
        ]));
        blocks
    }
}

impl ShowFlow for SignFlow {
    type Press = SignPress;

    /// The Address step's pick: each wallet that can be listed, with why where it cannot sign
    /// (a key not held, one waiting for its backup, a wallet of several keys).
    fn pick<'s>(
        &'s self,
        at: SignStep,
        _view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, SignPress>> {
        if at != SignStep::Address {
            return None;
        }
        let of_key = self.of_key();
        let chosen = self.chosen().map(|(id, _)| id);
        Some(
            PickDecl::new(show.strings().message_which_wallet).wallets_in(move |w, view, show| {
                crate::sign::lists(of_key, w).then(|| {
                    let take = PickTake::of(chosen == Some(w.id), SignPress::Wallet(w.id));
                    match crate::sign::pick(view, w.id) {
                        None => take,
                        Some(why) => take.refused_by(why.words(show)),
                    }
                })
            }),
        )
    }

    fn onward_label(&self, _at: SignStep, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        show.strings().message_continue
    }

    fn title(&self, step: SignStep, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            SignStep::Address => s.app_address,
            SignStep::Text => s.app_message,
            SignStep::Format => s.app_format,
            SignStep::Signature => s.app_signature,
        })
    }

    fn choice(&self, a: &SignAnswer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            SignAnswer::Wallet(name) => Line::Filled(name.duplicate()),
            SignAnswer::Written(first) => {
                Line::Filled(Text::formatted(format_args!("\"{}\"", first.as_str())))
            }
            SignAnswer::Format(f) => Line::Fixed(format_name(*f, s)),
        })
    }

    fn take<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Option<Take<'s, SignOf>> {
        if self.at() != SignStep::Signature || self.signature().is_none() || self.file_refused() {
            return None;
        }
        let s = show.strings();
        let medium = show.medium(view.facts.medium);
        let (noun, a) = (medium.noun(), medium.a_noun());
        let stick = !view.facts.sticks.listed.is_empty();
        // The file stands in the Outbox until the visit has written it and the session let it go.
        let waits = self
            .file()
            .is_some_and(|name| view.session.outbox().iter().any(|f| f.name == *name));
        let held = self.file_held();
        let (file, state) = match (self.file(), waits) {
            (Some(name), true) if held => (
                Some((
                    name,
                    TakeState::Waiting(Shown::plain(s.messages_file_waits_backup)),
                )),
                WriteState::Off,
            ),
            (Some(name), true) => {
                let tag = match (stick, self.wrote()) {
                    (false, _) => Shown::made(Text::fill(s.files_waiting_medium, &[a])),
                    (true, _) => Shown::plain(""),
                };
                let state = match (stick, self.wrote()) {
                    (true, false) => WriteState::Ready,
                    (true, true) => WriteState::Writing,
                    (false, _) => WriteState::Off,
                };
                (Some((name, TakeState::Waiting(tag))), state)
            }
            (Some(name), false) if self.wrote() => (
                Some((
                    name,
                    TakeState::Written(Shown::plain(s.pull_line_written_checked)),
                )),
                WriteState::Written,
            ),
            _ => (None, WriteState::Off),
        };
        let label = match state {
            WriteState::Written => s.pull_line_written_checked,
            WriteState::Writing => s.take_away_writing,
            WriteState::Ready | WriteState::Off => "",
        };
        let write = file.is_some().then(|| TakeWrite {
            label: if label.is_empty() {
                Shown::made(Text::fill(s.take_away_write, &[noun]))
            } else {
                Shown::plain(label)
            },
            state,
            press: FlowPress::Own(SignPress::Write),
        });
        Some(Take {
            head: Shown::plain(s.take_away_head),
            files: file
                .into_iter()
                .map(|(name, state)| TakeFile {
                    name: Shown::made(name.duplicate()),
                    line: Shown::plain(s.message_signed_message),
                    state,
                })
                .collect(),
            codes: vec![TakeCode {
                name: Shown::plain(s.message_signed_message),
                line: Shown::plain(s.take_away_code),
                tag: Shown::plain(s.show_as_qr),
                offered: if held {
                    Offered::Refused(
                        FlowPress::Own(SignPress::Qr),
                        faraday_present::refused(&SignRefusal::WaitsBackup),
                    )
                } else {
                    Offered::Yes(FlowPress::Own(SignPress::Qr))
                },
            }],
            write,
            next: Vec::new(),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, SignOf> {
        Content(match self.at() {
            SignStep::Address => self.address_card(view, show),
            SignStep::Text => self.text_card(view, show),
            SignStep::Format => self.format_card(view, show),
            SignStep::Signature => self.signature_card(view, show),
        })
    }
}

fn check_button<'s>(
    flow: &CheckFlow,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: CheckPress,
) -> ButtonModel<'s, CheckOf> {
    let own = crate::CheckOwn::from(press.clone());
    let offered = match <CheckFlow as StepFlow>::refuses(flow, &own, view) {
        None => Offered::Yes(FlowPress::Own(press)),
        Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
    };
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered,
        chosen: false,
        icon: None,
    }
}

fn why_text(why: Why, s: &Strings) -> &'static str {
    match why {
        Why::UnsupportedFormat => s.message_error_unsupported_format,
        Why::UnsupportedVariant => s.message_error_unsupported_variant,
        Why::UnsupportedAddress => s.message_error_unsupported_address,
        Why::Malformed => s.message_error_malformed,
        Why::Invalid => s.message_error_invalid,
    }
}

impl CheckFlow {
    /// The Pick card (`main`'s `check_message` landing): what the step asks where the Inbox holds
    /// no signed message's file (the files themselves are the step's pick, which the fill
    /// lists), why the last file pressed was not checked, and Scan.
    fn pick_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, CheckOf>> {
        let s = show.strings();
        let mut ways = vec![check_button(
            self,
            view,
            s.message_scan,
            Style::Tonal,
            CheckPress::Scan,
        )];
        // Paste only where the product has a clipboard (Faraday Demo).
        if view.facts.abilities.clipboard {
            ways.push(check_button(
                self,
                view,
                s.scan_paste,
                Style::Outlined,
                CheckPress::Paste,
            ));
        }
        ways.push(check_button(
            self,
            view,
            s.parts_open_files,
            Style::Outlined,
            CheckPress::Files,
        ));
        ways.extend(faraday_present::stick_way::bring_in(
            view,
            show,
            FlowPress::Own(CheckPress::Stick),
        ));
        let mut blocks = Vec::new();
        if crate::check::holds_message(view) {
            blocks.push(Block::Buttons(ways));
        } else {
            blocks.push(Block::Empty(EmptyModel {
                line: Shown::plain(s.check_no_signed_message),
                ways,
            }));
        }
        if let Some(why) = self.problem() {
            blocks.push(Block::Lost(caution::<CheckOf>(said(why.words(show)))));
        }
        blocks
    }

    /// The Result card: what the check made of the message, and where the address was found.
    fn result_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, CheckOf>> {
        let s = show.strings();
        let mut blocks = Vec::new();
        match self.shown() {
            None => blocks.push(Block::Empty(EmptyModel {
                line: Shown::plain(s.check_no_signed_message),
                ways: Vec::new(),
            })),
            Some((_, Outcome::NotSigned)) => {
                blocks.push(Block::Lost(caution::<CheckOf>(Shown::made(Text::fill(
                    s.check_not_a_signed,
                    &[view.session.keys().network().name()],
                )))));
            }
            Some((name, Outcome::Checked(report))) => {
                blocks.push(Block::Fact {
                    label: Shown::plain(s.check_file),
                    value: match name {
                        Source::Named(name) => Shown::plain(name),
                        Source::Scanned => Shown::plain(s.decode_scanned_source),
                        Source::Pasted => Shown::plain(s.mscheck_pasted),
                    },
                    mono: false,
                });
                blocks.push(Block::Fact {
                    label: Shown::plain(s.check_address),
                    value: Shown::plain(&report.address),
                    mono: true,
                });
                blocks.push(Block::Fact {
                    label: Shown::plain(s.check_message),
                    value: Shown::plain(&report.shown),
                    mono: false,
                });
                match report.verdict {
                    Verdict::Valid(f) => {
                        blocks.push(Block::Good(caution::<CheckOf>(Shown::made(Text::fill(
                            s.check_signature_valid,
                            &[format_name(f, s)],
                        )))));
                        blocks.push(Block::Caution(caution::<CheckOf>(Shown::plain(
                            s.check_a_valid_signature,
                        ))));
                    }
                    Verdict::Refused(why) => blocks.push(Block::Lost(caution::<CheckOf>(
                        Shown::plain(why_text(why, s)),
                    ))),
                }
                let wallet = report
                    .found
                    .and_then(|f| view.session.wallet(f.wallet).map(|w| (f, w)));
                if wallet.is_none() {
                    blocks.push(Block::Fact {
                        label: Shown::plain(s.check_wallet),
                        value: Shown::plain(s.check_not_an_address),
                        mono: false,
                    });
                }
                if let Some((found, w)) = wallet {
                    let chain = if found.change {
                        s.check_change
                    } else {
                        s.check_receive
                    };
                    blocks.push(Block::Fact {
                        label: Shown::plain(s.check_wallet),
                        value: Shown::made(Text::formatted(format_args!(
                            "{} · {} {}/{}",
                            w.name.as_str(),
                            chain,
                            u8::from(found.change),
                            found.index
                        ))),
                        mono: false,
                    });
                    blocks.push(Block::Buttons(vec![check_button(
                        self,
                        view,
                        s.backups_open_wallet,
                        Style::Tonal,
                        CheckPress::OpenWallet,
                    )]));
                }
            }
        }
        blocks.push(Block::Buttons(vec![check_button(
            self,
            view,
            s.catalog_another_message,
            Style::Tonal,
            CheckPress::Another,
        )]));
        blocks
    }
}

impl ShowFlow for CheckFlow {
    type Press = CheckPress;

    fn onward_label(&self, _at: CheckStep, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        show.strings().flow_done
    }

    fn title(&self, step: CheckStep, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            CheckStep::Pick => s.check_message,
            CheckStep::Result => s.decode_card_result,
        })
    }

    fn choice(&self, a: &Source, show: &Show<'_>) -> ChoiceLine {
        ChoiceLine::plain(match a {
            Source::Named(name) => Line::Filled(name.duplicate()),
            Source::Scanned => Line::Fixed(show.strings().decode_scanned_source),
            Source::Pasted => Line::Fixed(show.strings().mscheck_pasted),
        })
    }

    /// Practice's Use a sample on the pick, where the app has samples (Faraday Demo): the sample
    /// signed message comes into the Inbox, which the pick lists. Handed to the host strip, never
    /// drawn in the card.
    fn aids<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, CheckOf> {
        let s = show.strings();
        let mut aids = Aids::new(view);
        if self.at() == CheckStep::Pick && view.mode.samples.is_some() {
            let b = check_button(
                self,
                view,
                s.use_a_sample,
                Style::Outlined,
                CheckPress::Sample,
            );
            aids.offer(b.label, Shown::plain(s.samples_aid_short), b.offered);
        }
        aids
    }

    /// The Pick step takes a signed message's file of the Inbox (04 §12.6.10): the fill lists
    /// each, a press reading it; none where the Inbox holds none, and the card says so.
    fn pick<'s>(
        &'s self,
        at: CheckStep,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, CheckPress>> {
        if at != CheckStep::Pick || !crate::check::holds_message(view) {
            return None;
        }
        Some(
            PickDecl::new(show.strings().decode_choose_message).files(|f| {
                (f.kind == FileKind::Message)
                    .then(|| PickTake::of(false, CheckPress::File(f.id)).opens())
            }),
        )
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, CheckOf> {
        Content(match self.at() {
            CheckStep::Pick => self.pick_card(view, show),
            CheckStep::Result => self.result_card(view, show),
        })
    }
}

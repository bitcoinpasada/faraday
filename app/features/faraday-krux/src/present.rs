use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldEdit, FieldModel, Icon, KeyFn, Offered,
    RevealForm, RowModel, Shown, Style, SwitchModel,
};
use faraday_pass_field::Which;
use faraday_present::take_away;
use faraday_present::{
    ChoiceLine, FlowPress, PickDecl, PickTake, ShowFlow, Take, TakeNext, pass_model_keyed,
};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::read::Stage;
use crate::rules::{BY_HAND_MAX_SIDE, IdChoice, Problem, side, sizes};
use crate::state::{Check, Field, Said, Source};
use crate::{Answer, Krux, Own, Press, Refusal, Slot, Step};

type Pressed = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Refusal::Stick => s.read_need_no_stick,
            Refusal::NoKey => s.kef_tool_not_this_key,
            Refusal::NoAddress => s.code_view_no_address,
            Refusal::Differs(fp) => {
                return Line::Filled(Text::fill(s.wallet_silent_differs, &[fp.as_str()]));
            }
            Refusal::NoWallet => s.code_view_that_wallet,
            Refusal::Check => s.kef_refuse_passphrase,
            Refusal::Empty => s.kef_refuse_empty,
            Refusal::TooLong => s.krux_text_too_long,
            Refusal::Passphrase => s.kef_refuse_passphrase,
            Refusal::Options(Problem::Count) => s.kef_refuse_count,
            Refusal::Options(Problem::Id) => s.kef_refuse_id,
            Refusal::Options(Problem::Version) => s.kef_refuse_version,
        })
    }
}

impl Refused for Refusal {}

fn time_text(s: &'static Strings, count: u32, rate_ms: u64) -> Text {
    let ms = u64::from(count) * rate_ms / crate::state::TIMED_ROUNDS;
    if ms < 1000 {
        Text::of(s.kef_under_a_second)
    } else if ms < 120_000 {
        Text::fill(s.kef_seconds, &[&Text::num(ms / 1000)])
    } else {
        Text::fill(s.kef_minutes, &[&Text::num(ms / 60_000)])
    }
}

/// A line the flow worded, as text.
fn said(line: Line) -> Text {
    match line {
        Line::Fixed(s) => Text::of(s),
        Line::Filled(t) => t,
    }
}

fn lost<'s>(text: &'static str) -> Block<'s, Pressed> {
    Block::Lost(CautionModel {
        text: Shown::plain(text),
        size: CautionSize::Body,
    })
}

/// Why what the last code held went nowhere: its kind is not taken here, or the description was
/// not loaded.
fn not_taken<'s>(why: &crate::Handed, s: &'static Strings) -> Block<'s, Pressed> {
    let text = match why {
        crate::Handed::NotTaken(kind) => {
            Text::fill(s.krux_handed, &[faraday_scan_part::said::label(*kind, s)])
        }
        crate::Handed::NotLoaded(why) => Text::fill(s.read_not_loaded, &[why.as_str()]),
    };
    Block::Lost(CautionModel {
        text: Shown::made(text),
        size: CautionSize::Body,
    })
}

fn pass<'s>(flow: &'s Krux, slot: Slot, which: Which, view: &View<'_>) -> Block<'s, Pressed> {
    // Typing goes to one field: the Options' own while one of them has it.
    let typing = flow.typing.is_none();
    let read = flow.pass(slot).read(which, typing, view);
    Block::Pass(match slot {
        Slot::Read => pass_model_keyed(
            read,
            |p| FlowPress::Own(Press::Pass(Slot::Read, p)),
            KeyFn::new(faraday_organisms::Typing::Private, |t| {
                FlowPress::Own(Press::Key(Slot::Read, t))
            }),
        ),
        Slot::Text => pass_model_keyed(
            read,
            |p| FlowPress::Own(Press::Pass(Slot::Text, p)),
            KeyFn::new(faraday_organisms::Typing::Private, |t| {
                FlowPress::Own(Press::Key(Slot::Text, t))
            }),
        ),
        Slot::Make => pass_model_keyed(
            read,
            |p| FlowPress::Own(Press::Pass(Slot::Make, p)),
            KeyFn::new(faraday_organisms::Typing::Private, |t| {
                FlowPress::Own(Press::Key(Slot::Make, t))
            }),
        ),
        Slot::Check => pass_model_keyed(
            read,
            |p| FlowPress::Own(Press::Pass(Slot::Check, p)),
            KeyFn::new(faraday_organisms::Typing::Private, |t| {
                FlowPress::Own(Press::Key(Slot::Check, t))
            }),
        ),
    })
}

/// A typed, public field of the Options: the rounds, or the label.
fn typed_field<'s>(
    flow: &'s Krux,
    which: Field,
    label: &'static str,
    view: &View<'_>,
) -> Block<'s, Pressed> {
    let field = match which {
        Field::Rounds => flow.rounds.field(),
        Field::Label => &flow.label,
    };
    let read = field.read(view.clock.now_ms);
    let edit = read.window_edit();
    let keys = match which {
        Field::Rounds => KeyFn::new(
            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Number),
            |t| FlowPress::Own(Press::Typed(Field::Rounds, t)),
        ),
        Field::Label => KeyFn::new(
            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Label),
            |t| FlowPress::Own(Press::Typed(Field::Label, t)),
        ),
    };
    Block::Field(FieldModel {
        keys: keys.placed(move |p| {
            FlowPress::Own(Press::Field(
                which,
                faraday_text_field::Press::placed(p.to, p.double, p.drag),
            ))
        }),
        label: Some(Shown::plain(label)),
        text: Shown::made(Text::of(read.window())),
        focused: flow.typing == Some(which),
        error: None,
        offered: Offered::Yes(FlowPress::Own(Press::Field(
            which,
            faraday_text_field::Press::Field,
        ))),
        edit: Some(FieldEdit {
            first: read.first(),
            caret: edit.caret,
            anchor: edit.anchor,
        }),
    })
}

/// A button whose press the flow's own refusals gate.
fn button<'s>(
    flow: &Krux,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
    chosen: bool,
) -> ButtonModel<'s, Pressed> {
    let own = Own::from(press.clone());
    let offered = match <Krux as StepFlow>::refuses(flow, &own, view) {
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

/// Open, or Open anyway once a count above what Krux writes has been asked about
/// (`seeds/kef.rs:867-871`).
fn open_button<'s>(
    flow: &Krux,
    view: &View<'_>,
    read: &crate::read::Read,
    s: &'static Strings,
) -> ButtonModel<'s, Pressed> {
    let label = if read.code.high() && read.sure {
        s.kef_open_anyway
    } else {
        s.kef_open
    };
    button(flow, view, label, Style::Filled, Press::Open, false)
}

impl Krux {
    /// The Read card: Files' codes, or the code held with its header and the passphrase asked.
    fn read_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let Some(read) = self.read.as_ref() else {
            let load = view.facts.may_load_keys();
            // The files to read are the step's pick (`ShowFlow::pick`).
            let mut blocks = Vec::new();
            if self.not_code {
                blocks.push(lost(s.kef_read_not_code));
            }
            if let Some(why) = &self.handed {
                blocks.push(not_taken(why, s));
            }
            if load {
                blocks.push(Block::Buttons(vec![button(
                    self,
                    view,
                    s.kef_read_scan,
                    Style::Tonal,
                    Press::Scan,
                    false,
                )]));
            }
            return blocks;
        };
        let code = &read.code;
        let id = faraday_scan_part::krux_id(&code.id);
        let mut blocks = vec![
            Block::Heading(Shown::made(match self.rate {
                Some(rate) => Text::fill(
                    s.kef_count_fact,
                    &[
                        &Text::num(u64::from(code.count)),
                        &time_text(s, code.count, rate),
                    ],
                ),
                None => Text::fill(s.kef_count_only, &[&Text::num(u64::from(code.count))]),
            })),
            Block::Heading(Shown::made(Text::fill(s.kef_id_line, &[&id]))),
        ];
        match read.stage() {
            Stage::Ask => {
                blocks.push(Block::Heading(Shown::plain(if read.hex {
                    s.kef_hex
                } else {
                    s.kef_passphrase
                })));
                blocks.push(pass(self, Slot::Read, Which::First, view));
                if read.failed {
                    blocks.push(lost(s.kef_failed));
                }
                if read.held {
                    blocks.push(lost(s.krux_held));
                }
                if read.bad_hex {
                    blocks.push(lost(s.kef_hex_bad));
                }
                if read.blocked {
                    blocks.push(lost(s.read_need_no_stick));
                }
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        if read.hex {
                            s.kef_enter_text
                        } else {
                            s.kef_enter_hex
                        },
                        Style::Tonal,
                        Press::Hex,
                        false,
                    ),
                    button(
                        self,
                        view,
                        s.kef_cancel,
                        Style::Outlined,
                        Press::CancelRead,
                        false,
                    ),
                    open_button(self, view, read, s),
                ]));
            }
            Stage::Working => {
                blocks.push(Block::Buttons(vec![button(
                    self,
                    view,
                    s.kef_cancel,
                    Style::Outlined,
                    Press::CancelRead,
                    false,
                )]));
            }
            Stage::Offer => {
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        s.kef_cancel,
                        Style::Outlined,
                        Press::CancelRead,
                        false,
                    ),
                    button(
                        self,
                        view,
                        s.kef_not_encrypted,
                        Style::Tonal,
                        Press::NotEncrypted,
                        false,
                    ),
                    open_button(self, view, read, s),
                ]));
            }
            Stage::Note | Stage::Bytes => {
                let bytes = read.stage() == Stage::Bytes;
                let label = Shown::plain(if bytes {
                    s.kef_bytes_title
                } else {
                    s.kef_note_title
                });
                // The value is lent to the drawing only while the eye is open.
                let lent = read
                    .shown
                    .as_ref()
                    .filter(|_| self.reveal.is_open(()))
                    .map(|t| t.as_str());
                let eye = button(self, view, s.krux_show, Style::Tonal, Press::Eye, false);
                blocks.push(faraday_present::reveal::block(
                    &self.reveal,
                    (),
                    vec![(label, lent)],
                    bytes,
                    RevealForm::Button {
                        offered: eye.offered,
                        show: Shown::plain(s.krux_show),
                        hide: Shown::plain(s.krux_hide),
                    },
                ));
                if read.retried {
                    blocks.push(Block::Heading(Shown::plain(s.kef_retried)));
                }
                // A note may be a passphrase, and one of 16 or 32 bytes may be a seed that reads
                // as text (`docs/KEF.md` §6); bytes go no further.
                if !bytes {
                    let mut uses = vec![button(
                        self,
                        view,
                        s.kef_use_passphrase,
                        Style::Tonal,
                        Press::UsePassphrase,
                        false,
                    )];
                    if read.note_seed_sized() {
                        uses.push(button(
                            self,
                            view,
                            s.kef_read_as_seed,
                            Style::Tonal,
                            Press::ReadAsSeed,
                            false,
                        ));
                    }
                    blocks.push(Block::Buttons(uses));
                }
            }
        }
        blocks
    }

    /// The Read card as the sheet over another page draws it: the code read, or that what the last
    /// one held is not taken here. It offers no other code: the page under it does.
    pub(crate) fn sheet_card<'s>(
        &'s self,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressed>> {
        if self.read.is_none() {
            return self
                .handed
                .as_ref()
                .map(|why| not_taken(why, s))
                .into_iter()
                .collect();
        }
        self.read_card(view, s)
    }

    /// The Make card: the passphrase twice, the options, and Make the code, which is not
    /// pressable until the session owner seals.
    fn make_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        if self.making() {
            return vec![Block::Buttons(vec![button(
                self,
                view,
                s.kef_cancel,
                Style::Outlined,
                Press::CancelMake,
                false,
            )])];
        }
        // The dice entry stands in the card's place while it is open: the composite that hosts it
        // fills its blocks in.
        if self.rolling() {
            return Vec::new();
        }
        let o = &self.options;
        let mut blocks = vec![
            Block::Buttons(vec![button(
                self,
                view,
                s.kef_form_dice,
                Style::Tonal,
                Press::Dice,
                false,
            )]),
            Block::Heading(Shown::plain(s.kef_passphrase)),
            pass(self, Slot::Make, Which::First, view),
            Block::Heading(Shown::plain(s.kef_passphrase_again)),
            pass(self, Slot::Make, Which::Again, view),
            Block::Heading(Shown::plain(s.kef_opt_version)),
        ];
        let modes = vec![
            button(
                self,
                view,
                s.kef_mode_gcm,
                Style::Tonal,
                Press::Version(20),
                o.version == 20,
            ),
            button(
                self,
                view,
                s.kef_mode_ecb,
                Style::Tonal,
                Press::Version(5),
                o.version == 5,
            ),
        ];
        blocks.push(Block::Buttons(modes));
        if o.low_offered() {
            let low = button(self, view, s.kef_opt_low, Style::Tonal, Press::Low, o.low);
            blocks.push(Block::Switch(SwitchModel {
                on: o.low,
                offered: low.offered,
                label: low.label,
            }));
        }
        blocks.push(Block::Heading(Shown::plain(s.kef_opt_rounds)));
        blocks.push(typed_field(self, Field::Rounds, s.kef_opt_rounds, view));
        blocks.push(Block::Heading(Shown::plain(s.kef_opt_id)));
        let mut ids = vec![
            button(
                self,
                view,
                s.kef_opt_id_random8,
                Style::Tonal,
                Press::Id(8),
                o.id == IdChoice::Random(8),
            ),
            button(
                self,
                view,
                s.kef_opt_id_random16,
                Style::Tonal,
                Press::Id(16),
                o.id == IdChoice::Random(16),
            ),
        ];
        let fingerprint = match self.source {
            Source::Key(..) => true,
            Source::Wallet(_) => self.of_wallet.fp.is_some(),
            Source::Typed => false,
        };
        if fingerprint {
            ids.push(button(
                self,
                view,
                s.kef_opt_id_fingerprint,
                Style::Tonal,
                Press::IdKey,
                matches!(o.id, IdChoice::WordsFingerprint | IdChoice::Fingerprint(_)),
            ));
        }
        let labelled = matches!(o.id, IdChoice::Label(_));
        ids.push(button(
            self,
            view,
            s.kef_opt_id_label,
            Style::Tonal,
            Press::IdLabel,
            labelled,
        ));
        blocks.push(Block::Buttons(ids));
        if labelled {
            blocks.push(typed_field(self, Field::Label, s.kef_opt_label, view));
        }
        let plain = self.plain_len(view);
        let sides = sizes(o, plain);
        blocks.push(Block::Heading(Shown::plain(s.krux_sizes)));
        // No sheet takes these contents: the list's one line says so.
        let now = side(o, plain);
        blocks.push(Block::List {
            rows: sides
                .iter()
                .filter_map(|(side, _)| {
                    let n = Text::num(*side as u64);
                    u8::try_from(*side).ok().map(|side_u8| RowModel {
                        headline: Shown::made(Text::fill(s.kef_opt_side, &[&n, &n])),
                        supporting: Shown::made(Text::fill(s.kef_by_hand_sheet, &[&n, &n])),
                        trailing: None,
                        offered: Offered::Yes(FlowPress::Own(Press::Size(side_u8))),
                        chosen: now == Some(*side),
                        whole: false,
                        chevron: false,
                    })
                })
                .collect(),
            empty: EmptyModel {
                line: Shown::made(no_sheet_line(s)),
                ways: Vec::new(),
            },
        });
        if let Some(said) = self.said {
            blocks.push(lost_filled(said, s));
        }
        blocks
    }
}

/// "By hand: No, Largest: 37 × 37": the line for contents no sheet takes.
fn no_sheet_line(s: &'static Strings) -> Text {
    let n = Text::num(BY_HAND_MAX_SIDE as u64);
    Text::fill(s.krux_no_sheet, &[&Text::fill(s.kef_opt_side, &[&n, &n])])
}

/// What the Make press, the draw or the seal said, in words (`worker/kef_make.rs:208-229`).
fn lost_filled<'s>(said: Said, s: &'static Strings) -> Block<'s, Pressed> {
    let text = match said {
        Said::NoRandom => Shown::plain(s.kef_form_need_random),
        Said::Empty => Shown::plain(s.kef_refuse_empty),
        Said::Passphrase => Shown::plain(s.kef_refuse_passphrase),
        Said::Count => Shown::plain(s.kef_refuse_count),
        Said::Id => Shown::plain(s.kef_refuse_id),
        Said::Version => Shown::plain(s.kef_refuse_version),
        Said::Duplicate(v) => Shown::made(Text::fill(
            s.kef_refuse_duplicate,
            &[&Text::num(u64::from(v))],
        )),
        Said::NulEnd(v) => Shown::made(Text::fill(
            s.kef_refuse_nul_end,
            &[&Text::num(u64::from(v))],
        )),
        Said::Stick => Shown::plain(s.read_need_no_stick),
        Said::NoKey => Shown::plain(s.kef_not_offered),
        Said::NoWallet => Shown::plain(s.code_view_that_wallet),
        Said::NoAddress => Shown::plain(s.code_view_no_address),
        Said::Held => Shown::plain(s.krux_held),
    };
    Block::Lost(CautionModel {
        text,
        size: CautionSize::Body,
    })
}

impl Krux {
    /// The Code card: the code made, as a picture with its version and rounds under it
    /// (`worker/kef_make.rs:295-330`), what a sheet can take of it, Check my code and, where the
    /// code fits a blank template, Copy by hand.
    fn code_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let Some(made) = self.made.as_ref() else {
            return Vec::new();
        };
        let mut blocks = Vec::new();
        if let Source::Key(id, _) = self.source
            && crate::state::key_has_passphrase(view, id)
        {
            blocks.push(Block::Heading(Shown::plain(s.kef_tool_words_only)));
        }
        let copy = button(
            self,
            view,
            s.kef_copy_by_hand,
            Style::Outlined,
            Press::CopyByHand,
            false,
        )
        .offered;
        blocks.extend(faraday_present::kef_code::code_blocks(
            faraday_present::kef_code::CodeCard {
                made,
                copying: self.copying.then_some(faraday_present::kef_code::Copying {
                    pin: self.pin,
                    rows: self.by_rows,
                    pick: |b| FlowPress::Own(Press::Mark(b)),
                    mode: |r| FlowPress::Own(Press::ByRows(r)),
                }),
                copy,
            },
            s,
        ));
        blocks.extend(self.check_card(view, s));
        blocks
    }

    /// Check my code: the passphrase asked once more, and what came of opening the code with it.
    fn check_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        match self.check {
            Check::Idle => vec![Block::Buttons(vec![button(
                self,
                view,
                s.kef_check_my_code,
                Style::Tonal,
                Press::Check,
                false,
            )])],
            // The container's busy line says the code is opening; the card holds only Cancel.
            Check::Comparing => vec![Block::Buttons(vec![button(
                self,
                view,
                s.kef_cancel,
                Style::Outlined,
                Press::CheckSkip,
                false,
            )])],
            Check::Checked => vec![Block::Good(CautionModel {
                text: Shown::plain(s.kef_checked),
                size: CautionSize::Body,
            })],
            Check::Asking | Check::Failed | Check::Other => {
                let mut blocks = vec![
                    Block::Heading(Shown::plain(s.kef_check_pass)),
                    pass(self, Slot::Check, Which::First, view),
                ];
                match self.check {
                    Check::Failed => blocks.push(lost(s.krux_check_failed)),
                    // A key's code that opened to another seed says so, as `main`'s did.
                    Check::Other => blocks.push(lost(match self.source {
                        Source::Typed | Source::Wallet(_) => s.krux_check_other,
                        Source::Key(..) => s.check_made_other_seed,
                    })),
                    Check::Idle | Check::Asking | Check::Comparing | Check::Checked => {}
                }
                blocks.push(Block::Buttons(vec![button(
                    self,
                    view,
                    s.krux_check_skip,
                    Style::Outlined,
                    Press::CheckSkip,
                    false,
                )]));
                blocks
            }
        }
    }
}

impl Krux {
    /// The Contents card: what the code is made of (typed text, or what the pick took), and the
    /// text's field when it is typed.
    fn contents_card<'s>(
        &'s self,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressed>> {
        let mut blocks = Vec::new();
        // The loaded keys and wallets are the step's pick (`ShowFlow::pick`); Type it stands in
        // the card.
        // It stands too where what was picked is gone with nothing else held, so the text can be
        // typed instead.
        if crate::state::any_held(view) || self.source != Source::Typed {
            blocks.push(Block::Buttons(vec![button(
                self,
                view,
                s.kef_tool_type,
                Style::Tonal,
                Press::Source(Source::Typed),
                self.source == Source::Typed,
            )]));
        }
        match self.source {
            Source::Typed => {
                blocks.push(Block::Heading(Shown::plain(s.kef_tool_text)));
                blocks.push(pass(self, Slot::Text, Which::First, view));
            }
            Source::Key(..) | Source::Wallet(_) => {}
        }
        blocks
    }
}

impl ShowFlow for Krux {
    type Press = Press;

    /// The Read step takes a held file that may be a code (From Files), the Contents step a
    /// loaded key or a loaded wallet (04 §12.6.10). A file reads only while keys may load; a key
    /// with no 12 or 24 English words stays, with why, as does a silent payments wallet whose key
    /// waits for its backup.
    fn pick<'s>(
        &'s self,
        at: Step,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, Press>> {
        let s = show.strings();
        match at {
            Step::Read if self.read.is_none() => {
                let stick = (!view.facts.may_load_keys()).then(|| said(Refusal::Stick.words(show)));
                Some(
                    PickDecl::new(s.kef_read_files)
                        .none(s.kef_no_file_in_files)
                        .files(move |f| {
                            let take = f.kind.may_be_krux().then(|| {
                                PickTake::of(false, Press::File(f.id))
                                    .opens()
                                    .line(Text::of(s.kef_open_as))
                            })?;
                            Some(match stick.as_ref() {
                                Some(why) => take.refused(why.duplicate()),
                                None => take,
                            })
                        }),
                )
            }
            Step::Contents if crate::state::any_held(view) => {
                let session = view.session;
                let source = self.source;
                let none = said(Refusal::NoKey.words(show));
                let pick = PickDecl::new(s.kef_tool_which).keys(move |id, k| {
                    let fp = k.fingerprint.0;
                    let take = PickTake::of(
                        source == Source::Key(id, fp),
                        Press::Source(Source::Key(id, fp)),
                    )
                    .head(Text::fill(
                        s.kef_tool_key_pick,
                        &[&faraday_crypto::hex::encode_string(&fp), k.name],
                    ));
                    [match crate::state::key_offered(session, id) {
                        Some(_) => take,
                        None => take.refused(none.duplicate()),
                    }]
                });
                Some(pick.wallets_in(move |w, view, show| {
                    let of = Source::Wallet(w.id);
                    let take = PickTake::of(source == of, Press::Source(of));
                    Some(if faraday_present::wallet_files::address_waits(w, view) {
                        take.refused_by(Refusal::NoAddress.words(show))
                    } else {
                        take
                    })
                }))
            }
            _ => None,
        }
    }

    fn cancel_question(&self, show: &Show<'_>) -> &'static str {
        show.strings().flow_cancel_krux
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Read if self.showing_code() => s.kef_done,
            Step::Read | Step::Contents => s.flow_continue,
            Step::Make => s.kef_form_make,
            Step::Code if self.check.asking() => s.krux_check,
            Step::Code => s.flow_done,
        }
    }

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            Step::Read => s.kef_tool_read,
            Step::Contents => s.kef_tool_contents,
            Step::Make => s.kef_tool_make,
            Step::Code => s.kef_tool_code,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Typed(n) => {
                Line::Filled(Text::fill(s.kef_tool_typed_sum, &[&Text::num(*n as u64)]))
            }
            Answer::Key(name, fp) => Line::Filled(Text::fill(
                s.kef_tool_key_sum,
                &[name, &Text::of(&faraday_crypto::hex::encode_string(fp))],
            )),
            Answer::Wallet(name) => {
                let name = if name.is_empty() {
                    s.wallet_default_name
                } else {
                    name.as_str()
                };
                Line::Filled(Text::fill(s.kef_tool_wallet_sum, &[name]))
            }
        })
    }

    /// The code's files as the Outbox took them, ticked rows with Write to stick, and the tool
    /// again as its one next step (`docs/WORKSPACE.md` §15).
    fn take<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Option<Take<'s, Pressed>> {
        let took = self.took.as_ref().filter(|_| self.at == Step::Code)?;
        let s = show.strings();
        let mut items = vec![];
        if let Some(png) = &took.png {
            items.push((png.clone(), s.take_away_kind_picture));
        }
        items.push((took.file.clone(), s.kind_name_krux_code));
        let files = take_away::placed(view, items, took.wrote);
        let mut take = take_away::files(view, show, files, true, FlowPress::Own(Press::Write))
            .unwrap_or_else(|| Take {
                head: Shown::plain(s.take_away_head),
                files: Vec::new(),
                codes: Vec::new(),
                write: None,
                next: Vec::new(),
            });
        take.next = vec![TakeNext {
            label: Shown::plain(s.kef_tool_make_another_code),
            icon: Icon::Add,
            press: FlowPress::Own(Press::Another),
        }];
        Some(take)
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Read => self.read_card(view, s),
            Step::Contents => self.contents_card(view, s),
            Step::Make => self.make_card(view, s),
            Step::Code => self.code_card(view, s),
        })
    }
}

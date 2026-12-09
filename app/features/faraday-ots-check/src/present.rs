use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    BODY_M, ButtonModel, CautionModel, CautionSize, FieldEdit, FieldModel, FlowText, Offered,
    RowModel, Shown, Style,
};
use faraday_port::Text;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::Strings;

use crate::read::{HashName, Why, hex_of};
use crate::state::{BlockFacts, Field, Item, Named, Verdict, Which};
use crate::{Answer, OtsCheck, Press, Refusal, Step};

type Of = FlowPress<Step, Press>;

fn op_name(op: HashName, s: &Strings) -> &'static str {
    match op {
        HashName::Sha1 => s.ots_op_sha1,
        HashName::Ripemd160 => s.ots_op_ripemd160,
        HashName::Sha256 => s.ots_op_sha256,
        HashName::Keccak256 => s.ots_op_keccak256,
    }
}

fn why_words(why: Why, s: &Strings) -> Line {
    Line::Fixed(match why {
        Why::Version(v) => {
            return Line::Filled(Text::fill(s.ots_err_version, &[&Text::num(u64::from(v))]));
        }
        Why::ProofTooLarge => s.ots_err_proof_too_large,
        Why::TooManyEntries => s.ots_err_too_many_entries,
        Why::TooMuchWork => s.ots_err_too_much_work,
        Why::BadMagic => s.ots_err_bad_magic,
        Why::Truncated => s.ots_err_truncated,
        Why::TrailingBytes => s.ots_err_trailing,
        Why::BadFileHashOp => s.ots_err_file_hash_op,
        Why::FileHashKeccak256 => s.ots_err_file_keccak,
        Why::RepeatedOperation => s.ots_err_repeated_op,
        Why::UnknownOp => s.ots_err_unknown_op,
        Why::EmptyArgument => s.ots_err_empty_argument,
        Why::ArgumentTooLong => s.ots_err_argument_long,
        Why::ResultTooLong => s.ots_err_result_long,
        Why::TooDeep => s.ots_err_too_deep,
        Why::VaruintTooLong => s.ots_err_number,
        Why::HeightTooLarge => s.ots_err_height,
        Why::PayloadTooLong => s.ots_err_payload_long,
        Why::PayloadTrailingBytes => s.ots_err_payload_trailing,
        Why::UriTooLong => s.ots_err_uri_long,
        Why::UriInvalid => s.ots_err_uri_invalid,
        Why::HeaderLength => s.ots_err_header_length,
        Why::HeaderTarget => s.ots_err_header_target,
        Why::HeaderTargetTooEasy => s.ots_err_header_easy,
        Why::HeaderWork => s.ots_err_header_work,
        Why::NotAHeader => s.ots_not_a_header,
        Why::NotAHash => s.ots_not_a_hash,
        Why::FileGone => s.ots_file_gone,
        Why::UnknownNetwork => s.ots_unknown_network,
    })
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Refusal::Busy => s.ots_busy,
            Refusal::FileGone => s.ots_file_gone,
            Refusal::Secret => s.ots_file_secret,
        })
    }
}

impl Refused for Refusal {}

fn said(line: Line) -> Shown<'static> {
    match line {
        Line::Fixed(s) => Shown::plain(s),
        Line::Filled(t) => Shown::made(t),
    }
}

fn caution<'s>(text: Shown<'s>) -> CautionModel<'s> {
    CautionModel {
        text,
        size: CautionSize::Body,
    }
}

fn named_line(n: &Named, s: &Strings) -> Line {
    match n {
        Named::File(t) => Line::Filled(t.duplicate()),
        Named::Typed => Line::Fixed(s.ots_typed),
        Named::Scanned => Line::Fixed(s.ots_scanned),
        Named::DigestFrom(t) => Line::Filled(Text::fill(s.ots_digest_from, &[t])),
    }
}

fn verdict_line(v: Verdict, s: &Strings) -> &'static str {
    match v {
        Verdict::Committed => s.ots_committed,
        Verdict::CommittedDigest => s.ots_committed_digest,
        Verdict::NotCommitted => s.ots_not_committed,
        Verdict::FileDiffers => s.ots_file_differs,
        Verdict::NeedsFile => s.ots_needs_file_short,
    }
}

fn time_text(t: u32) -> Text {
    let days = i64::from(t / 86_400);
    let (y, m, d) = faraday_crypto::date::civil_from_days(days);
    let s = t % 86_400;
    Text::formatted(format_args!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02} UTC",
        s / 3600,
        s % 3600 / 60
    ))
}

fn item_text(i: &Item, s: &Strings) -> Text {
    let n = |h: &u32| Text::num(u64::from(*h));
    match i {
        Item::CountedAlso(h) => Text::fill(s.ots_counted_also, &[&n(h)]),
        Item::Mismatch(h) => Text::fill(s.ots_mismatch, &[&n(h)]),
        Item::NotCounted {
            height,
            op,
            reaches,
        } => Text::fill(
            if *reaches {
                s.ots_not_counted_reaches
            } else {
                s.ots_not_counted
            },
            &[&n(height), op_name(*op, s)],
        ),
        Item::Pending(uri) => Text::fill(s.ots_pending, &[uri]),
        Item::Litecoin(h) => Text::fill(s.ots_litecoin, &[&n(h)]),
        Item::Ethereum(h) => Text::fill(s.ots_ethereum, &[&n(h)]),
        Item::Unknown(tag) => Text::fill(s.ots_unknown, &[&hex_of(tag)]),
        Item::More(k) => Text::fill(s.ots_more, &[&Text::num(*k as u64)]),
        Item::NeedsFile(op) => Text::fill(s.ots_needs_file, &[op_name(*op, s)]),
    }
}

impl OtsCheck {
    /// The files a card offers, one row each, and why the card refused the last value.
    fn files_card<'s>(
        &'s self,
        which: Which,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Vec<Block<'s, Of>> {
        let s = show.strings();
        let chosen_id = match which {
            Which::Proof => self.proof.as_ref().and_then(|g| g.id),
            Which::File => self
                .file
                .as_ref()
                .and_then(|g| g.keyline.or(if g.digest_only { None } else { g.id })),
            Which::Header => self.header.as_ref().and_then(|g| g.id),
        };
        let fits = |k: FileKind| match which {
            Which::Proof => k == FileKind::Other,
            Which::File => true,
            Which::Header => matches!(k, FileKind::Other | FileKind::Text),
        };
        let rows: Vec<RowModel<'s, Of>> = view
            .session
            .inbox()
            .iter()
            .filter(|f| {
                (!f.secret || (which == Which::File && self.stands_for_digest(f))) && fits(f.kind)
            })
            .map(|f| RowModel {
                headline: Shown::made(f.name.duplicate()),
                supporting: Shown::plain(""),
                trailing: None,
                offered: Offered::Yes(FlowPress::Own(Press::Pick(which, f.id))),
                chosen: chosen_id == Some(f.id),
                whole: false,
                chevron: false,
            })
            .collect();
        let mut blocks = vec![Block::List {
            rows,
            empty: EmptyModel {
                line: Shown::plain(s.ots_none_in_files),
                ways: Vec::new(),
            },
        }];
        let k = match which {
            Which::Proof => 0,
            Which::File => 1,
            Which::Header => 2,
        };
        if let Some(why) = self.refused[k] {
            blocks.push(Block::Lost(caution(said(why_words(why, s)))));
        }
        blocks
    }

    fn field_blocks<'s>(&'s self, f: Field, show: &Show<'s>) -> Vec<Block<'s, Of>> {
        let s = show.strings();
        let label = match f {
            Field::Hash => s.ots_hash_label,
            Field::Header => s.ots_header_label,
        };
        let field = match f {
            Field::Hash => &self.hash_text,
            Field::Header => &self.header_text,
        };
        let read = field.read(0);
        let edit = read.window_edit();
        let focused = self.typing == Some(f);
        vec![
            Block::Field(FieldModel {
                keys: faraday_organisms::KeyFn::root(faraday_organisms::Typing::Public(
                    faraday_organisms::PublicField::Message,
                ))
                .placed(|p| {
                    FlowPress::Own(Press::Field(faraday_text_field::Press::placed(
                        p.to, p.double, p.drag,
                    )))
                }),
                label: Some(Shown::plain(label)),
                text: Shown::secret(read.window()),
                focused,
                error: None,
                offered: Offered::Yes(FlowPress::Own(Press::Focus(f))),
                edit: focused.then(|| FieldEdit {
                    first: read.first(),
                    caret: edit.caret,
                    anchor: edit.anchor,
                }),
            }),
            Block::Buttons(vec![ButtonModel {
                label: Shown::plain(s.ots_use),
                style: if field.is_empty() {
                    Style::Tonal
                } else {
                    Style::Filled
                },
                offered: Offered::Yes(FlowPress::Own(Press::Use(f))),
                chosen: false,
                icon: None,
            }]),
        ]
    }

    fn result_card<'s>(&'s self, show: &Show<'s>) -> Vec<Block<'s, Of>> {
        let s = show.strings();
        let Some(r) = self.result() else {
            return vec![Block::Heading(Shown::plain(s.ots_result_waits))];
        };
        let line = caution(Shown::plain(verdict_line(r.verdict, s)));
        let mut blocks = vec![match r.verdict {
            Verdict::Committed | Verdict::CommittedDigest => Block::Good(line),
            Verdict::NotCommitted | Verdict::FileDiffers | Verdict::NeedsFile => Block::Lost(line),
        }];
        if let Some(BlockFacts { hash, height, time }) = r.block {
            for (label, value, mono) in [
                (s.ots_block_hash, hex_of(&hash), true),
                (s.ots_height, Text::of(&Text::num(u64::from(height))), false),
                (s.ots_time, time_text(time), false),
            ] {
                blocks.push(Block::Fact {
                    label: Shown::plain(label),
                    value: Shown::made(value),
                    mono,
                });
            }
        }
        for i in &r.items {
            blocks.push(Block::Para(FlowText {
                runs: vec![(Shown::made(item_text(i, s)), false)],
                role: BODY_M,
            }));
        }
        blocks.push(Block::Buttons(vec![ButtonModel {
            label: Shown::plain(s.ots_another),
            style: Style::Tonal,
            offered: Offered::Yes(FlowPress::Own(Press::Another)),
            chosen: false,
            icon: None,
        }]));
        blocks
    }
}

impl ShowFlow for OtsCheck {
    type Press = Press;

    fn onward_label(&self, _at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        show.strings().flow_done
    }

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            Step::Proof => s.ots_card_proof,
            Step::File => s.ots_card_file,
            Step::Header => s.ots_card_header,
            Step::Result => s.ots_card_result,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Named(n) => named_line(n, s),
            Answer::Verdict(v) => Line::Fixed(verdict_line(*v, s)),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, Of> {
        Content(match self.at() {
            Step::Proof => self.files_card(Which::Proof, view, show),
            Step::File => {
                let mut b = self.files_card(Which::File, view, show);
                b.extend(self.field_blocks(Field::Hash, show));
                b.push(Block::Buttons(vec![ButtonModel {
                    label: Shown::plain(show.strings().ots_scan),
                    style: Style::Tonal,
                    offered: Offered::Yes(FlowPress::Own(Press::ScanHash)),
                    chosen: false,
                    icon: None,
                }]));
                b
            }
            Step::Header => {
                let mut b = self.files_card(Which::Header, view, show);
                b.extend(self.field_blocks(Field::Header, show));
                b.push(Block::Buttons(vec![ButtonModel {
                    label: Shown::plain(show.strings().ots_scan),
                    style: Style::Tonal,
                    offered: Offered::Yes(FlowPress::Own(Press::ScanHeader)),
                    chosen: false,
                    icon: None,
                }]));
                b
            }
            Step::Result => self.result_card(show),
        })
    }
}

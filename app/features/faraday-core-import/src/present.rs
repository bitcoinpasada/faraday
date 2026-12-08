use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, ChoiceModel, HoldModel, HoldTone, Offered, OptionRow,
    Paint, Role, RowModel, Shown as Said, Style,
};
use faraday_pass_field::Which;
use faraday_port::Text;
use faraday_port::values::Anchor;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow, pass_model};
use faraday_strings::Strings;

use crate::pairs::{Kind, active_pairs};
use crate::result::{descriptors, facts, failed_line, failed_lines, kept_lines, verdict_line};
use crate::{Answer, CoreImport, Press, Refusal, Step, Toast, Verdict, WhyNotWhole};

type Pressing = FlowPress<Step, Press>;

/// The hold on the sheet that shows a wallet of several keys.
const CONFIRM_HOLD: Anchor = Anchor {
    scope: "core_import.Hold",
    n: 0,
};

/// The session's own words for a wallet it refused (`main`'s `Refusal::text`), every refusal
/// named: the ones about files are worded by the domain.
fn refusal_words(s: &'static Strings, why: &faraday_keys::Refusal) -> Text {
    use faraday_keys::Refusal as R;
    match why {
        R::Words(t) => Text::fill(s.wallet_not_a_valid, &[t]),
        R::Duplicate(fp) => Text::fill(
            s.wallet_is_already_loaded,
            &[&Text::formatted(format_args!("{fp}"))],
        ),
        R::WrongKey { wanted, got } => Text::fill(s.wallet_these_words_give, &[got, wanted]),
        R::NotOfWallet { got, wallet } => Text::fill(s.wallet_these_words, &[got, wallet]),
        R::NotAWallet(e) => Text::fill(s.wallet_not_a_wallet, &[e]),
        R::Network { offered, loaded } => Text::fill(
            s.wallet_is_not_the_network,
            &[
                faraday_strings::network_name(*offered),
                faraday_strings::network_name(*loaded),
            ],
        ),
        R::NotAllowed(t) => Text::fill(s.wallet_is_not_a_key, &[t]),
        R::StickAttached(noun) => Text::fill(s.stick_keys_keys_load, &[*noun]),
        R::SilentDiffers(fp) => Text::fill(s.wallet_silent_differs, &[fp]),
        R::SilentOtherKey { key, record } => Text::fill(s.wallet_silent_other_key, &[key, record]),
        R::NotYourKey(fp) => Text::fill(s.wallet_not_your_key, &[fp]),
        R::NotBackedUp(fp) => Text::fill(s.wallet_not_backed_up, &[fp]),
        R::Unconfirmed => Text::of(s.wallet_confirm_unconfirmed),
        R::AccountUnchosen => Text::of(s.wallet_account_unchosen),
        R::MuSigOneSeed => Text::of(s.wallet_musig_one_seed),
        R::Moving => Text::of(s.wallet_moving),
        R::SelfTest => Text::of(s.vault_load_after_selftest),
        R::NameTaken(_)
        | R::NoSuchFile
        | R::OtherBytes(_)
        | R::SigningUnavailable
        | R::SecretNotHeld => why
            .file_text()
            .unwrap_or_else(|| Text::of(s.wallet_no_such_file)),
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::Stick(card) => Line::Filled(Text::fill(
                s.stick_keys_keys_load,
                &[if *card {
                    s.medium_card_or_stick_inline
                } else {
                    s.medium_stick_inline
                }],
            )),
            Refusal::NoFile => Line::Fixed(s.core_wallet_choose_file),
            Refusal::NoneInFiles => Line::Fixed(s.core_wallet_none_in_files),
            Refusal::Busy => Line::Fixed(s.flow_refused_running),
            Refusal::NotWhole(WhyNotWhole::Record(record, fault)) => {
                Line::Filled(failed_line(s, record, *fault))
            }
            Refusal::NotWhole(WhyNotWhole::WrongPassphrase) => {
                Line::Fixed(s.core_wallet_wrong_passphrase)
            }
            Refusal::NotWhole(WhyNotWhole::Other) => Line::Fixed(s.core_wallet_not_whole),
        }
    }
}

impl Refused for Refusal {}

impl Worded for Toast {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Toast::Pass(why) => match why {
                faraday_pass_field::Refused::Ascii => Line::Fixed(s.passphrase_ascii_only),
                faraday_pass_field::Refused::TooLong => Line::Fixed(s.passphrase_too_long),
                faraday_pass_field::Refused::Stick => {
                    Line::Filled(Text::fill(s.stick_keys_keys_load, &[s.medium_stick_inline]))
                }
            },
            Toast::Refused(why) => why.words(show),
            Toast::NotAdded(why) => Line::Filled(refusal_words(s, why)),
        }
    }
}

fn kind_label(s: &'static Strings, k: Kind) -> &'static str {
    match k {
        Kind::Legacy => s.core_wallet_type_legacy,
        Kind::P2shSegwit => s.core_wallet_type_p2sh_segwit,
        Kind::Segwit => s.core_wallet_type_segwit,
        Kind::Taproot => s.core_wallet_type_taproot,
        Kind::Script => s.core_wallet_type_script,
    }
}

impl CoreImport {
    fn offered(&self, view: &View<'_>, press: Press) -> Offered<Pressing> {
        match StepFlow::refuses(self, &crate::Own::from(press.clone()), view) {
            None => Offered::Yes(FlowPress::Own(press)),
            Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
        }
    }

    fn file_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let rows: Vec<_> = view
            .session
            .inbox()
            .iter()
            .filter(|f| f.kind == FileKind::CoreWallet)
            .map(|f| OptionRow {
                name: Said::made(f.name.clone()),
                line: Said::plain(""),
                on: *self.chosen == Some(f.id),
                press: FlowPress::Own(Press::File(f.id)),
                tip: None,
            })
            .collect();
        if rows.is_empty() {
            blocks.push(Block::Fact {
                label: Said::plain(s.core_wallet_none_in_files),
                value: Said::plain(""),
                mono: false,
            });
        } else {
            blocks.push(Block::Choose(ChoiceModel {
                rows,
                more: None,
                enabled: !self.running(),
            }));
        }
        blocks.push(Block::Heading(Said::plain(s.core_wallet_passphrase)));
        blocks.push(Block::Pass(pass_model(
            self.pass.read(Which::First, !view.facts.stick_in(), view),
            |p| FlowPress::Own(Press::Pass(p)),
        )));
        if self.gone {
            blocks.push(Block::Lost(CautionModel {
                text: Said::plain(s.core_wallet_none_in_files),
                size: CautionSize::Body,
            }));
        }
        if let Some(why) = self.refusal() {
            blocks.push(Block::Lost(CautionModel {
                text: Said::made(why.message()),
                size: CautionSize::Body,
            }));
        }
        blocks
    }

    /// The sheet that shows the keys of a wallet of several keys, with its hold and Cancel.
    fn sheet_blocks<'s>(
        &'s self,
        confirm: &faraday_kernel::session::Confirm,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        let mut blocks = vec![Block::Heading(Said::plain(s.wallet_confirm_head))];
        let rows = confirm
            .policy
            .keys()
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let number = Text::fill(s.mscheck_key, &[Text::num(i as u64 + 1).as_str()]);
                let headline = match k.fingerprint() {
                    Some(fp) => Text::of(&format!("{} · {fp}", number.as_str())),
                    None => number,
                };
                RowModel {
                    headline: Said::made(headline),
                    supporting: Said::made(Text::of(&k.xpub().to_string())),
                    trailing: None,
                    offered: Offered::No,
                    chosen: false,
                    whole: true,
                    chevron: false,
                }
            })
            .collect();
        blocks.push(Block::Rows(rows));
        blocks.push(Block::Heading(Said::plain(s.wallet_confirm_compare)));
        blocks.push(Block::Hold(HoldModel {
            label: Said::plain(s.wallet_confirm_hold),
            tone: HoldTone::Primary,
            id: CONFIRM_HOLD,
            offered: self.offered(view, Press::Confirm),
        }));
        blocks.push(Block::Buttons(vec![ButtonModel {
            label: Said::plain(s.wallet_confirm_cancel),
            style: Style::Outlined,
            offered: self.offered(view, Press::Decline),
            chosen: false,
            icon: None,
        }]));
        blocks
    }

    fn result_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let (Some(w), Some(verdict)) = (self.wallet(), self.verdict()) else {
            blocks.push(Block::Fact {
                label: Said::plain(s.core_wallet_result_waits),
                value: Said::plain(""),
                mono: false,
            });
            return blocks;
        };
        let line = CautionModel {
            text: Said::plain(verdict_line(s, verdict)),
            size: CautionSize::Body,
        };
        blocks.push(if verdict == Verdict::Whole {
            Block::Good(line)
        } else {
            Block::Lost(line)
        });
        for (label, value) in facts(s, w) {
            blocks.push(Block::Fact {
                label: Said::made(label),
                value: Said::made(value),
                mono: false,
            });
        }
        // Only a whole file offers Take (`main` drew no row for any other).
        let pairs = if verdict == Verdict::Whole {
            active_pairs(w)
        } else {
            Vec::new()
        };
        if verdict == Verdict::Whole && pairs.is_empty() {
            blocks.push(Block::Empty(EmptyModel {
                line: Said::plain(s.core_wallet_no_active),
                ways: Vec::new(),
            }));
        }
        if !pairs.is_empty() {
            blocks.push(Block::Rows(
                pairs
                    .iter()
                    .enumerate()
                    .map(|(i, pair)| RowModel {
                        headline: Said::plain(kind_label(s, pair.kind)),
                        supporting: Said::plain(""),
                        trailing: Some((
                            Said::plain(s.core_wallet_take),
                            Paint::role(Role::Primary),
                        )),
                        offered: self.offered(view, Press::Take(i)),
                        chosen: false,
                        whole: false,
                        chevron: false,
                    })
                    .collect(),
            ));
        }
        if let Some(sheet) = self.confirm.as_ref() {
            blocks.extend(self.sheet_blocks(&sheet.0, view, s));
        }
        for (text, notes) in descriptors(s, w) {
            blocks.push(Block::Fact {
                label: Said::plain(s.core_wallet_descriptor),
                value: Said::made(text),
                mono: true,
            });
            for note in notes {
                blocks.push(Block::Heading(Said::made(note)));
            }
        }
        let kept = kept_lines(s, w);
        if let Some((label, rest)) = kept.split_first() {
            blocks.push(Block::Heading(Said::made(label.clone())));
            for t in rest {
                blocks.push(Block::Fact {
                    label: Said::plain(""),
                    value: Said::made(t.clone()),
                    mono: true,
                });
            }
        }
        for l in failed_lines(s, w) {
            blocks.push(Block::Lost(CautionModel {
                text: Said::made(l),
                size: CautionSize::Body,
            }));
        }
        blocks
    }
}

impl ShowFlow for CoreImport {
    type Press = Press;

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        match at {
            Step::File => show.strings().core_wallet_read,
            Step::Result => show.strings().app_done,
        }
    }

    fn title(&self, s: Step, show: &Show<'_>) -> Line {
        let w = show.strings();
        Line::Fixed(match s {
            Step::File => w.core_wallet_card_file,
            Step::Result => w.core_wallet_card_result,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::File(name) => Line::Filled(name.clone()),
            Answer::Verdict(v) => Line::Fixed(verdict_line(s, *v)),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::File => self.file_card(view, s),
            Step::Result => {
                let mut blocks = self.result_card(view, s);
                if self.wallet().is_some() {
                    blocks.push(Block::Buttons(vec![ButtonModel {
                        label: Said::plain(s.core_import_another),
                        style: Style::Tonal,
                        offered: self.offered(view, Press::Another),
                        chosen: false,
                        icon: None,
                    }]));
                }
                blocks
            }
        })
    }
}

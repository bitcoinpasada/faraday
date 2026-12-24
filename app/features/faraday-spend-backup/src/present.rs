use faraday_kernel::medium::Words;
use faraday_kernel::session::{FileKind, WalletView};
use faraday_kernel::{Line, Refused, Show, StepFlow, View};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, Offered, ProgressLineModel, RowModel, Shown, Style,
};
use faraday_present::aids::Aids;
use faraday_present::key_block::over_addresses;
use faraday_present::pick::wallet_name;
use faraday_present::vault_keys::{locked, to_load};
use faraday_present::{ChoiceLine, FlowPress, PickDecl, PickTake, ShowFlow};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::Lines;
use crate::Refusal;
use crate::around::{Around, Withheld, strays, withheld};
use crate::slots::{any_short, can_sign, lonely, vault_holds_missing};
use crate::{
    Answer, Came, Kind, Own, Page, Press, Question, SpendBackup, Step, held_toward_quorum, needed,
    slots,
};

impl faraday_kernel::Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NotASeed => Line::Fixed(s.spend_backup_not_a_seedqr),
            Refusal::NotAdded(why) => Line::Filled(faraday_present::refused::refusal_words(s, why)),
            Refusal::KeyNotTaken => Line::Fixed(s.seeds_not_taken),
            Refusal::Cosigner(why) => Line::Fixed(crate::several_card::not_taken(*why, s)),
            Refusal::Lacks(lacks) => Line::Filled(crate::several_card::lacks_line(lacks, s)),
            Refusal::NoStick(medium) => Line::Filled(Text::fill(
                s.spend_backup_plug_medium,
                &[show.medium(*medium).noun()],
            )),
            Refusal::LockFirst(medium) => Line::Filled(Text::fill(
                s.spend_backup_faraday_asks,
                &[show.medium(*medium).a_noun()],
            )),
            Refusal::KeysMayNotLoad => Line::Filled(Text::fill(
                s.act_remove_the_first,
                &[s.medium_card_or_stick_inline],
            )),
        }
    }
}

impl Refused for Refusal {}

impl faraday_kernel::Worded for crate::Said {
    fn words(&self, show: &Show<'_>) -> Line {
        use crate::Said;
        let s = show.strings();
        match self {
            Said::DescriptionNotUsed => Line::Fixed(s.spend_backup_wallet_description_read),
            Said::PublicKey => Line::Fixed(s.spend_backup_a_public_key),
            Said::PartRead { part, have, of } => Line::Filled(Text::fill(
                s.spend_backup_part_read_progress,
                &[
                    Text::num(*part as u64).as_str(),
                    Text::num(*have as u64).as_str(),
                    Text::num(*of as u64).as_str(),
                ],
            )),
        }
    }
}

pub(crate) type Pressed = FlowPress<Step, Press>;

/// The bit of a card's More about this.
fn more_bit(page: Page) -> u8 {
    u8::try_from(page.code()).unwrap_or(0)
}

/// A button whose press the flow's own refusals gate.
pub(crate) fn button<'s>(
    flow: &SpendBackup,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Pressed> {
    named_button(flow, view, Shown::plain(label), style, press)
}

/// [`button`] under a label that names a thing of the session, as a file of Files.
pub(crate) fn named_button<'s>(
    flow: &SpendBackup,
    view: &View<'_>,
    label: Shown<'s>,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Pressed> {
    let own = Own::from(press.clone());
    let offered = match <SpendBackup as StepFlow>::refuses(flow, &own, view) {
        None => Offered::Yes(FlowPress::Own(press)),
        Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
    };
    ButtonModel::new(label, style, offered)
}

/// Where an address would be, while a key of the wallet waits for its backup.
fn back_up_first<'s>(s: &'s Strings) -> Block<'s, Pressed> {
    Block::Caution(CautionModel {
        text: Shown::plain(s.glance_back_up_before),
        size: CautionSize::Body,
    })
}

fn line<'s>(text: Text) -> Block<'s, Pressed> {
    Block::Heading(Shown::made(text))
}

/// The empty state of a list that fills as the backup comes in: "Nothing in yet", no way of its
/// own (the card's own buttons are the ways in).
fn nothing_in_yet<'s>(s: &Strings) -> EmptyModel<'s, Pressed> {
    EmptyModel {
        line: Shown::plain(s.spend_backup_nothing_in_yet),
        ways: Vec::new(),
    }
}

fn say<'s>(text: &'static str) -> Block<'s, Pressed> {
    Block::Heading(Shown::plain(text))
}

pub(crate) fn kind_name(s: &Strings, kind: Kind) -> &'static str {
    match kind {
        Kind::NativeSegwit => s.spend_backup_native_segwit_kind,
        Kind::Taproot => s.spend_backup_taproot,
        Kind::NestedSegwit => s.spend_backup_nested_segwit_kind,
        Kind::Legacy => s.spend_backup_legacy,
        Kind::Multi => s.spend_backup_native_segwit,
        Kind::TapMulti => s.spend_backup_taproot_multisig,
        Kind::MultiNested => s.spend_backup_nested_segwit,
        Kind::MultiLegacy => s.spend_backup_legacy_multisig,
    }
}

impl ShowFlow for SpendBackup {
    type Press = Press;

    /// What the last read or make came to, where it was refused.
    fn failure(&self, _view: &View<'_>, show: &Show<'_>) -> Option<Line> {
        self.error()
            .map(|why| faraday_kernel::Worded::words(why, show))
    }

    /// The wallet confirmation sheet over What do you have? while the session holds the wallet for
    /// it (F254): the template places it; its hold adds the wallet and Cancel leaves it unadded.
    fn confirm_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<faraday_present::ConfirmLine<'_, Press>> {
        self.confirm.as_ref().map(|s| faraday_present::ConfirmLine {
            sheet: &s.0,
            hold: Press::Confirm,
            cancel: Press::Decline,
            ticks: None,
        })
    }

    /// The export of two accounts taken on the tab: the template places the account sheet over the
    /// card; a choice loads that account, Cancel neither.
    fn account_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<faraday_present::AccountLine<'_, Press>> {
        Some(faraday_present::AccountLine {
            ask: self.accounts.asked()?,
            choose: Press::Which,
            cancel: Press::Decline,
        })
    }

    /// Start over with a begun spend open asks first: the yes starts the tab again and the spend
    /// goes, Keep going changes nothing.
    fn question(
        &self,
        _view: &View<'_>,
        show: &Show<'_>,
    ) -> Option<faraday_present::Question<Press>> {
        if !self.start_over_asked() {
            return None;
        }
        let s = show.strings();
        Some(faraday_present::Question {
            head: Line::Fixed(s.spend_backup_start_over),
            lines: vec![Text::fill(s.flow_lost_spend, &[])],
            answers: vec![
                (s.flow_keep_going, Press::StartOverNot),
                (s.spend_backup_start_over, Press::StartOverSure),
            ],
            close: Press::StartOverNot,
        })
    }

    /// The question on the Cancel sheet, in `main`'s words for a spend.
    fn cancel_question(&self, show: &Show<'_>) -> &'static str {
        show.strings().flow_cancel_spend
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Map => s.spend_backup_start,
            Step::Check if self.from_card() => s.spend_backup_it_is_loaded,
            Step::Check => s.spend_backup_yes_my_money,
            Step::Write => s.spend_backup_have_psbt_button,
            Step::Holding | Step::Bring | Step::Away => s.app_done,
        }
    }

    fn title(&self, s: Step, show: &Show<'_>) -> Line {
        let t = show.strings();
        Line::Fixed(match s {
            Step::Map if self.overview() => t.spend_backup_spend,
            Step::Map => t.spend_backup_how_to_spend,
            Step::Holding => t.spend_backup_what_do_you,
            Step::Check if self.from_card() => t.spend_backup_load_the_wallet,
            Step::Check if self.guess_way().is_some() => t.spend_backup_title_check_money,
            Step::Check => t.spend_backup_check_the_money,
            Step::Write if self.from_card() => t.spend_backup_title_write_payment,
            Step::Write => t.spend_backup_write_the_payment,
            Step::Bring => t.spend_backup_bring_the_transaction,
            Step::Away => t.spend_backup_put_everything,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Stops => Line::Fixed(s.spend_backup_six_stops),
            Answer::Wallet => Line::Fixed(s.spend_backup_wallet_open),
            Answer::Things(1) => Line::Fixed(s.spend_backup_things_one),
            Answer::Things(n) => Line::Filled(Text::fill(
                s.spend_backup_things_count,
                &[&Text::num(*n as u64)],
            )),
            Answer::MoneyShows => Line::Fixed(s.spend_backup_money_shows),
            Answer::Loaded => Line::Fixed(s.spend_backup_loaded_in_sparrow),
            Answer::Written => Line::Fixed(s.spend_backup_done_in_sparrow),
        })
    }

    /// Practice's Load sample PSBT while the step brings the transaction (Bring, and Write from
    /// a card): handed to the host strip, never drawn in the card.
    fn aids<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Pressed> {
        let s = show.strings();
        let mut aids = Aids::new(view);
        if self.at() == Step::Bring || (self.at() == Step::Write && self.from_card()) {
            let b = button(
                self,
                view,
                s.scan_sample_psbt,
                Style::Outlined,
                Press::Sample,
            );
            aids.offer(b.label, Shown::plain(s.samples_aid_short), b.offered);
        }
        aids
    }

    /// What do you have? asks for the wallet: each loaded wallet stands in Your choices, its
    /// shape and how many of its keys are here as its line, and a press opens it (pages 3 and 7
    /// of `docs/SPEND-FROM-BACKUP.md`). Cost: a walk of each wallet's keys against the session's,
    /// a handful of comparisons.
    fn pick<'s>(
        &'s self,
        at: Step,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, Press>> {
        let s = show.strings();
        if at == Step::Map && self.overview() {
            return Some(loaded_pick(view, s));
        }
        if at != Step::Holding {
            return None;
        }
        Some(
            PickDecl::new(s.spend_backup_spend_from_label)
                .none(s.wallets_none_loaded)
                .wallets_in(move |w, view, show| {
                    let s = show.strings();
                    let found = slots(w, view.session.keys());
                    let here = found.iter().filter(|f| f.held).count();
                    let line = Text::fill(
                        s.spend_backup_of_keys_here,
                        &[
                            faraday_kernel::session::shape(&w.policy, s).as_str(),
                            &Text::num(here as u64),
                            &Text::num(found.len() as u64),
                        ],
                    );
                    [
                        PickTake::of(self.wallet() == Some(w.id), Press::Choose(w.id))
                            .opens()
                            .line(line),
                    ]
                }),
        )
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, Pressed> {
        let s = show.strings();
        let a = Around::of(self, view);
        if self.overview() {
            return Content(self.loaded_card(view, s));
        }
        let mut blocks = match self.at() {
            Step::Map => self.map_card(view, s),
            Step::Holding => self.holding_card(view, s, &a),
            Step::Check => self.check_card(view, s),
            Step::Write => self.write_card(view, s),
            Step::Bring => self.bring_card(view, s),
            Step::Away => self.away_card(view, s),
        };
        self.more_about(&mut blocks, view, s, self.starting(&a));
        Content(blocks)
    }
}

/// What a loaded wallet's row says of its keys here: that they can sign, how many are here of how
/// many needed, or that none is.
fn keys_marker(w: &WalletView, view: &View<'_>, s: &Strings) -> Text {
    let (need, stated) = needed(w);
    let here = held_toward_quorum(&slots(w, view.session.keys()), need, stated);
    let (n, of) = (Text::num(here as u64), Text::num(need as u64));
    if here >= need {
        Text::fill(s.spend_backup_can_spend_count, &[&n, &of])
    } else if here > 0 {
        let keys = if here == 1 {
            s.spend_backup_key
        } else {
            s.spend_backup_keys
        };
        Text::fill(s.spend_backup_here_needed, &[&n, keys, &of])
    } else {
        Text::of(s.spend_backup_no_key_here)
    }
}

/// What is loaded, of the tab opened with something loaded: a wallet whose keys here can sign is
/// spent from, another opens on its page, and the line says which; a key no loaded wallet uses
/// opens as a single-key wallet, and with one the wallet files of Files are offered too, as its
/// wallet may be in one. Cost: a walk of each wallet's keys against the session's, a handful of
/// comparisons.
fn loaded_pick<'s>(view: &View<'s>, s: &'s Strings) -> PickDecl<'s, Press> {
    let pick = PickDecl::new(s.spend_backup_wallets_loaded)
        .none(s.spend_backup_none_loaded)
        .wallets_in(|w, view, show| {
            let s = show.strings();
            let shape = faraday_kernel::session::shape(&w.policy, s);
            let mut line = Text::fill(
                s.spend_backup_shape_and_keys,
                &[&keys_marker(w, view, s), &shape],
            );
            let press = if can_sign(w, view.session.keys()) {
                Press::SpendFrom(w.id)
            } else {
                if vault_holds_missing(w, view) {
                    line.push('\n');
                    line.push_str(s.spend_backup_an_open_vault);
                } else if let Some(v) = locked(view).1.first() {
                    line.push('\n');
                    line.push_str(&Text::fill(s.missing_keys_line_locked, &[&v.name]));
                }
                Press::OpenWallet(w.id)
            };
            [PickTake::of(false, press).opens().line(line)]
        });
    let lonely = lonely(view);
    if lonely.is_empty() {
        return pick;
    }
    let pick = pick.keys(move |_, k| {
        lonely.contains(&k.fingerprint).then(|| {
            PickTake::of(false, Press::SeedWallet(k.fingerprint))
                .opens()
                .line(Text::of(s.spend_backup_spend_as_a_single))
        })
    });
    pick.files(|f| {
        (f.kind == FileKind::Wallet).then(|| PickTake::of(false, Press::UseFile(f.id)).opens())
    })
}

impl SpendBackup {
    /// The tab with something loaded already: the spend open first, the way to restore the wallet
    /// of a key no loaded wallet uses, and the walk-through one press away. What is loaded stands
    /// in Your choices.
    fn loaded_card<'s>(&self, view: &View<'s>, s: &'s Strings) -> Vec<Block<'s, Pressed>> {
        let session = view.session;
        let way = |label, style, press| button(self, view, label, style, press);
        let mut blocks = vec![Block::Buttons(vec![way(
            s.spend_backup_walk_through,
            Style::Text,
            Press::Walkthrough,
        )])];
        if let Some(open) = self.spend() {
            let wallet = open.wallet.and_then(|id| session.wallet(id));
            let name = wallet.map_or_else(
                || Text::of(s.spend_backup_no_wallet_loaded),
                |w| wallet_name(w, s),
            );
            blocks.push(line(Text::fill(
                s.spend_backup_signing_wallet,
                &[open.source.as_str(), &name],
            )));
            blocks.push(Block::Buttons(vec![way(
                s.spend_backup_continue_signing,
                Style::Filled,
                wallet.map_or(Press::CarryOn, |w| Press::SpendFrom(w.id)),
            )]));
        }
        // A wallet short of keys that no open vault holds: the locked vault its row names.
        let short = any_short(view);
        if let Some(v) = locked(view).1.into_iter().next().filter(|_| short) {
            let label = Shown::made(Text::fill(s.spend_backup_unlock_n, &[&v.name]));
            let press = Press::Unlock(v.file);
            let unlock = named_button(self, view, label, Style::Outlined, press);
            blocks.push(Block::Buttons(vec![unlock]));
        }
        if !lonely(view).is_empty() {
            blocks.push(say(s.spend_backup_keys_without_wallet));
            blocks.push(Block::Buttons(vec![way(
                s.spend_backup_restore_wallet,
                Style::Outlined,
                Press::Restore,
            )]));
        }
        blocks
    }

    /// The card's More about this: a quiet button, and the paragraphs while it is open.
    fn more_about<'s>(
        &self,
        blocks: &mut Vec<Block<'s, Pressed>>,
        view: &View<'_>,
        s: &'s Strings,
        starting: bool,
    ) {
        let page = self.open_page();
        let medium = Words::of(s, view.facts.medium);
        let noun = medium.noun();
        let mut paras: Vec<Text> = match page {
            Page::Map => vec![
                Text::of(s.spend_backup_anyone_who_reads),
                Text::of(s.spend_backup_nothing_done),
                Text::of(s.spend_backup_more_no_deadline),
                Text::fill(s.spend_backup_more_stop_if_unsure, &[noun]),
            ],
            Page::Holding | Page::Safe => [
                s.spend_backup_a_vault_unlocks,
                s.spend_backup_more_words_order,
                s.spend_backup_a_wallet_description,
                s.spend_backup_split_sheets,
            ]
            .map(Text::of)
            .to_vec(),
            Page::Check => {
                let mut v = vec![Text::of(if self.guess_way().is_some() {
                    s.spend_backup_more_words_kind
                } else {
                    s.spend_backup_more_description
                })];
                v.extend(
                    [
                        s.spend_backup_in_sparrow_file,
                        s.spend_backup_more_trusted_software,
                        s.spend_backup_faraday_can,
                        s.spend_backup_on_a_phone_you,
                    ]
                    .map(Text::of),
                );
                v
            }
            Page::Write => [
                s.spend_backup_more_psbt_file,
                s.spend_backup_paying_into,
                s.spend_backup_faraday_locks,
            ]
            .map(Text::of)
            .to_vec(),
            Page::Bring => vec![Text::fill(
                s.spend_backup_two_ways_scanning,
                &[
                    Words::of(s, view.facts.medium).a_noun(),
                    Words::of(s, view.facts.medium).a_noun(),
                    noun,
                ],
            )],
            Page::Away => vec![
                Text::fill(
                    s.spend_backup_lock_faraday,
                    &[noun, Words::of(s, view.facts.medium).a_noun(), noun, noun],
                ),
                Text::fill(s.spend_backup_when_faraday, &[noun]),
            ],
        };
        if starting && matches!(page, Page::Holding | Page::Safe) {
            let start = [
                Text::of(s.spend_backup_shut_the_computer),
                Text::fill(s.spend_backup_plug_the_faraday, &[medium.started_from()]),
                Text::fill(
                    s.spend_backup_more_pick_boot_device,
                    &[medium.started_from_full()],
                ),
                Text::fill(s.spend_backup_if_the_is_missing, &[noun, medium.a_noun()]),
            ];
            paras.splice(0..0, start);
        }
        if paras.is_empty() {
            return;
        }
        let bit = more_bit(page);
        let shown = SpendBackup::more(self, bit);
        blocks.push(Block::Buttons(vec![button(
            self,
            view,
            if shown {
                s.spend_backup_less_about
            } else {
                s.spend_backup_more_about
            },
            Style::Text,
            Press::More(bit),
        )]));
        if shown {
            blocks.extend(paras.into_iter().map(line));
        }
    }

    /// The map: six stops, and the line that is never folded away.
    fn map_card<'s>(&self, view: &View<'_>, s: &'s Strings) -> Vec<Block<'s, Pressed>> {
        let started = Words::of(s, view.facts.medium).started_from_full();
        let stops = [
            (
                s.spend_backup_what_you_have,
                Text::fill(
                    s.spend_backup_the_faraday,
                    &[Words::of(s, view.facts.medium).noun()],
                ),
            ),
            (
                s.spend_backup_open_the_wallet_here,
                Text::fill(s.spend_backup_start_a_computer, &[started]),
            ),
            (
                s.spend_backup_check_the_balance,
                Text::of(s.spend_backup_put_the_wallet),
            ),
            (
                s.spend_backup_write_the_payment,
                Text::of(s.spend_backup_make_the_transaction),
            ),
            (
                s.spend_backup_sign_it_here,
                Text::of(s.spend_backup_bring_the_psbt),
            ),
            (
                s.spend_backup_title_send,
                Text::of(s.spend_backup_take_the_signed),
            ),
        ];
        let places = [
            s.spend_backup_paper,
            s.spend_backup_offline,
            s.spend_backup_online,
            s.spend_backup_online,
            s.spend_backup_offline,
            s.spend_backup_online,
        ];
        let mut blocks = vec![say(s.spend_backup_six_stops_three)];
        for ((head, what), place) in stops.into_iter().zip(places) {
            blocks.push(Block::Fact {
                label: Shown::plain(head),
                value: Shown::made(Text::fill(
                    s.spend_backup_place_and_stop,
                    &[place, what.as_str()],
                )),
                mono: false,
            });
        }
        blocks.push(say(s.spend_backup_the_words_are));
        blocks
    }

    /// The walk-through has only just started: nothing has come in on What do you have? and no
    /// wallet is open. The page then leads with where Faraday runs, and its More with how to
    /// start a computer from the stick (`main`'s `starting`).
    fn starting(&self, a: &Around) -> bool {
        false && self.came().is_empty() && self.route().is_none() && !a.ready
    }

    /// What do you have?: the ways in, what came in, the next question and the wallets open.
    fn holding_card<'s>(
        &'s self,
        view: &View<'s>,
        s: &'s Strings,
        a: &Around,
    ) -> Vec<Block<'s, Pressed>> {
        let session = view.session;
        let mut blocks = self.vault_ways(view, s);
        // An open vault's Load is the way forward: one filled button on the page.
        let loads = !to_load(view).is_empty();
        if self.starting(a) {
            let lead = if view.mode.online {
                s.spend_backup_lead_desktop_copy
            } else {
                s.spend_backup_lead_running_offline
            };
            let from = Words::of(s, view.facts.medium).started_from();
            blocks.push(line(Text::fill(lead, &[from])));
        }
        blocks.push(say(s.spend_backup_scan_or_type));
        let scan_style = if a.ready {
            Style::Outlined
        } else if loads {
            Style::Tonal
        } else {
            Style::Filled
        };
        let mut ways = vec![
            button(
                self,
                view,
                s.spend_backup_scan_the_qr,
                scan_style,
                Press::Scan,
            ),
            button(
                self,
                view,
                s.spend_backup_type_the_words,
                Style::Outlined,
                Press::TypeWords,
            ),
        ];
        if !a.ready {
            for f in session
                .inbox()
                .iter()
                .filter(|f| f.kind == FileKind::Wallet)
            {
                ways.push(ButtonModel {
                    label: Shown::made(Text::fill(s.spend_backup_open, &[f.name.as_str()])),
                    style: Style::Outlined,
                    offered: Offered::Yes(FlowPress::Own(Press::UseFile(f.id))),
                    chosen: false,
                    icon: None,
                });
            }
            self.stick_ways(
                &mut ways,
                view,
                Text::fill(
                    s.spend_backup_copy_files_button,
                    &[Words::of(s, view.facts.medium).a_noun()],
                ),
                s,
            );
        }
        blocks.push(Block::Buttons(ways));
        blocks.push(Block::Buttons(vec![button(
            self,
            view,
            s.spend_backup_not_sure_what,
            Style::Text,
            Press::Unsure,
        )]));
        if self.help() {
            for (look, what) in [
                (s.spend_backup_a_square_black, s.spend_backup_looks_qr_code),
                (
                    s.spend_backup_words_numbered,
                    s.spend_backup_the_seed_phrase,
                ),
                (s.spend_backup_one_long_line, s.spend_backup_a_descriptor),
                (
                    s.spend_backup_several_sheets,
                    s.spend_backup_one_description,
                ),
                (
                    s.spend_backup_a_word_or_sentence,
                    s.spend_backup_if_one_exists,
                ),
                (s.spend_backup_a_short_line, s.spend_backup_one_address),
                (
                    s.spend_backup_a_small_device,
                    s.spend_backup_a_hardware_wallet,
                ),
            ] {
                blocks.push(Block::Fact {
                    label: Shown::plain(look),
                    value: Shown::plain(what),
                    mono: false,
                });
            }
        }
        let rows = self.came_rows(view, s);
        {
            blocks.push(say(s.spend_backup_came_in_heading));
            blocks.push(Block::List {
                rows: rows
                    .into_iter()
                    .map(|t| RowModel {
                        headline: Shown::made(t),
                        supporting: Shown::plain(""),
                        trailing: None,
                        offered: Offered::No,
                        chosen: false,
                        whole: false,
                        chevron: false,
                    })
                    .collect(),
                empty: nothing_in_yet(s),
            });
        }
        if !a.ready && self.rebuilds() {
            blocks.push(Block::Buttons(vec![button(
                self,
                view,
                s.spend_backup_rebuild_wallet,
                Style::Filled,
                Press::Rebuild,
            )]));
        }
        if let Some(w) = self.wallet().and_then(|id| session.wallet(id)) {
            for fp in strays(self, view) {
                blocks.push(line(Text::fill(
                    s.spend_backup_seed_not_wallets,
                    &[&faraday_organisms::fp_text(fp.0), &wallet_name(w, s)],
                )));
                blocks.push(Block::Buttons(vec![button(
                    self,
                    view,
                    s.spend_backup_add_its_passphrase,
                    Style::Outlined,
                    Press::StrayPass(fp),
                )]));
            }
        }
        match self.question(a.asked()) {
            Question::None => {}
            Question::Anything => {
                blocks.push(say(s.spend_backup_anything_else));
                blocks.push(say(s.spend_backup_another_list));
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        s.spend_backup_scan_more,
                        Style::Outlined,
                        Press::Scan,
                    ),
                    button(
                        self,
                        view,
                        s.spend_backup_type_more_words,
                        Style::Outlined,
                        Press::TypeWords,
                    ),
                    button(
                        self,
                        view,
                        s.spend_backup_that_s_everything,
                        Style::Filled,
                        Press::Everything,
                    ),
                ]));
            }
            Question::Description => {
                blocks.push(say(s.spend_backup_these_seeds));
                blocks.push(say(s.spend_backup_its_description));
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        s.spend_backup_scan_the_description,
                        Style::Filled,
                        Press::ScanDescription,
                    ),
                    button(
                        self,
                        view,
                        s.spend_backup_i_can_t_find,
                        Style::Outlined,
                        Press::NoDescription,
                    ),
                ]));
            }
            Question::Shape => blocks.extend(self.shape_blocks(view, s)),
        }
        if !self.came().is_empty() || self.route().is_some() {
            blocks.push(Block::Buttons(vec![button(
                self,
                view,
                s.spend_backup_start_over,
                Style::Text,
                Press::StartOver,
            )]));
        }
        blocks
    }

    /// The vaults of Files, where one is held with something to bring: **Unlock {vault}** for each
    /// locked one, **Load from {vault}** for each open one that keeps what the session lacks, and
    /// the line that goes on to what is on paper. Empty with none.
    fn vault_ways<'s>(&self, view: &View<'_>, s: &'s Strings) -> Vec<Block<'s, Pressed>> {
        let way = |words, name: &Text, style, press| {
            let label = Shown::made(Text::fill(words, &[name.as_str()]));
            named_button(self, view, label, style, press)
        };
        let mut ways = Vec::new();
        for v in to_load(view) {
            let press = Press::LoadFrom(v.file);
            ways.push(way(s.load_sheet_title, &v.name, Style::Filled, press));
        }
        for v in locked(view).1 {
            let press = Press::Unlock(v.file);
            ways.push(way(
                s.spend_backup_unlock_n,
                &v.name,
                Style::Outlined,
                press,
            ));
        }
        if ways.is_empty() {
            return Vec::new();
        }
        vec![Block::Buttons(ways), say(s.spend_backup_bring_in_paper)]
    }

    /// What came in, a line each, newest last: the seeds still loaded and the files still in Files.
    fn came_rows(&self, view: &View<'_>, s: &Strings) -> Vec<Text> {
        let session = view.session;
        let mut rows = Vec::new();
        for c in self.came() {
            match c {
                Came::Seed(fp) => {
                    let Some(key) = session.keys().find(*fp) else {
                        continue;
                    };
                    let t = faraday_keys::fp_text(*fp);
                    rows.push(match key.own_name() {
                        Some(name) => Text::fill(s.spend_backup_seed, &[&t, name]),
                        None => Text::fill(s.spend_backup_seed_row, &[&t]),
                    });
                }
                Came::File(id) => {
                    let Some(file) = session.inbox().iter().find(|f| f.id == *id) else {
                        continue;
                    };
                    rows.push(match file.kind {
                        FileKind::Wallet => match session
                            .wallets()
                            .iter()
                            .find(|w| matches!(&w.source, faraday_kernel::session::WalletSource::Named(n) if n.as_str() == file.name.as_str()))
                        {
                            Some(w) => Text::fill(
                                s.spend_backup_description_row_shape,
                                &[&wallet_name(w, s), &faraday_kernel::session::shape(&w.policy, s)],
                            ),
                            None => Text::fill(s.spend_backup_description_row, &[file.name.as_str()]),
                        },
                        FileKind::Share => Text::fill(s.spend_backup_part, &[file.name.as_str()]),
                        FileKind::Key | FileKind::KeyWithSecret => Text::of(s.spend_backup_key_xpub),
                        FileKind::Psbt => Text::of(s.spend_backup_transaction),
                        _ => Text::of(file.name.as_str()),
                    });
                }
            }
        }
        rows
    }

    /// Check the money: the ways tried, the wallet as a QR code and its addresses.
    fn check_card<'s>(&'s self, view: &View<'s>, s: &'s Strings) -> Vec<Block<'s, Pressed>> {
        let Some(wallet) = self.wallet().and_then(|id| view.session.wallet(id)) else {
            return Vec::new();
        };
        let mut blocks = Vec::new();
        if self.from_card() {
            blocks.push(say(s.spend_backup_in_sparrow_file_new));
            blocks.push(Block::Buttons(vec![
                button(
                    self,
                    view,
                    s.spend_backup_scan_button,
                    Style::Outlined,
                    Press::ScanPsbt,
                ),
                button(
                    self,
                    view,
                    s.spend_backup_show_the_wallet_qr,
                    Style::Filled,
                    Press::ShowWallet,
                ),
            ]));
            blocks.push(say(s.spend_backup_receive_address));
            blocks.extend(over_addresses(view, wallet, s));
            if withheld(wallet, view) == Withheld::Held {
                blocks.push(back_up_first(s));
            } else if let Some(first) = Lines::first_receive(self.lines()) {
                blocks.push(Block::Fact {
                    label: Shown::plain(s.spend_backup_receive),
                    value: Shown::made(Text::of(first.as_str())),
                    mono: true,
                });
            }
            return blocks;
        }
        // Nothing of a wallet whose key waits on the published-words caution.
        let hold = withheld(wallet, view);
        if hold == Withheld::Caution {
            return blocks;
        }
        let standing = Around::of(self, view).standing();
        if let Some(g) = self.guess(standing) {
            for way in g.tried() {
                let mut tried = Text::of(kind_name(s, way.kind));
                if way.passphrase && s.spend_backup_no_money.is_empty() {
                    tried.push(' ');
                    tried.push_str(s.spend_backup_with_a_passphrase);
                }
                blocks.push(line(Text::fill(s.spend_backup_no_money, &[&tried])));
            }
            if g.none() {
                blocks.push(say(s.spend_backup_none_of_these));
                blocks.push(say(s.spend_backup_the_words_may));
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        s.spend_backup_scan_more,
                        Style::Filled,
                        Press::Again(true),
                    ),
                    button(
                        self,
                        view,
                        s.spend_backup_type_a_passphrase,
                        Style::Outlined,
                        Press::Again(false),
                    ),
                ]));
                return blocks;
            }
            if g.asking() {
                blocks.push(say(s.spend_backup_is_there_a_word));
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        s.spend_backup_yes_type_button,
                        Style::Filled,
                        Press::Passphrase(true),
                    ),
                    button(
                        self,
                        view,
                        s.spend_backup_no_button,
                        Style::Outlined,
                        Press::Passphrase(false),
                    ),
                ]));
                return blocks;
            }
            let way = g.way(g.at());
            blocks.push(Block::Progress(ProgressLineModel {
                done: (g.at() + 1) as f32 / g.total().max(1) as f32,
                line: Shown::made(Text::fill(
                    s.spend_backup_trying_progress,
                    &[
                        kind_name(s, way.kind),
                        if way.passphrase {
                            s.spend_backup_with_a_passphrase
                        } else {
                            s.spend_backup_no_passphrase
                        },
                        &Text::num(g.at() as u64 + 1),
                        &Text::num(g.total() as u64),
                    ],
                )),
            }));
        }
        blocks.push(Block::Buttons(vec![button(
            self,
            view,
            s.spend_backup_show_the_wallet,
            Style::Filled,
            Press::ShowWallet,
        )]));
        // A wallet worked out from seeds is compared with the one on the online computer.
        if let Some(g) = self.guess(standing) {
            blocks.push(say(if g.tried().is_empty() {
                s.spend_backup_open_online_wallet
            } else {
                s.spend_backup_open_this_one
            }));
        }
        if let Some(lines) = self.lines() {
            for (head, list) in [
                (s.spend_backup_receive, lines.receive()),
                (s.spend_backup_change, lines.change()),
            ] {
                blocks.push(say(head));
                blocks.extend(over_addresses(view, wallet, s));
                if hold == Withheld::Held {
                    blocks.push(back_up_first(s));
                    continue;
                }
                for a in list {
                    blocks.push(Block::Fact {
                        label: Shown::plain(""),
                        value: Shown::made(Text::of(a.as_str())),
                        mono: true,
                    });
                }
            }
        }
        let mut left = Vec::new();
        if 3 + self.addresses() < 50 {
            left.push(button(
                self,
                view,
                s.spend_backup_show_more_addresses,
                Style::Outlined,
                Press::MoreAddresses,
            ));
        }
        if self.guess(standing).is_some() {
            left.push(button(
                self,
                view,
                s.spend_backup_no_money_shows,
                Style::Outlined,
                Press::NoMoney,
            ));
        }
        blocks.push(Block::Buttons(left));
        blocks
    }

    fn write_card<'s>(&self, view: &View<'s>, s: &'s Strings) -> Vec<Block<'s, Pressed>> {
        if self.from_card() {
            return self.bring_card(view, s);
        }
        vec![say(s.spend_backup_in_sparrow_s)]
    }

    /// The stick's button, gated by the flow's own refusal, and beside it Lock where Faraday asks to
    /// lock first.
    fn stick_ways<'s>(
        &self,
        ways: &mut Vec<ButtonModel<'s, Pressed>>,
        view: &View<'s>,
        label: Text,
        s: &'s Strings,
    ) {
        let press = Press::Stick;
        let refusal = <SpendBackup as StepFlow>::refuses(self, &Own::from(press.clone()), view);
        let offered = match &refusal {
            None => Offered::Yes(FlowPress::Own(press.clone())),
            Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(why)),
        };
        ways.push(ButtonModel {
            label: Shown::made(label),
            style: Style::Outlined,
            offered,
            chosen: false,
            icon: None,
        });
        if matches!(refusal, Some(Refusal::LockFirst(_))) {
            ways.push(button(
                self,
                view,
                s.spend_backup_lock,
                Style::Outlined,
                Press::Lock,
            ));
        }
    }

    /// Bring the transaction: scan it, copy it in, or one already in Files.
    fn bring_card<'s>(&self, view: &View<'s>, s: &'s Strings) -> Vec<Block<'s, Pressed>> {
        let mut ways = vec![button(
            self,
            view,
            if self.from_card() {
                s.spend_backup_scan_the_psbt
            } else {
                s.spend_backup_scan
            },
            Style::Filled,
            Press::ScanPsbt,
        )];
        self.stick_ways(
            &mut ways,
            view,
            Text::fill(
                if self.from_card() {
                    s.spend_backup_on_medium
                } else {
                    s.spend_backup_copy_psbt_button
                },
                &[Words::of(s, view.facts.medium).a_noun()],
            ),
            s,
        );
        let mut blocks = vec![Block::Buttons(ways)];
        let files: Vec<_> = view
            .session
            .inbox()
            .iter()
            .filter(|f| f.kind == FileKind::Psbt && self.lists_psbt(f.id))
            .collect();
        // The spend's own file, by the name it came under (as `main`): it takes no press.
        let signing = |f: &faraday_kernel::session::FileView| {
            self.spend()
                .is_some_and(|open| open.source.as_str() == f.name.as_str())
        };
        {
            blocks.push(say(s.spend_backup_in_files));
            blocks.push(Block::List {
                rows: files
                    .into_iter()
                    .map(|f| {
                        let name = Shown::made(Text::of(f.name.as_str()));
                        if signing(f) {
                            return RowModel::info(
                                name,
                                Shown::plain(s.spend_backup_signing_this_one),
                            );
                        }
                        RowModel {
                            headline: name,
                            supporting: Shown::plain(s.spend_backup_use_this_one),
                            trailing: None,
                            offered: Offered::Yes(FlowPress::Own(Press::UsePsbt(f.id))),
                            chosen: false,
                            whole: false,
                            chevron: true,
                        }
                    })
                    .collect(),
                empty: nothing_in_yet(s),
            });
        }
        blocks
    }

    /// Put everything away: what waits for the stick, Done, Lock, Power off and Start over.
    fn away_card<'s>(&self, view: &View<'s>, s: &'s Strings) -> Vec<Block<'s, Pressed>> {
        let mut blocks: Vec<Block<'s, Pressed>> = view
            .session
            .outbox()
            .iter()
            .map(|f| line(Text::of(f.name.as_str())))
            .collect();
        blocks.push(Block::Buttons(vec![
            button(
                self,
                view,
                s.spend_backup_lock,
                Style::Outlined,
                Press::Lock,
            ),
            button(
                self,
                view,
                s.spend_backup_power_off,
                Style::Outlined,
                Press::PowerOff,
            ),
            button(
                self,
                view,
                s.spend_backup_start_over,
                Style::Text,
                Press::StartOver,
            ),
        ]));
        blocks
    }
}

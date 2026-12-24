use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_key_making::{Act, CHOICES, LockRefusal, PerClick, Press as Making, QuizState};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, ChoiceModel, Offered, OptionRow, RevealForm, Shown, StepperModel, Style,
};
use faraday_present::aids::{Aids, DieAid};
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::start::Start;
use crate::{Answer, Dice, KeyGen, Own, Press, Refusal, Step, Why};

type Pressing = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NoStart => Line::Fixed(s.keygen_not_chosen),
            Refusal::NotOffered => Line::Fixed(s.keygen_not_yet),
            Refusal::EntriesShort { have, need } => Line::Filled(Text::fill(
                s.keygen_entry_count,
                &[&Text::num(*have as u64), &Text::num(*need as u64)],
            )),
            Refusal::Lock(LockRefusal::Stick) => {
                Line::Filled(Text::fill(s.stick_keys_keys_load, &[s.medium_stick_inline]))
            }
            Refusal::Lock(why) => Line::Fixed(match why {
                LockRefusal::NotMade => s.keygen_not_made_yet,
                LockRefusal::Locked | LockRefusal::SelfTest | LockRefusal::Stick => {
                    s.keygen_not_yet
                }
                LockRefusal::Practice => s.practice_refused,
                LockRefusal::PassphrasesDiffer => s.pass_pair_differ,
                LockRefusal::EyeWaits => s.keygen_show_the_passphrase_first,
            }),
            Refusal::Practice => Line::Fixed(s.practice_refused),
            Refusal::QuizOpen => Line::Fixed(s.keygen_quiz_skip_warning),
            Refusal::Mix(note) => Line::Filled(faraday_present::making::note_line(s, *note)),
        }
    }
}

impl Refused for Refusal {}

impl Why {
    pub(crate) fn words(&self, s: &'static Strings) -> Text {
        match self {
            Why::Stick => Text::fill(s.stick_keys_keys_load, &[s.medium_stick_inline]),
            Why::Duplicate(fp) => Text::fill(
                s.wallet_is_already_loaded,
                &[&faraday_organisms::fp_text(fp.0)],
            ),
            Why::Words(t) => Text::fill(s.wallet_not_a_valid, &[t]),
            Why::NotAllowed(t) => Text::fill(s.wallet_is_not_a_key, &[t]),
            Why::Network(a, b) => Text::fill(
                s.wallet_is_not_the_network,
                &[
                    faraday_strings::network_name(*a),
                    faraday_strings::network_name(*b),
                ],
            ),
            Why::Moving => Text::of(s.wallet_moving),
            Why::SelfTest => Text::of(s.vault_load_after_selftest),
            Why::WrongKey { wanted, got } => Text::fill(s.wallet_these_words_give, &[got, wanted]),
            Why::NotOfWallet { got, wallet } => Text::fill(s.wallet_these_words, &[got, wallet]),
            Why::NotAWallet(e) => Text::fill(s.wallet_not_a_wallet, &[e]),
            Why::SilentDiffers(fp) => Text::fill(s.wallet_silent_differs, &[fp]),
            Why::SilentOtherKey { key, record } => {
                Text::fill(s.wallet_silent_other_key, &[key, record])
            }
            Why::NotYourKey(fp) => Text::fill(s.wallet_not_your_key, &[fp]),
            Why::NotBackedUp(fp) => Text::fill(s.wallet_not_backed_up, &[fp]),
            Why::Unconfirmed => Text::of(s.wallet_confirm_unconfirmed),
            Why::AccountUnchosen => Text::of(s.wallet_account_unchosen),
            Why::MuSigOneSeed => Text::of(s.wallet_musig_one_seed),
            Why::File(t) => t.clone().unwrap_or_else(|| Text::of(s.wallet_no_such_file)),
        }
    }
}

impl KeyGen {
    /// A press as the card offers it: refused where the one gate refuses it.
    fn offered(&self, view: &View<'_>, press: Press) -> Offered<Pressing> {
        match StepFlow::refuses(self, &Own::from(press.clone()), view) {
            None => Offered::Yes(FlowPress::Own(press)),
            Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
        }
    }

    fn button<'s>(
        &self,
        view: &View<'_>,
        label: Shown<'s>,
        style: Style,
        press: Press,
    ) -> ButtonModel<'s, Pressing> {
        ButtonModel {
            label,
            style,
            offered: self.offered(view, press),
            chosen: false,
            icon: None,
        }
    }

    fn rows<'s>(&self, rows: Vec<OptionRow<'s, Pressing>>) -> Block<'s, Pressing> {
        Block::Choose(ChoiceModel {
            rows,
            more: None,
            enabled: !self.making.locked(),
        })
    }

    fn start_card<'s>(&'s self, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        // The choices not listed first stand under Other forms, closed at first.
        let (others, first): (Vec<Start>, Vec<Start>) =
            self.starts().into_iter().partition(|start| start.other());
        let closed = !others.is_empty() && !self.others_open;
        let rows = first
            .into_iter()
            .chain(others.into_iter().filter(|_| !closed))
            .map(|start| {
                let name = match start {
                    Start::Make(faraday_forms::Form::Slip39) => s.keygen_make_slip_39_shares,
                    Start::Make(f) | Start::Type(f) => f.name(),
                    Start::Scan => s.keygen_scan_a_seedqr,
                };
                OptionRow {
                    name: Shown::plain(name),
                    line: Shown::plain(""),
                    on: self.start == Some(start),
                    press: FlowPress::Own(Press::Start(start.index())),
                    tip: None,
                }
            })
            .collect();
        vec![Block::Choose(ChoiceModel {
            rows,
            more: closed.then(|| {
                (
                    Shown::plain(s.entry_other_forms),
                    FlowPress::Own(Press::Others),
                )
            }),
            enabled: !self.making.locked(),
        })]
    }

    /// The counts of words; for SLIP-39 shares a share's, with how many are dealt and how many of
    /// them restore the key, which Continue takes together.
    fn length_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let split = self.making.split();
        let rows = self
            .making
            .counts()
            .iter()
            .map(|&n| OptionRow {
                name: Shown::made(Text::fill(s.keygen_words_n, &[&Text::num(u64::from(n))])),
                line: Shown::plain(""),
                on: usize::from(n) == self.making.words()
                    && (self.passed.length || split.is_some()),
                press: FlowPress::Own(Press::Making(Making::Words(n))),
                tip: None,
            })
            .collect();
        let mut blocks = vec![self.rows(rows)];
        if let Some((needed, dealt)) = split {
            blocks.push(self.stepper(
                view,
                s,
                (s.keygen_shares_needed, needed),
                (needed > 2).then_some(Making::Needed(-1)),
                (needed < dealt).then_some(Making::Needed(1)),
            ));
            blocks.push(self.stepper(
                view,
                s,
                (s.keygen_shares_dealt, dealt),
                (dealt > 2).then_some(Making::Dealt(-1)),
                (dealt < faraday_key_making::MOST_SHARES).then_some(Making::Dealt(1)),
            ));
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.keygen_any_of_the_shares,
                &[&Text::num(u64::from(needed)), &Text::num(u64::from(dealt))],
            ))));
        }
        blocks
    }

    /// A count between its − and +, each dimmed where the count goes no further.
    fn stepper<'s>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
        (label, value): (&'static str, u8),
        minus: Option<Making>,
        plus: Option<Making>,
    ) -> Block<'s, Pressing> {
        let offer =
            |p: Option<Making>| p.map_or(Offered::No, |p| self.offered(view, Press::Making(p)));
        Block::Stepper(StepperModel {
            label: Shown::plain(label),
            value: usize::from(value),
            minus: offer(minus),
            plus: offer(plus),
            tips: (s.tip_decrease, s.tip_increase),
        })
    }

    /// The ways, as the key-making part draws them (Make a new wallet's card draws the same).
    /// Practice takes none of them for SLIP-39 shares.
    fn source_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        faraday_present::making::ways_where(&self.making, s, !self.no_shares(view), |p| {
            FlowPress::Own(Press::Making(p))
        })
    }

    /// The pad of the way chosen, as the key-making part draws it, with the working and Words so far
    /// in the clear: the entries are on the screen.
    fn enter_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = faraday_present::making::pad_with(
            &self.making,
            s,
            &|p| self.offered(view, Press::Making(p)),
            faraday_present::making::PadAt::on(
                view,
                faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
                    FlowPress::Own(Press::EntryKey(t))
                }),
            )
            .checked(),
        );
        if self.making.split_asked() {
            blocks.push(Block::Heading(Shown::plain(s.waiting_for_randomness)));
        }
        blocks
    }

    /// The words of a key made from entries on the screen, one row per word with no eye (and
    /// none while a hide stands); the generator's through the reveal part: masked until the
    /// device check answered Show's own ask, then the Show (or Hide) button.
    fn words_blocks<'s>(
        &'s self,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        let rows = (0..self.making.words())
            .map(|i| {
                (
                    Shown::made(Text::of(&(i + 1).to_string())),
                    self.word(i, view),
                )
            })
            .collect();
        if !self.making.words_behind_eye() {
            return faraday_present::making::words_made(view, rows);
        }
        vec![faraday_present::reveal::block(
            &self.reveal,
            crate::state::Shows::Words,
            rows,
            true,
            RevealForm::Button {
                offered: self.offered(view, Press::Making(Making::Show)),
                show: Shown::plain(s.keygen_show_words),
                hide: Shown::plain(s.keygen_hide_words),
            },
        )]
    }

    fn key_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        if self.making.made() {
            blocks.extend(self.words_blocks(view, s));
        }
        if let Some(key) = self.key
            && let Some(k) = view.session.key(key)
        {
            blocks.push(Block::Fact {
                label: Shown::plain(s.keygen_fingerprint),
                value: Shown::made(faraday_organisms::fp_text(k.fingerprint.0)),
                mono: true,
            });
        }
        if !self.making.locked() {
            blocks.push(Block::Buttons(vec![self.button(
                view,
                Shown::plain(s.keygen_lock_button),
                Style::Filled,
                Press::Lock,
            )]));
        }
        blocks
    }

    /// SLIP-39's Check card: the counts behind the shares and their cautions.
    fn check_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        faraday_present::making::check_card(
            &self.making,
            s,
            &|p| self.offered(view, Press::Making(p)),
            view,
        )
    }

    /// The words, or the share on screen with the key it is of.
    fn words_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let share = self.making.share_at().zip(self.making.split());
        if let Some(((at, of), (needed, _))) = share {
            if let Some(fp) = self.making.share_fingerprint() {
                blocks.push(Block::Fact {
                    label: Shown::plain(s.keygen_fingerprint),
                    value: Shown::made(faraday_organisms::fp_text(fp.0)),
                    mono: true,
                });
            }
            blocks.push(Block::Fact {
                label: Shown::plain(s.keygen_share),
                value: Shown::made(Text::fill(
                    s.keygen_of_needed,
                    &[
                        &Text::num(at as u64 + 1),
                        &Text::num(of as u64),
                        &Text::num(u64::from(needed)),
                    ],
                )),
                mono: false,
            });
        }
        blocks.extend(self.words_blocks(view, s));
        if share.is_some_and(|((at, _), _)| at > 0) {
            blocks.push(Block::Buttons(vec![self.button(
                view,
                Shown::plain(s.keygen_previous_share),
                Style::Outlined,
                Press::Making(Making::Share(-1)),
            )]));
        }
        blocks
    }

    /// The result: the key's name and fingerprint (nothing of its secret), and the next steps.
    /// Done is the container's own button.
    fn made_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let Some(k) = self.key.and_then(|key| view.session.key(key)) else {
            return blocks;
        };
        // The key's name where it has one; a key with none is called by its fingerprint below.
        if let Some(name) = faraday_keys::own_name(k.fingerprint, k.name.as_str()) {
            blocks.push(Block::Fact {
                label: Shown::plain(s.details_name),
                value: Shown::made(Text::of(name)),
                mono: false,
            });
        }
        blocks.push(Block::Fact {
            label: Shown::plain(s.keygen_fingerprint),
            value: Shown::made(faraday_organisms::fp_text(k.fingerprint.0)),
            mono: true,
        });
        blocks.push(Block::Buttons(vec![
            self.button(
                view,
                Shown::plain(s.keygen_result_wallet),
                Style::Filled,
                Press::Wallet,
            ),
            self.button(
                view,
                Shown::plain(s.keygen_another),
                Style::Tonal,
                Press::Another,
            ),
        ]));
        blocks
    }

    fn quiz_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let making = &self.making;
        // The bytes of a quiz's order may come late: the first quiz's, or the next share's.
        let awaited = making
            .order_asked()
            .then(|| Block::Heading(Shown::plain(s.waiting_for_randomness)));
        let Some(q) = making.quiz_on_screen(view) else {
            return awaited.into_iter().collect();
        };
        let mut blocks = Vec::new();
        let (done, all) = q.progress();
        let share = making.share_quizzed();
        if making.backed_up() {
            blocks.push(Block::Heading(if making.skipped() {
                Shown::plain(s.keygen_quiz_skipped)
            } else {
                Shown::made(match share {
                    Some((_, n)) => Text::fill(s.keygen_all_shares_right, &[&Text::num(n as u64)]),
                    None => Text::fill(s.keygen_all_words_right, &[&Text::num(all as u64)]),
                })
            }));
            return blocks;
        }
        let (done, all) = (Text::num(done as u64), Text::num(all as u64));
        blocks.push(Block::Heading(Shown::made(match share {
            Some((at, n)) => Text::fill(
                s.keygen_quiz_progress,
                &[&Text::num(at as u64 + 1), &Text::num(n as u64), &done, &all],
            ),
            None => Text::fill(s.keygen_of_right, &[&done, &all]),
        })));
        // A share passed whose next one's order has no bytes yet: they are awaited, or where none
        // came Continue asks for them again.
        if q.state() == QuizState::Passed {
            blocks.extend(awaited);
            return blocks;
        }
        blocks.push(Block::Heading(Shown::made(Text::fill(
            s.keygen_which_is_word,
            &[&Text::num(q.position() as u64 + 1)],
        ))));
        let rows = (0..CHOICES)
            .map(|slot| OptionRow {
                name: Shown::plain(q.choice(slot)),
                line: Shown::plain(""),
                on: q.picked() == Some(slot),
                press: FlowPress::Own(Press::Making(Making::Pick(slot as u8))),
                tip: None,
            })
            .collect();
        blocks.push(self.rows(rows));
        if q.state() == QuizState::Wrong {
            blocks.push(Block::Heading(Shown::plain(s.keygen_not_that_one)));
            blocks.push(Block::Buttons(vec![
                self.button(
                    view,
                    Shown::plain(s.keygen_ask_it_again),
                    Style::Filled,
                    Press::Making(Making::Retry),
                ),
                self.button(
                    view,
                    Shown::plain(s.keygen_show_the_words),
                    Style::Text,
                    Press::Review,
                ),
            ]));
        }
        if making.skip_asked() {
            blocks.push(Block::Heading(Shown::plain(s.keygen_quiz_skip_warning)));
        }
        blocks.push(Block::Buttons(vec![self.button(
            view,
            Shown::plain(if making.skip_asked() && share.is_some() {
                s.keygen_skip_and_add
            } else {
                s.keygen_skip_the_quiz
            }),
            Style::Text,
            Press::Making(Making::Skip),
        )]));
        blocks
    }
}

impl KeyGen {
    /// The computer's die beside the dice (`docs/CODEX32.md` §5.6), handed to the host strip: the
    /// die, Roll (Stop while a click waits for randomness; dimmed once the entries are in), how
    /// many rolls a click makes and whose rolls they are.
    fn die_aids(&self, aids: &mut Aids<'_, Pressing>, s: &'static Strings) {
        let press = |act| FlowPress::Own(Press::Making(Making::Roller(act)));
        let die = self.making.die();
        let (label, offered) = if die.rolling() {
            (s.roller_stop, Offered::Yes(press(Act::Stop)))
        } else if self.making.die_room() > 0 {
            (s.roller_roll, Offered::Yes(press(Act::Roll)))
        } else {
            (s.roller_roll, Offered::No)
        };
        aids.main(Shown::plain(label), Shown::plain(label), offered);
        let choices = [
            (s.roller_one, PerClick::One, Act::Per(PerClick::One)),
            (s.roller_five, PerClick::Five, Act::Per(PerClick::Five)),
            (s.roller_ten, PerClick::Ten, Act::Per(PerClick::Ten)),
            (
                s.roller_to_the_end,
                PerClick::ToEnd,
                Act::Per(PerClick::ToEnd),
            ),
            (s.roller_number, PerClick::Typed, Act::Count),
        ];
        let named = choices
            .iter()
            .find(|(_, per, _)| *per == die.per())
            .map_or(s.roller_one, |(name, _, _)| *name);
        // Number typed: the number stands in its place.
        let per = if die.per() == PerClick::Typed && !die.typed().is_empty() {
            die.typed()
        } else {
            named
        };
        aids.die(DieAid {
            face: die.landed(),
            tumble: self.making.die_tumble(),
            per: Shown::made(Text::fill(s.host_rolls_per_click, &[per])),
            choices: choices
                .into_iter()
                .map(|(name, per, act)| {
                    (
                        Shown::plain(name),
                        Offered::Yes(press(act)),
                        per == die.per(),
                    )
                })
                .collect(),
        });
        aids.line(Shown::plain(s.roller_by_this_computer));
    }
}

impl ShowFlow for KeyGen {
    /// Practice's lines on the Key card, handed to the host strip and never drawn in the card:
    /// what Lock in adds in place of the words made, and after it the sample added (`docs/MODES.md`
    /// §7).
    fn aids<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Pressing> {
        let s = show.strings();
        let mut aids = Aids::new(view);
        if self.at == Step::Enter && self.making.die_offered(view) {
            self.die_aids(&mut aids, s);
        }
        if let Some(h) = self.handed.as_ref().filter(|_| !self.adding) {
            let (name, fp) = Self::handout_names(h, s);
            aids.line(Shown::made(Text::fill(
                s.keygen_added_sample,
                &[&name, &fp],
            )));
        } else if self.at == Step::Key
            && self.making.made()
            && !self.making.locked()
            && let Some(h) = self.handout(view)
        {
            let (name, fp) = Self::handout_names(&h, s);
            aids.line(Shown::made(Text::fill(
                s.keygen_lock_in_adds,
                &[&name, &fp],
            )));
        }
        aids
    }

    type Press = Press;

    /// Why the session refused the key, on the step that adds it; on Words and in the quiz, that
    /// the quiz's order had no randomness.
    fn failure(&self, _view: &View<'_>, show: &Show<'_>) -> Option<Line> {
        let s = show.strings();
        let refused = self
            .failed
            .as_ref()
            .filter(|_| self.at == self.adds_at())
            .map(|why| Line::Filled(why.words(s)));
        let note = self
            .making
            .note()
            .filter(|_| matches!(self.at, Step::Words | Step::Quiz))
            .map(|note| Line::Filled(faraday_present::making::note_line(s, note)));
        refused.or(note)
    }

    fn cancel_question(&self, show: &Show<'_>) -> &'static str {
        show.strings().flow_cancel_key_title
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            // Continue where the words showed as they came in, else Make the words.
            Step::Enter if self.making.made() => s.keygen_continue,
            Step::Enter => s.keygen_make_the_words,
            Step::Words => match self.making.share_at() {
                Some((at, of)) if at + 1 < of => s.keygen_next_share,
                Some(_) => s.keygen_i_wrote_them_all,
                None => s.keygen_i_wrote_them,
            },
            Step::Made => s.keygen_done,
            Step::Quiz => s.keygen_continue,
            _ => s.keygen_continue,
        }
    }

    fn title(&self, s: Step, show: &Show<'_>) -> Line {
        let w = show.strings();
        Line::Fixed(match s {
            Step::Start => w.keygen_make_a_new_key,
            Step::Length => w.keygen_length,
            Step::Source => w.keygen_randomness,
            Step::Enter => w.keygen_entries,
            Step::Check => w.keygen_check,
            Step::Key => w.keygen_key,
            Step::Words => w.keygen_words,
            Step::Quiz => w.keygen_quiz,
            Step::Made => w.keygen_result_made,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Start(i) => Line::Fixed(match Start::at(*i) {
                Some(Start::Make(faraday_forms::Form::Slip39)) => s.keygen_make_slip_39_shares,
                Some(Start::Make(f) | Start::Type(f)) => f.name(),
                Some(Start::Scan) => s.keygen_scan_a_seedqr,
                None => s.keygen_not_chosen,
            }),
            Answer::Length(n) => {
                Line::Filled(Text::fill(s.keygen_words_n, &[&Text::num(u64::from(*n))]))
            }
            Answer::Split(needed, dealt, words) => Line::Filled(Text::fill(
                s.keygen_slip_39_of_shares,
                &[
                    &Text::num(u64::from(*needed)),
                    &Text::num(u64::from(*dealt)),
                    &Text::num(u64::from(*words)),
                ],
            )),
            Answer::Cautions(0) => Line::Fixed(s.keygen_no_cautions),
            Answer::Cautions(1) => Line::Fixed(s.keygen_1_caution),
            Answer::Cautions(n) => {
                Line::Filled(Text::fill(s.keygen_cautions, &[&Text::num(u64::from(*n))]))
            }
            Answer::Shares(n) => {
                Line::Filled(Text::fill(s.keygen_shares_n, &[&Text::num(u64::from(*n))]))
            }
            Answer::Source(i) => faraday_key_making::Way::at(*i)
                .map_or(Line::Fixed(s.keygen_not_chosen), |way| {
                    Line::Filled(faraday_present::making::way_name(s, way))
                }),
            // Rolls this computer made say so (`docs/CODEX32.md` §5.6).
            Answer::Entered {
                dice: Dice::Simulated,
                ..
            } => Line::Fixed(s.roller_entropy_simulated),
            Answer::Entered {
                dice: Dice::Both, ..
            } => Line::Fixed(s.roller_entropy_both),
            Answer::Entered {
                have,
                need,
                dice: Dice::Yours,
            } => Line::Filled(Text::fill(
                s.keygen_entry_count,
                &[&Text::num(*have as u64), &Text::num(*need as u64)],
            )),
            Answer::Key => Line::Fixed(s.keygen_key),
            Answer::Words => Line::Fixed(s.keygen_words),
            Answer::Quiz { skipped } => Line::Fixed(if *skipped {
                s.keygen_quiz_skipped
            } else {
                s.keygen_quiz
            }),
        })
    }

    /// The BIP-39 list, open at the word of Words so far or of the strip that was pressed, or on
    /// the Pi's panel Words so far as a page of their own.
    fn sheet<'s>(
        &'s self,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<faraday_present::FlowSheet<'s, Step, Press>> {
        if self.at != Step::Enter {
            return None;
        }
        let sheet = faraday_present::making::sheet(
            &self.making,
            show.strings(),
            &|p| self.offered(view, Press::Making(p)),
            view,
        )?;
        Some(faraday_present::FlowSheet {
            head: sheet.head,
            body: sheet.body,
            close: Press::Making(sheet.close),
            opening: sheet.opening,
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Start => self.start_card(s),
            Step::Length => self.length_card(view, s),
            Step::Source => self.source_card(view, s),
            Step::Enter => self.enter_card(view, s),
            Step::Check => self.check_card(view, s),
            Step::Key => self.key_card(view, s),
            Step::Words => self.words_card(view, s),
            Step::Quiz => self.quiz_card(view, s),
            Step::Made => self.made_card(view, s),
        })
    }
}

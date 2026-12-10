use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_key_making::{CHOICES, COUNTS, LockRefusal, Press as Making, QuizState};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, ChoiceModel, Offered, OptionRow, RevealForm, Shown, Style};
use faraday_present::aids::Aids;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::start::Start;
use crate::{Answer, KeyGen, Own, Press, Refusal, Step, Why};

type Pressing = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NoStart | Refusal::NoLength => Line::Fixed(s.keygen_not_chosen),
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
        let rows = self
            .starts()
            .into_iter()
            .map(|start| {
                let name = match start {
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
        vec![self.rows(rows)]
    }

    fn length_card<'s>(&'s self, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let rows = COUNTS
            .iter()
            .map(|&n| OptionRow {
                name: Shown::made(Text::fill(s.keygen_words_n, &[&Text::num(u64::from(n))])),
                line: Shown::plain(""),
                on: usize::from(n) == self.making.words() && self.passed.length,
                press: FlowPress::Own(Press::Making(Making::Words(n))),
                tip: None,
            })
            .collect();
        vec![self.rows(rows)]
    }

    /// The ways, as the key-making part draws them (Make a new wallet's card draws the same).
    fn source_card<'s>(&'s self, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        faraday_present::making::ways(&self.making, s, |p| FlowPress::Own(Press::Making(p)))
    }

    /// The pad of the way chosen, as the key-making part draws it, with the working and Words so far
    /// in the clear: the entries are on the screen.
    fn enter_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        faraday_present::making::pad_with(
            &self.making,
            s,
            &|p| self.offered(view, Press::Making(p)),
            faraday_present::making::PadAt::on(
                view,
                faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
                    FlowPress::Own(Press::EntryKey(t))
                }),
            ),
        )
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
        if let Some(why) = self.failed.as_ref() {
            blocks.push(Block::Refused(Shown::made(why.words(s))));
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

    fn words_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = self.words_blocks(view, s);
        if let Some(note) = self.making.note() {
            blocks.push(Block::Refused(Shown::made(
                faraday_present::making::note_line(s, note),
            )));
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
        let Some(q) = making.quiz_on_screen(view) else {
            return Vec::new();
        };
        let mut blocks = Vec::new();
        let (done, all) = q.progress();
        if making.skipped() {
            blocks.push(Block::Heading(Shown::plain(s.keygen_quiz_skipped)));
            return blocks;
        }
        if q.state() == QuizState::Passed {
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.keygen_entry_count,
                &[&Text::num(done as u64), &Text::num(all as u64)],
            ))));
            return blocks;
        }
        blocks.push(Block::Heading(Shown::made(Text::fill(
            s.keygen_which_is_word,
            &[&Text::num(q.position() as u64 + 1)],
        ))));
        let rows = (0..CHOICES)
            .map(|slot| OptionRow {
                name: Shown::plain(
                    q.choices()
                        .get(slot)
                        .map_or("", |&i| faraday_bip::bip39::Language::English.word(i)),
                ),
                line: Shown::plain(""),
                on: q.picked() == Some(slot),
                press: FlowPress::Own(Press::Making(Making::Pick(slot as u8))),
                tip: None,
            })
            .collect();
        blocks.push(self.rows(rows));
        if q.state() == QuizState::Wrong {
            blocks.push(Block::Heading(Shown::plain(s.keygen_not_that_one)));
            blocks.push(Block::Buttons(vec![self.button(
                view,
                Shown::plain(s.keygen_ask_it_again),
                Style::Filled,
                Press::Making(Making::Retry),
            )]));
        }
        if making.skip_asked() {
            blocks.push(Block::Heading(Shown::plain(s.keygen_quiz_skip_warning)));
        }
        blocks.push(Block::Buttons(vec![self.button(
            view,
            Shown::plain(s.keygen_skip_the_quiz),
            Style::Text,
            Press::Making(Making::Skip),
        )]));
        blocks
    }
}

impl ShowFlow for KeyGen {
    /// Practice's lines on the Key card, handed to the host strip and never drawn in the card:
    /// what Lock in adds in place of the words made, and after it the sample added (`docs/MODES.md`
    /// §7).
    fn aids<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Pressing> {
        let s = show.strings();
        let mut aids = Aids::new(view);
        if let Some(h) = &self.handed {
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

    fn cancel_question(&self, show: &Show<'_>) -> &'static str {
        show.strings().flow_cancel_key_title
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            // Continue where the words showed as they came in, else Make the words.
            Step::Enter if self.making.made() => s.keygen_continue,
            Step::Enter => s.keygen_make_the_words,
            Step::Words => s.keygen_i_wrote_them,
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
                Some(Start::Make(f) | Start::Type(f)) => f.name(),
                Some(Start::Scan) => s.keygen_scan_a_seedqr,
                None => s.keygen_not_chosen,
            }),
            Answer::Length(n) => {
                Line::Filled(Text::fill(s.keygen_words_n, &[&Text::num(u64::from(*n))]))
            }
            Answer::Source(i) => faraday_key_making::Way::at(*i)
                .map_or(Line::Fixed(s.keygen_not_chosen), |way| {
                    Line::Filled(faraday_present::making::way_name(s, way))
                }),
            Answer::Entered { have, need } => Line::Filled(Text::fill(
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
            Step::Length => self.length_card(s),
            Step::Source => self.source_card(s),
            Step::Enter => self.enter_card(view, s),
            Step::Key => self.key_card(view, s),
            Step::Words => self.words_card(view, s),
            Step::Quiz => self.quiz_card(view, s),
            Step::Made => self.made_card(view, s),
        })
    }
}

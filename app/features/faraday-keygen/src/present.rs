use faraday_bip::keys::Fingerprint;
use faraday_entropy::Source;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_key_making::{
    CHOICES, COUNTS, LockRefusal, Note, Press as Making, QuizState, WAYS, Way,
};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, ChoiceModel, Offered, OptionRow, Shown, Style};
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::start::Start;
use crate::{Answer, KeyGen, Own, Press, Refusal, Step, Why};

type Pressing = FlowPress<Step, Press>;

fn fp_text(fp: Fingerprint) -> Text {
    let mut out = Text::new();
    for byte in fp.0 {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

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
        }
    }
}

impl Refused for Refusal {}

impl Why {
    pub(crate) fn words(&self, s: &'static Strings) -> Text {
        match self {
            Why::Stick => Text::fill(s.stick_keys_keys_load, &[s.medium_stick_inline]),
            Why::Duplicate(fp) => Text::fill(s.wallet_is_already_loaded, &[&fp_text(*fp)]),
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

fn way_name(s: &'static Strings, way: Way) -> Text {
    match way {
        Way::DiceWords => Text::of(s.keygen_words_chosen),
        Way::DiceFlips => Text::fill(s.keygen_flip_mode, &[s.create_source_dice]),
        Way::Coins => Text::of(s.create_source_coins),
        Way::DiceHashed => Text::of(s.dice_procedure_hashed),
        Way::DiceSixAsZero => Text::of(s.dice_procedure_six_as_zero),
        Way::Hex => Text::of(s.create_source_hex),
        Way::Cards => Text::of(s.create_source_cards),
        Way::Device => Text::of(s.create_source_device),
    }
}

fn note_line(s: &'static Strings, note: Note) -> Text {
    match note {
        Note::DieHasSix => Text::of(s.keygen_a_die_has_six),
        Note::NoMoreNeeded => Text::of(s.keygen_no_more_are),
        Note::CardAlreadyDrawn => Text::of(s.keygen_card_already_drawn),
        Note::EntryCount { have, need } => Text::fill(
            s.keygen_entry_count,
            &[&Text::num(have as u64), &Text::num(need as u64)],
        ),
        Note::NoRandomness => Text::of(s.keygen_not_yet),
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

    /// The step's forward control: Next as the flow container sends it, refused as the flow's
    /// own Forward would refuse it.
    fn next<'s>(&self, label: &'static str, refusal: Option<Refusal>) -> Block<'s, Pressing> {
        Block::Buttons(vec![ButtonModel {
            label: Shown::plain(label),
            style: Style::Filled,
            offered: match refusal {
                None => Offered::Yes(FlowPress::Forward),
                Some(why) => Offered::Refused(FlowPress::Forward, faraday_present::refused(&why)),
            },
            chosen: false,
            icon: None,
        }])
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

    fn source_card<'s>(&'s self, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let rows = WAYS
            .iter()
            .map(|&way| OptionRow {
                name: Shown::made(way_name(s, way)),
                line: Shown::plain(""),
                on: way == self.making.way(),
                press: FlowPress::Own(Press::Making(Making::Way(way.index()))),
                tip: None,
            })
            .collect();
        vec![self.rows(rows)]
    }

    fn enter_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let making = &self.making;
        let (have, need) = making.progress();
        let mut blocks = vec![Block::Fact {
            label: Shown::plain(s.keygen_entries),
            value: Shown::made(Text::fill(
                s.keygen_entry_count,
                &[&Text::num(have as u64), &Text::num(need as u64)],
            )),
            mono: true,
        }];
        let own = Press::Making;
        let keys = |labels: &[(&'static str, Making)]| {
            Block::Buttons(
                labels
                    .iter()
                    .map(|(label, press)| {
                        self.button(view, Shown::plain(*label), Style::Tonal, own(press.clone()))
                    })
                    .collect(),
            )
        };
        let faces = ["1", "2", "3", "4", "5", "6"];
        match making.source() {
            Source::Dice if making.way() == Way::DiceFlips => {
                let list: Vec<_> = faces
                    .iter()
                    .zip(1u8..)
                    .map(|(l, n)| (*l, Making::DieFlip(n)))
                    .collect();
                blocks.push(keys(&list));
            }
            Source::Dice => {
                let list: Vec<_> = faces
                    .iter()
                    .zip(1u8..)
                    .map(|(l, n)| (*l, Making::Roll(n)))
                    .collect();
                blocks.push(keys(&list));
            }
            Source::Coins => blocks.push(keys(&[
                ("1", Making::Flip(true)),
                ("0", Making::Flip(false)),
            ])),
            Source::Hex => {
                let digits = [
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "a", "b", "c", "d", "e", "f",
                ];
                let list: Vec<_> = digits
                    .iter()
                    .map(|d| (*d, Making::Hex(d.chars().next().unwrap_or('0'))))
                    .collect();
                blocks.push(keys(&list));
            }
            Source::Cards => {
                let ranks = [
                    "A", "2", "3", "4", "5", "6", "7", "8", "9", "T", "J", "Q", "K",
                ];
                let list: Vec<_> = ranks
                    .iter()
                    .zip(0u8..)
                    .map(|(l, n)| (*l, Making::Rank(n)))
                    .collect();
                blocks.push(keys(&list));
                let suits = ["S", "H", "D", "C"];
                let list: Vec<_> = suits
                    .iter()
                    .zip(0u8..)
                    .map(|(l, n)| (*l, Making::Suit(n)))
                    .collect();
                blocks.push(keys(&list));
            }
            Source::Device => blocks.push(Block::Buttons(vec![self.button(
                view,
                Shown::plain(s.keygen_generator),
                Style::Filled,
                own(Making::Draw),
            )])),
            Source::SeedXor | Source::Camera | Source::Mix => {}
        }
        if let Some(note) = making.note() {
            blocks.push(Block::Heading(Shown::made(note_line(s, note))));
        }
        blocks.push(Block::Buttons(vec![
            self.button(
                view,
                Shown::plain(s.keygen_undo),
                Style::Text,
                own(Making::Undo),
            ),
            self.button(
                view,
                Shown::plain(s.keygen_clear),
                Style::Text,
                own(Making::Clear),
            ),
        ]));
        let short =
            (!making.made() && !making.ready()).then_some(Refusal::EntriesShort { have, need });
        blocks.push(self.next(s.keygen_make_the_words, short));
        blocks
    }

    /// The words, hidden until shown; the eye is the Show button.
    fn words_blocks<'s>(&'s self) -> Vec<Block<'s, Pressing>> {
        let shown = self.making.shown();
        (0..self.making.words())
            .map(|i| Block::Fact {
                label: Shown::made(Text::of(&(i + 1).to_string())),
                value: match (shown, self.making.word(i)) {
                    (true, Some(w)) => Shown::secret(w),
                    _ => Shown::plain("\u{2022}\u{2022}\u{2022}\u{2022}"),
                },
                mono: true,
            })
            .collect()
    }

    fn show_button<'s>(&self, view: &View<'_>, s: &'static Strings) -> Block<'s, Pressing> {
        let label = if self.making.shown() {
            s.keygen_hide_words
        } else {
            s.keygen_show_words
        };
        Block::Buttons(vec![self.button(
            view,
            Shown::plain(label),
            Style::Tonal,
            Press::Making(Making::Show),
        )])
    }

    fn key_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        if self.making.made() {
            blocks.extend(self.words_blocks());
            blocks.push(self.show_button(view, s));
        }
        if let Some(key) = self.key
            && let Some(k) = view.session.key(key)
        {
            blocks.push(Block::Fact {
                label: Shown::plain(s.keygen_fingerprint),
                value: Shown::made(fp_text(k.fingerprint)),
                mono: true,
            });
        }
        if let Some(why) = self.failed.as_ref() {
            blocks.push(Block::Heading(Shown::made(why.words(s))));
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
        let mut blocks = self.words_blocks();
        if let Some(note) = self.making.note() {
            blocks.push(Block::Heading(Shown::made(note_line(s, note))));
        }
        blocks.push(self.show_button(view, s));
        blocks.push(self.next(s.keygen_i_wrote_them, None));
        blocks
    }

    fn quiz_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let making = &self.making;
        let Some(q) = making.quiz() else {
            return Vec::new();
        };
        let mut blocks = Vec::new();
        let (done, all) = q.progress();
        if making.skipped() {
            blocks.push(Block::Heading(Shown::plain(s.keygen_quiz_skipped)));
            blocks.push(self.next(s.keygen_done, None));
            return blocks;
        }
        if q.state() == QuizState::Passed {
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.keygen_entry_count,
                &[&Text::num(done as u64), &Text::num(all as u64)],
            ))));
            blocks.push(self.next(s.keygen_done, None));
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
        } else {
            blocks.push(Block::Buttons(vec![self.button(
                view,
                Shown::plain(s.keygen_continue),
                Style::Filled,
                Press::Making(Making::Answer),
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
    type Press = Press;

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
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine(match a {
            Answer::Start(i) => Line::Fixed(match Start::at(*i) {
                Some(Start::Make(f) | Start::Type(f)) => f.name(),
                Some(Start::Scan) => s.keygen_scan_a_seedqr,
                None => s.keygen_not_chosen,
            }),
            Answer::Length(n) => {
                Line::Filled(Text::fill(s.keygen_words_n, &[&Text::num(u64::from(*n))]))
            }
            Answer::Source(i) => Way::at(*i).map_or(Line::Fixed(s.keygen_not_chosen), |way| {
                Line::Filled(way_name(s, way))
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
        })
    }
}

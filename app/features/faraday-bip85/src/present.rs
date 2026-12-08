use faraday_kernel::vaults::PutRefusal;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_keys::fp_text;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, FieldModel, Offered, RevealForm, RowModel, Shown, StepperModel, Style,
};
use faraday_port::Text;
use faraday_present::{ChoiceLine, FlowPress, Question, ShowFlow};
use faraday_strings::Strings;

use crate::state::To;
use crate::{Answer, App, Bip85, Press, Refusal, Step, Toast};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        if let Refusal::Stick(card) = self {
            return Line::Filled(Text::fill(
                s.stick_keys_keys_load,
                &[if *card {
                    s.medium_card_or_stick_inline
                } else {
                    s.medium_stick_inline
                }],
            ));
        }
        Line::Fixed(match self {
            Refusal::NoKey => s.bip85_which_key,
            Refusal::BadIndex => s.bip85_index_limits,
            Refusal::Practice => s.practice_refused,
            Refusal::NoVault => s.bip85_no_vault_is_open,
            Refusal::SelfTest => s.vault_load_after_selftest,
            Refusal::Stick(_) => return Line::Fixed(""),
        })
    }
}

impl Refused for Refusal {}

impl Worded for Toast {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Toast::NoVault => Line::Fixed(s.bip85_no_vault_is_open),
            Toast::Refused(why, name) => Line::Filled(match why {
                PutRefusal::Holds => {
                    let name = name.clone().unwrap_or_else(|| Text::of(s.vaults_vault));
                    Text::fill(s.vault_holds_key, &[&name])
                }
                PutRefusal::AsksFirst => {
                    let name = name.clone().unwrap_or_else(|| Text::of(s.vaults_vault));
                    Text::fill(s.vault_holds_share, &[&name])
                }
                PutRefusal::NoRoom => Text::of(s.vaults_slot_too_small),
                PutRefusal::Unwritable => Text::of(s.vaults_cannot_write),
                PutRefusal::Short(need) => faraday_present::memory_short(s, *need, None),
                PutRefusal::NoVault => Text::of(s.bip85_no_vault_is_open),
            }),
            Toast::Short(need, free) => {
                Line::Filled(faraday_present::memory_short(s, *need, *free))
            }
            Toast::NotAdded(why) => Line::Filled(match why {
                faraday_keys::Refusal::Duplicate(fp) => Text::fill(
                    s.wallet_is_already_loaded,
                    &[&Text::formatted(format_args!("{fp}"))],
                ),
                faraday_keys::Refusal::StickAttached(noun) => {
                    Text::fill(s.stick_keys_keys_load, &[*noun])
                }
                faraday_keys::Refusal::Words(t) => Text::fill(s.wallet_not_a_valid, &[t]),
                _ => Text::of(s.wallet_not_a_valid),
            }),
            Toast::InVault(app, key, index) => {
                let title = Bip85::title_of(*app, *key, *index);
                Line::Filled(Text::fill(s.bip85_is_in_the_vault, &[&title]))
            }
        }
    }
}

type Pressed = FlowPress<Step, Press>;

fn button<'s>(
    flow: &Bip85,
    view: &View<'_>,
    label: Shown<'s>,
    style: Style,
    press: Press,
    chosen: bool,
) -> ButtonModel<'s, Pressed> {
    let own = crate::Own::from(press.clone());
    let offered = match <Bip85 as StepFlow>::refuses(flow, &own, view) {
        None => Offered::Yes(FlowPress::Own(press)),
        Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
    };
    ButtonModel {
        label,
        style,
        offered,
        chosen,
        icon: None,
    }
}

impl Bip85 {
    /// "Save into" the open vault's name: its label, where it has one.
    fn save_label<'s>(&self, view: &View<'_>, s: &'static Strings) -> Shown<'s> {
        let name = crate::state::vault_label(view);
        match name {
            Some(name) => Shown::made(Text::fill(s.bip85_save_into, &[&name])),
            None => Shown::plain(s.bip85_save),
        }
    }

    /// What the application's length counts, the stepper's label; `None` where it takes none.
    fn length_label(&self, s: &'static Strings) -> Option<&'static str> {
        match self.app {
            App::Words => Some(s.bip85_words),
            App::Hex => Some(s.bip85_bytes),
            App::Base64 | App::Base85 => Some(s.bip85_characters),
            App::Wif | App::Xprv => None,
        }
    }

    fn key_card<'s>(&self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let rows = view
            .session
            .keys()
            .all()
            .map(|k| {
                let fp = k.fingerprint;
                let label = k.label.trim();
                RowModel {
                    headline: Shown::made(if label.is_empty() {
                        fp_text(fp)
                    } else {
                        Text::of(label)
                    }),
                    supporting: Shown::made(fp_text(fp)),
                    trailing: None,
                    offered: Offered::Yes(FlowPress::Own(Press::Pick(fp.0))),
                    chosen: self.key == Some(fp.0),
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        // Another key is added on Add a key's own page; the flow keeps its place for the way back.
        let add = button(
            self,
            view,
            Shown::plain(s.bip85_add_a_key),
            Style::Tonal,
            Press::AddKey,
            false,
        );
        vec![Block::Rows(rows), Block::Buttons(vec![add])]
    }

    fn app_card<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let apps = App::ALL
            .iter()
            .enumerate()
            .map(|(i, a)| ButtonModel {
                label: Shown::plain(Bip85::app_name(*a)),
                style: Style::Tonal,
                offered: Offered::Yes(FlowPress::Own(Press::App(i as u8))),
                chosen: *a == self.app,
                icon: None,
            })
            .collect();
        let mut blocks = vec![Block::Buttons(apps)];
        if let Some(label) = self.length_label(s) {
            let (lo, hi, _) = self.app.lengths();
            let _ = view;
            // A count between − and + (`docs/DESIGN.md` §4.2); a step past a bound is not offered.
            let step = |up: bool, at_bound: bool| {
                if at_bound {
                    Offered::No
                } else {
                    Offered::Yes(FlowPress::Own(Press::Length(up)))
                }
            };
            blocks.push(Block::Stepper(StepperModel {
                label: Shown::plain(label),
                value: self.length,
                minus: step(false, self.length <= lo),
                plus: step(true, self.length >= hi),
                tips: (s.tip_decrease, s.tip_increase),
            }));
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.bip85_index_range,
                &[&Text::num(lo as u64), &Text::num(hi as u64)],
            ))));
        }
        blocks
    }

    fn index_card<'s>(&'s self, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        vec![
            Block::Field(FieldModel {
                keys: faraday_organisms::KeyFn::root(),
                label: Some(Shown::plain(s.bip85_index)),
                text: Shown::made(self.index.clone()),
                focused: true,
                error: self
                    .index()
                    .is_none()
                    .then(|| Shown::plain(s.bip85_index_limits)),
                offered: Offered::No,
                edit: None,
            }),
            Block::Buttons(vec![
                ButtonModel {
                    label: Shown::plain("-"),
                    style: Style::Tonal,
                    offered: Offered::Yes(FlowPress::Own(Press::Index(false))),
                    chosen: false,
                    icon: None,
                },
                ButtonModel {
                    label: Shown::plain("+"),
                    style: Style::Tonal,
                    offered: Offered::Yes(FlowPress::Own(Press::Index(true))),
                    chosen: false,
                    icon: None,
                },
            ]),
            Block::Heading(Shown::plain(s.bip85_type_the_digits)),
        ]
    }

    fn value_card<'s>(&'s self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        // The value stands in its field with the eye at its end (FLOWS), through the reveal part.
        let eye = button(
            self,
            view,
            Shown::plain(s.bip85_show),
            Style::Tonal,
            Press::Show,
            false,
        );
        let value = faraday_present::reveal::block(
            &self.reveal,
            (),
            vec![(Shown::plain(Bip85::app_name(self.app)), self.child())],
            true,
            RevealForm::Masked {
                offered: eye.offered,
                show: Shown::plain(s.bip85_show),
                hide: Shown::plain(s.bip85_hide),
            },
        );
        let mut blocks = vec![
            Block::Fact {
                label: Shown::plain(s.bip85_path),
                value: Shown::made(self.path()),
                mono: true,
            },
            value,
        ];
        let mut buttons = Vec::new();
        // Loaded as a key: the card says so and offers what the key is for.
        if let Some(fp) = self.loaded {
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.bip85_key_added,
                &[&fp_text(faraday_bip::keys::Fingerprint(fp))],
            ))));
            buttons.push(button(
                self,
                view,
                Shown::plain(s.keygen_result_wallet),
                Style::Filled,
                Press::Wallet,
                false,
            ));
            buttons.push(button(
                self,
                view,
                Shown::plain(s.explore_explore),
                Style::Tonal,
                Press::Explore,
                false,
            ));
        }
        // Into the open vault: with none open, Save says why and the way to make or unlock one
        // stands beside it.
        buttons.push(button(
            self,
            view,
            self.save_label(view, s),
            Style::Filled,
            Press::Save,
            false,
        ));
        if view.vaults.current().is_none() {
            buttons.push(button(
                self,
                view,
                Shown::made(vault_way(view, s)),
                Style::Tonal,
                Press::Vault,
                false,
            ));
        }
        // Only child words load as a key, and only once.
        if self.app == App::Words && self.loaded.is_none() {
            buttons.push(button(
                self,
                view,
                Shown::plain(s.bip85_load_as_a_key),
                Style::Tonal,
                Press::Load,
                false,
            ));
        }
        buttons.push(button(
            self,
            view,
            Shown::plain(s.bip85_out_unprotected),
            Style::Text,
            Press::File,
            false,
        ));
        buttons.push(button(
            self,
            view,
            Shown::plain(s.bip85_another),
            Style::Tonal,
            Press::Another,
            false,
        ));
        blocks.push(Block::Buttons(buttons));
        blocks
    }
}

/// The way to a vault where none is open (`main`'s `vault_way`): unlock the one vault in Files,
/// by its name; with several, unlock one; with none, make one.
fn vault_way(view: &View<'_>, s: &'static Strings) -> Text {
    let mut files = view
        .session
        .inbox()
        .iter()
        .chain(view.session.outbox())
        .filter(|f| f.kind == faraday_kernel::session::FileKind::Vault);
    match (files.next(), files.next()) {
        (None, _) => Text::of(s.vaults_make_a_vault),
        (Some(one), None) => Text::fill(s.vaults_unlock, &[&one.name]),
        (Some(_), Some(_)) => Text::of(s.vaults_unlock_way),
    }
}

impl ShowFlow for Bip85 {
    type Press = Press;

    /// "Record it as a child seed?" (F166): child words wait on it before they go into the vault
    /// or load as a key; Don't record and Record stand alike.
    fn question(&self, _view: &View<'_>, show: &Show<'_>) -> Option<Question<Press>> {
        let s = show.strings();
        let to = self.asking?;
        let parent = self.key.map(|f| fp_text(faraday_bip::keys::Fingerprint(f)));
        let line = Text::fill(
            match to {
                To::Vault => s.bip85_record_vault,
                To::Load => s.bip85_record_load,
            },
            &[
                &Text::num(u64::from(self.index().unwrap_or(0))),
                &parent.unwrap_or_default(),
            ],
        );
        Some(Question {
            head: s.bip85_record_head,
            line,
            answers: vec![
                (s.bip85_record_no, Press::Record(false)),
                (s.bip85_record_yes, Press::Record(true)),
            ],
            close: Press::Unask,
        })
    }

    fn onward_label(&self, _at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        show.strings().bip85_continue
    }

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            Step::Key => s.bip85_key,
            Step::App => s.bip85_application,
            Step::Index => s.bip85_index,
            Step::Value => s.bip85_value,
        })
    }

    fn choice(&self, a: &Answer, _show: &Show<'_>) -> ChoiceLine {
        ChoiceLine::plain(match a {
            Answer::Key(fp) => Line::Filled(fp_text(faraday_bip::keys::Fingerprint(*fp))),
            Answer::App(app, _) => Line::Fixed(Bip85::app_name(*app)),
            Answer::Index(i) => Line::Filled(Text::of(&i.to_string())),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Key => self.key_card(view, s),
            Step::App => self.app_card(view, s),
            Step::Index => self.index_card(s),
            Step::Value => self.value_card(view, s),
        })
    }
}

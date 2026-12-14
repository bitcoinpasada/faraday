use faraday_bip::bip39::Language;
use faraday_bip::keys::Network;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_keys::KeyInfo;
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, ChoiceModel, FieldEdit, FieldModel, Look, Offered,
    OptionRow, QrModel, RevealForm, RowModel, Shown, StepperModel, Style,
};
use faraday_present::aids::Aids;
use faraday_present::{ChoiceLine, FlowPress, PickDecl, PickTake, ShowFlow};
use faraday_strings::Strings;
use faraday_text::{Text, text};

use crate::set::{self, SetAct};
use crate::state::Differs;
use crate::target::{NotOffered, Slip, What};
use crate::value::place_in;
use crate::{Answer, Convert, NoAezeed, NoVaultKey, Own, Press, Refusal, Said, Step, Target};

type Pressing = FlowPress<Step, Press>;

/// What a loaded key was loaded from, as far as its facts say.
fn source(s: &'static Strings, key: &KeyInfo) -> Text {
    if let Some(n) = key.word_count {
        return Text::fill(s.convert_from_words, &[&Text::num(u64::from(n))]);
    }
    if let Some(set) = &key.codex32 {
        return Text::fill(s.convert_from_codex32, &[&Text::num(set.length as u64)]);
    }
    Text::of(s.convert_from_seed)
}

/// A target's name, as this network writes it.
fn target_name(s: &'static Strings, t: Target, network: Network) -> &'static str {
    match t {
        Target::SeedHex => s.convert_seed,
        Target::Xprv if network != Network::Mainnet => s.convert_tprv,
        Target::Xprv => s.convert_xprv,
        Target::Words => s.convert_words,
        Target::SeedQr => s.convert_seedqr,
        Target::CompactSeedQr => s.convert_compact,
        Target::HexEntropy => s.convert_entropy,
        Target::WordNumbers => s.convert_numbers,
        Target::Starts => s.convert_starts,
        Target::SeedXor => s.convert_xor,
        Target::SlipOne => s.convert_slip39,
        Target::SlipSet => s.convert_slip39_set,
        Target::Codex32 => s.convert_codex32,
    }
}

/// The line under a target's name.
fn target_line(s: &'static Strings, t: Target) -> &'static str {
    match t {
        Target::SeedHex => s.convert_seed_line,
        Target::Xprv => s.convert_xprv_line,
        Target::Words => s.convert_words_line,
        Target::SeedQr => s.convert_seedqr_line,
        Target::CompactSeedQr => s.convert_compact_line,
        Target::HexEntropy => s.convert_entropy_line,
        Target::WordNumbers => s.convert_numbers_line,
        Target::Starts => s.convert_starts_line,
        Target::SeedXor => s.convert_xor_line,
        Target::SlipOne => s.convert_slip39_line,
        Target::SlipSet => s.convert_slip39_set_line,
        Target::Codex32 => s.convert_codex32_line,
    }
}

fn restores_in(s: &'static Strings, t: Target) -> &'static str {
    match t {
        Target::SeedHex => s.convert_seed_restores,
        Target::Xprv => s.convert_xprv_restores,
        Target::Words => s.convert_words_restores,
        Target::SeedQr => s.convert_seedqr_restores,
        Target::CompactSeedQr => s.convert_compact_restores,
        Target::HexEntropy => s.convert_entropy_restores,
        Target::WordNumbers => s.convert_numbers_restores,
        Target::Starts => s.convert_starts_restores,
        Target::SeedXor => s.convert_xor_restores,
        Target::SlipOne | Target::SlipSet => s.convert_slip39_restores,
        Target::Codex32 => s.convert_codex32_restores,
    }
}

/// What the value is called above it.
pub(crate) fn secret_name(s: &'static Strings, t: Target) -> &'static str {
    match t {
        Target::SeedHex => s.convert_secret_seed,
        Target::Xprv => s.convert_secret_xprv,
        Target::Words => s.convert_secret_words,
        Target::SeedQr | Target::CompactSeedQr => s.convert_secret_code,
        Target::HexEntropy => s.convert_secret_entropy,
        Target::WordNumbers => s.convert_secret_numbers,
        Target::Starts => s.convert_secret_starts,
        Target::SeedXor => s.convert_secret_xor,
        Target::SlipOne | Target::SlipSet => s.convert_secret_slip39,
        Target::Codex32 => s.convert_secret_codex32,
    }
}

/// A set action's name.
fn act_name(s: &'static Strings, act: SetAct) -> &'static str {
    match act {
        SetAct::Add => s.convert_set_add,
        SetAct::Replace => s.convert_set_replace,
        SetAct::Rotate => s.convert_set_rotate,
    }
}

/// The line under a set action's name.
fn act_line(s: &'static Strings, act: SetAct) -> &'static str {
    match act {
        SetAct::Add => s.convert_set_add_line,
        SetAct::Replace => s.convert_set_replace_line,
        SetAct::Rotate => s.convert_set_rotate_line,
    }
}

fn not_offered(s: &'static Strings, n: NotOffered) -> (&'static str, &'static str) {
    match n {
        NotOffered::Slip39Of64 => (s.convert_no_slip39_64, s.convert_no_slip39_64_line),
        NotOffered::NoWords => (s.convert_no_words, s.convert_no_words_line),
        NotOffered::NoShares => (s.convert_no_shares, s.convert_no_shares_line),
        NotOffered::NoList => (s.convert_no_list, s.convert_no_list_line),
        NotOffered::NoShamir39 => (s.convert_no_shamir39, s.convert_no_shamir39_line),
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NoKey | Refusal::NoTarget => Line::Fixed(s.convert_not_chosen),
            Refusal::NotOffered => Line::Fixed(s.flow_refused_not_offered),
            Refusal::Waiting => Line::Fixed(s.flow_refused_running),
            Refusal::Practice => Line::Fixed(s.practice_refused),
            Refusal::Needed => Line::Fixed(s.convert_codex32_k_bounds),
            Refusal::Made => Line::Fixed(s.convert_codex32_n_bounds),
            Refusal::Alone => Line::Fixed(s.convert_codex32_n_alone),
            Refusal::Stick => {
                Line::Filled(Text::fill(s.stick_keys_keys_load, &[s.medium_stick_inline]))
            }
        }
    }
}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::NoRandomness => Line::Fixed(show.strings().no_randomness),
            Said::Aezeed(NoAezeed::Count(n)) => Line::Filled(Text::fill(
                show.strings().lightning_an_aezeed,
                &[&Text::num(*n as u64)],
            )),
            Said::Aezeed(NoAezeed::NotInList(k)) => Line::Filled(Text::fill(
                show.strings().lightning_word_not_in_list,
                &[&Text::num(*k as u64)],
            )),
            // The keys' own words, filled already.
            Said::Aezeed(NoAezeed::Refused(why)) => Line::Filled(Text::of(why.as_str())),
            Said::Share(why) => {
                Line::Filled(Text::fill(show.strings().convert_set_not_added, &[why]))
            }
            Said::VaultKeyLoaded { fingerprint, vault } => Line::Filled(Text::fill(
                show.strings().vaults_loaded_note,
                &[&Text::formatted(format_args!("{fingerprint}")), vault],
            )),
            Said::VaultKey(why) => Line::Filled(vault_key_words(show.strings(), why)),
        }
    }
}

/// What a vault key not loaded says, in the words the vault's own Load uses.
fn vault_key_words(s: &'static Strings, why: &NoVaultKey) -> Text {
    match why {
        NoVaultKey::Stick(noun) => Text::fill(s.stick_keys_keys_load, &[noun]),
        NoVaultKey::SelfTest => Text::of(s.vault_load_after_selftest),
        NoVaultKey::Gone => Text::of(s.convert_vault_key_gone),
        NoVaultKey::Network(offered, loaded) => Text::fill(
            s.wallet_is_not_the_network,
            &[
                faraday_strings::network_name(*offered),
                faraday_strings::network_name(*loaded),
            ],
        ),
        NoVaultKey::NotAllowed(t) => Text::fill(s.wallet_is_not_a_key, &[t]),
        NoVaultKey::Words(t) => Text::fill(s.wallet_not_a_valid, &[t]),
        NoVaultKey::Other => Text::of(s.convert_vault_key_not_loaded),
    }
}

impl Refused for Refusal {}

impl Convert {
    /// A press as the card offers it: refused where the one gate refuses it.
    fn offered(&self, view: &View<'_>, press: Press) -> Offered<Pressing> {
        match StepFlow::refuses(self, &Own::from(press.clone()), view) {
            None => Offered::Yes(FlowPress::Own(press)),
            Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
        }
    }

    /// The value through the reveal part: its rows masked until the device check answered
    /// Show's own ask, then the Show (or Hide) button.
    fn value_block<'s>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
        rows: Vec<(Shown<'s>, Option<&'s str>)>,
    ) -> Block<'s, Pressing> {
        faraday_present::reveal::block(&self.reveal, (), rows, true, self.reveal_form(view, s))
    }

    /// The value's Show and Hide.
    fn reveal_form<'s>(&self, view: &View<'_>, s: &'static Strings) -> RevealForm<'s, Pressing> {
        RevealForm::Button {
            offered: self.offered(view, Press::Show),
            show: Shown::plain(s.tip_show),
            hide: Shown::plain(s.tip_hide),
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

    /// A count with its two steps; `plus` is not offered where the draw cannot pay for it.
    fn stepper<'s>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
        label: Shown<'s>,
        value: usize,
        (minus, plus): (Press, Press),
        fits: bool,
    ) -> Vec<Block<'s, Pressing>> {
        vec![Block::Stepper(StepperModel {
            label,
            value,
            minus: self.offered(view, minus),
            plus: if fits {
                self.offered(view, plus)
            } else {
                Offered::No
            },
            tips: (s.tip_decrease, s.tip_increase),
        })]
    }

    /// The Standard fact of a result: the target's, with what the settings made it.
    fn standard(&self, s: &'static Strings, target: Target, seed_len: Option<usize>) -> Text {
        match target {
            Target::SeedXor => {
                Text::fill(s.convert_xor_standard, &[&Text::num(u64::from(self.parts))])
            }
            Target::Codex32 if self.settings && self.k > 0 => Text::fill(
                s.convert_codex32_set,
                &[&Text::num(u64::from(self.k)), &Text::num(u64::from(self.n))],
            ),
            Target::Codex32 => Text::of(s.convert_codex32_secret),
            Target::SlipSet => self.slip_standard(s),
            Target::SlipOne => Text::fill(
                s.convert_slip39_standard,
                &[if seed_len == Some(16) { "20" } else { "33" }],
            ),
            _ => Text::of(target_line(s, target)),
        }
    }

    /// The Standard fact of a SLIP-39 set of the shape in the settings.
    fn slip_standard(&self, s: &'static Strings) -> Text {
        if self.slip.len() > 1 {
            let mut shapes = Text::new();
            for (at, &(k, n)) in self.slip.iter().enumerate() {
                if at > 0 {
                    shapes.push_str(s.convert_slip39_shape_sep);
                    shapes.push(' ');
                }
                shapes.push_str(&Text::fill(
                    s.convert_slip39_shape,
                    &[&Text::num(u64::from(k)), &Text::num(u64::from(n))],
                ));
            }
            return Text::fill(
                s.convert_slip39_groups_standard,
                &[
                    &Text::num(u64::from(self.slip_t)),
                    &Text::num(self.slip.len() as u64),
                    &shapes,
                ],
            );
        }
        let (k, n) = self.slip.first().copied().unwrap_or((2, 3));
        Text::fill(
            s.convert_slip39_set_standard,
            &[&Text::num(u64::from(k)), &Text::num(u64::from(n))],
        )
    }

    /// The From card: the keys of the open vaults the session does not hold (pressed, they load),
    /// the set's groups, the ways in and the entry opened. The keys the session holds, the
    /// aezeed and the SLIP-39 set held apart are the step's pick (`ShowFlow::pick`).
    fn keys_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let keys = view.session.keys();
        let mut blocks = Vec::new();
        let rows: Vec<_> = self
            .vault_keys
            .iter()
            .filter(|row| keys.position_of(row.fingerprint.0).is_none())
            .map(|row| OptionRow {
                name: Shown::made(row.line.clone()),
                line: Shown::made(Text::fill(s.convert_from_vault, &[&row.vault_name])),
                on: false,
                press: FlowPress::Own(Press::VaultKey(row.fingerprint)),
                tip: None,
            })
            .collect();
        if !rows.is_empty() {
            blocks.push(Block::Choose(ChoiceModel {
                rows,
                more: None,
                enabled: !self.draw.live(),
            }));
        }
        if self.set.is_some() {
            blocks.extend(self.set_groups(view, s));
        }
        // The ways in of Convert's From: Add a key, and under Other forms a SLIP-39 set and an
        // aezeed, each opening its entry card below.
        blocks.push(Block::Part(Organism::WaysIn(faraday_present::ways_model(
            &faraday_present::Ways {
                opening: faraday_ways_in::Opening::ConvertFrom,
                to: |p| FlowPress::Own(Press::Ways(p)),
                drawn: |_| true,
                chosen: None,
                open: self.other_forms,
                look: Look::Tonal,
            },
        ))));
        match self.entry {
            Some(crate::Entry::Aezeed) => blocks.extend(self.aezeed_card(view, s)),
            Some(crate::Entry::Set) => blocks.extend(self.share_card(view, s)),
            None => {}
        }
        blocks
    }

    /// The aezeed's entry: its words, its passphrase through the pass field, and Read it.
    fn aezeed_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let r = self.words.read(0);
        let e = r.window_edit();
        let typed = self.words.secret().as_str().split_whitespace().count();
        let mut blocks = vec![
            Block::Field(FieldModel {
                keys: faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
                    FlowPress::Own(Press::WordsKey(t))
                })
                .placed(words_placed),
                label: Some(Shown::plain(s.convert_lnd_aezeed)),
                text: Shown::made(Text::of(r.window())),
                focused: !self.pass_focus,
                error: None,
                offered: self.offered(view, Press::Words(faraday_text_field::Press::Field)),
                edit: Some(FieldEdit {
                    first: r.first(),
                    caret: e.caret,
                    anchor: e.anchor,
                }),
            }),
            Block::Heading(Shown::made(Text::fill(
                s.lightning_an_aezeed,
                &[&Text::num(typed as u64)],
            ))),
        ];
        let mut pass = faraday_present::pass_model_keyed(
            self.pass.read(faraday_pass_field::Which::First, true, view),
            |p| FlowPress::Own(Press::Pass(p)),
            faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
                FlowPress::Own(Press::PassKey(t))
            }),
        );
        pass.focused &= self.pass_focus;
        blocks.push(Block::Pass(pass));
        blocks.push(Block::Buttons(vec![self.button(
            view,
            Shown::plain(s.lightning_read_button),
            Style::Filled,
            Press::Read,
        )]));
        blocks
    }

    /// The SLIP-39 set's entry: one share typed, Tab completing its words, and Use this share.
    fn share_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let r = self.share.read(0);
        let e = r.window_edit();
        // Tab is the box's own while the last word typed can become one word only.
        let tab = faraday_word_grid::slip39_completion(self.share.secret().as_str()).is_some();
        vec![
            Block::Field(FieldModel {
                keys: faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
                    FlowPress::Own(Press::ShareKey(t))
                })
                .tab(tab)
                .placed(share_placed),
                label: Some(Shown::plain(s.convert_set_field)),
                text: Shown::made(Text::of(r.window())),
                focused: true,
                error: None,
                offered: self.offered(view, Press::Share(faraday_text_field::Press::Field)),
                edit: Some(FieldEdit {
                    first: r.first(),
                    caret: e.caret,
                    anchor: e.anchor,
                }),
            }),
            Block::Buttons(vec![self.button(
                view,
                Shown::plain(s.convert_set_hold),
                Style::Filled,
                Press::UseShare,
            )]),
        ]
    }

    /// The groups of the set held, as far as they are typed, and the way to type it again.
    fn set_groups<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let Some(f) = view.session.keys().slip39_set_facts() else {
            return blocks;
        };
        for g in &f.groups {
            let typed = if g.members.is_empty() {
                Text::of(s.convert_set_none)
            } else {
                let mut joined = Text::new();
                for (at, m) in g.members.iter().enumerate() {
                    if at > 0 {
                        joined.push_str(", ");
                    }
                    joined.push_str(&Text::num(u64::from(*m) + 1));
                }
                joined
            };
            let state = if g.quorum {
                s.convert_set_enough
            } else {
                s.convert_set_not_enough
            };
            blocks.push(Block::Fact {
                label: Shown::made(Text::fill(
                    s.convert_set_group,
                    &[&Text::num(u64::from(g.index) + 1)],
                )),
                value: Shown::made(Text::fill(
                    s.convert_set_group_value,
                    &[&Text::num(u64::from(g.threshold)), &typed, &Text::of(state)],
                )),
                mono: false,
            });
        }
        blocks.push(Block::Buttons(vec![self.button(
            view,
            Shown::plain(s.convert_set_again),
            Style::Text,
            Press::SetAgain,
        )]));
        blocks
    }

    /// To for a set held: its three actions, each not offered with what it still needs.
    fn set_to_card<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let Some(f) = view.session.keys().slip39_set_facts() else {
            return Vec::new();
        };
        let rows = [SetAct::Add, SetAct::Replace, SetAct::Rotate]
            .into_iter()
            .map(|act| {
                let (line, offered) = match set::offered(f, act) {
                    Ok(()) => (
                        Shown::plain(act_line(s, act)),
                        self.offered(view, Press::SetAct(act)),
                    ),
                    Err(n) => {
                        let said = if act == SetAct::Rotate {
                            s.convert_set_needs_groups
                        } else {
                            s.convert_set_needs_shares
                        };
                        (
                            Shown::made(Text::fill(said, &[&Text::num(u64::from(n))])),
                            Offered::No,
                        )
                    }
                };
                RowModel {
                    headline: Shown::plain(act_name(s, act)),
                    supporting: line,
                    trailing: None,
                    offered,
                    chosen: self.set.as_ref().and_then(|x| x.act) == Some(act),
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        vec![Block::Rows(rows)]
    }

    /// Settings for a set's action: the share to make, or what Rotate does with the old set.
    fn set_settings_card<'s>(
        &'s self,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let (Some(f), Some(x)) = (view.session.keys().slip39_set_facts(), self.set.as_ref()) else {
            return blocks;
        };
        if x.act == Some(SetAct::Rotate) {
            for g in 0..f.group_count {
                blocks.extend(self.stepper(
                    view,
                    s,
                    Shown::made(Text::fill(
                        s.convert_set_lost,
                        &[&Text::num(u64::from(g) + 1)],
                    )),
                    usize::from(x.lost.get(usize::from(g)).copied().unwrap_or(0)),
                    (Press::Lost(g, -1), Press::Lost(g, 1)),
                    true,
                ));
            }
            let count = faraday_keys::slip39_set::rotate_count(
                f.group_threshold,
                &set::rotate_groups(f, &x.lost),
            );
            if count.may_be_in_other_hands {
                blocks.push(Block::Heading(Shown::plain(s.convert_set_other_hands)));
            } else {
                let mut buttons = Vec::new();
                for g in &f.groups {
                    for &m in &g.members {
                        let mut b = self.button(
                            view,
                            Shown::made(Text::fill(
                                s.convert_set_destroyed,
                                &[
                                    &Text::num(u64::from(g.index) + 1),
                                    &Text::num(u64::from(m) + 1),
                                ],
                            )),
                            Style::Tonal,
                            Press::Destroy(g.index, m),
                        );
                        b.chosen = x.destroyed.contains(&(g.index, m));
                        buttons.push(b);
                    }
                }
                let mut others = self.button(
                    view,
                    Shown::plain(s.convert_set_destroyed_others),
                    Style::Tonal,
                    Press::DestroyOthers,
                );
                others.chosen = x.others;
                buttons.push(others);
                blocks.push(Block::Buttons(buttons));
                if set::all_destroyed(f, x) {
                    blocks.extend(self.slip_steppers(view, s));
                    blocks.push(Block::Fact {
                        label: Shown::plain(s.convert_fresh),
                        value: Shown::plain(s.convert_fresh_value),
                        mono: false,
                    });
                }
            }
        } else {
            if set::quorum_groups(f).len() > 1 {
                blocks.extend(self.stepper(
                    view,
                    s,
                    Shown::plain(s.convert_set_group_step),
                    usize::from(x.group) + 1,
                    (Press::SetGroup(-1), Press::SetGroup(1)),
                    true,
                ));
            }
            blocks.extend(self.stepper(
                view,
                s,
                Shown::plain(s.convert_set_member),
                usize::from(x.member) + 1,
                (Press::SetMember(-1), Press::SetMember(1)),
                true,
            ));
            if x.act == Some(SetAct::Add) {
                blocks.push(Block::Heading(Shown::plain(s.convert_set_add_note)));
            }
        }
        blocks
    }

    /// Result for a share or a set made, or the line that says why not.
    fn set_value_blocks<'s>(
        &'s self,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        let (Some(f), Some(x)) = (view.session.keys().slip39_set_facts(), self.set.as_ref()) else {
            return Vec::new();
        };
        if let Some(line) = &x.refused {
            return vec![Block::Refused(Shown::made(line.duplicate()))];
        }
        let mut blocks = Vec::new();
        blocks.extend(self.found_line(s));
        blocks.push(self.value_block(
            view,
            s,
            vec![(Shown::plain(s.convert_secret_slip39), self.shown())],
        ));
        if let Some((at, n)) = self.part_of() {
            let mut parts = Vec::new();
            if at > 0 {
                parts.push(self.button(
                    view,
                    Shown::plain(s.convert_previous_share),
                    Style::Tonal,
                    Press::Part(-1),
                ));
            }
            if at + 1 < n {
                parts.push(self.button(
                    view,
                    Shown::plain(s.convert_next_share),
                    Style::Tonal,
                    Press::Part(1),
                ));
            }
            blocks.push(Block::Buttons(parts));
        }
        let fact = |label: &'static str, value: Text| Block::Fact {
            label: Shown::plain(label),
            value: Shown::made(value),
            mono: false,
        };
        let standard = match x.act {
            Some(SetAct::Rotate) => self.slip_standard(s),
            _ => Text::fill(
                s.convert_set_share_standard,
                &[
                    &Text::num(u64::from(x.group) + 1),
                    &Text::num(u64::from(x.member) + 1),
                    &text!("{:04x}", f.identifier),
                ],
            ),
        };
        blocks.push(fact(s.convert_standard, standard));
        blocks.push(fact(
            s.convert_restores_in,
            Text::of(s.convert_slip39_restores),
        ));
        blocks.push(fact(
            s.convert_passphrase,
            Text::of(s.convert_set_passphrase),
        ));
        if x.act == Some(SetAct::Rotate) {
            blocks.push(fact(s.convert_set_old, Text::of(s.convert_set_old_value)));
        }
        blocks.extend(self.check_blocks(view, s));
        let mut actions = Vec::new();
        if self.checkable {
            actions.push(self.button(
                view,
                Shown::plain(s.convert_check),
                Style::Tonal,
                Press::Check,
            ));
        }
        actions.push(self.button(
            view,
            Shown::plain(self.save_label(s)),
            Style::Filled,
            Press::Save,
        ));
        blocks.push(Block::Buttons(actions));
        blocks
    }

    fn to_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        if self.set.is_some() {
            return self.set_to_card(view, s);
        }
        let keys = view.session.keys();
        let Some((_, info)) = self.source(keys) else {
            return Vec::new();
        };
        let network = keys.network();
        let rows = crate::target::rows(info)
            .map(|what| match what {
                What::Target(t) => RowModel {
                    headline: Shown::plain(target_name(s, t, network)),
                    supporting: Shown::plain(target_line(s, t)),
                    trailing: None,
                    offered: self.offered(view, Press::To(t.place())),
                    chosen: self.target == Some(t),
                    whole: false,
                    chevron: false,
                },
                What::Not(n) => {
                    let (name, line) = not_offered(s, n);
                    RowModel {
                        headline: Shown::plain(name),
                        supporting: Shown::plain(line),
                        trailing: None,
                        offered: Offered::No,
                        chosen: false,
                        whole: false,
                        chevron: false,
                    }
                }
            })
            .collect();
        vec![Block::Rows(rows)]
    }

    fn settings_card<'s>(
        &'s self,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        if self.set.is_some() {
            return self.set_settings_card(view, s);
        }
        let mut blocks = Vec::new();
        let draws = match self.target {
            Some(Target::SeedXor) => {
                blocks.extend(self.stepper(
                    view,
                    s,
                    Shown::plain(s.convert_parts),
                    usize::from(self.parts),
                    (Press::Parts(-1), Press::Parts(1)),
                    true,
                ));
                true
            }
            Some(Target::SlipSet) => {
                blocks.extend(self.slip_steppers(view, s));
                true
            }
            // Both steppers are drawn whatever their values: a step past BIP-93's shapes is
            // pressed and refused with why (`Refusal::Needed`, `Made`, `Alone`).
            Some(Target::Codex32) => {
                blocks.extend(self.stepper(
                    view,
                    s,
                    Shown::plain(s.convert_codex32_k),
                    usize::from(self.k),
                    (Press::K(-1), Press::K(1)),
                    true,
                ));
                blocks.extend(self.stepper(
                    view,
                    s,
                    Shown::plain(s.convert_codex32_n),
                    usize::from(self.n),
                    (Press::N(-1), Press::N(1)),
                    true,
                ));
                self.k > 0
            }
            Some(_) | None => false,
        };
        if draws {
            blocks.push(Block::Fact {
                label: Shown::plain(s.convert_fresh),
                value: Shown::plain(s.convert_fresh_value),
                mono: false,
            });
        }
        blocks
    }

    fn slip_steppers<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let one = self.slip.len() == 1;
        let fits = |by: Slip| self.slip_offered(view, by);
        blocks.extend(self.stepper(
            view,
            s,
            Shown::plain(s.convert_slip39_groups),
            self.slip.len(),
            (Press::Slip(Slip::Groups(-1)), Press::Slip(Slip::Groups(1))),
            fits(Slip::Groups(1)),
        ));
        if !one {
            blocks.extend(self.stepper(
                view,
                s,
                Shown::plain(s.convert_slip39_groups_needed),
                usize::from(self.slip_t),
                (Press::Slip(Slip::GroupK(-1)), Press::Slip(Slip::GroupK(1))),
                fits(Slip::GroupK(1)),
            ));
        }
        for (g, &(k, n)) in self.slip.iter().enumerate() {
            let g8 = g as u8;
            let num = Text::num(g as u64 + 1);
            let (needed, made) = if one {
                (
                    Text::of(s.convert_slip39_needed),
                    Text::of(s.convert_slip39_made),
                )
            } else {
                (
                    Text::fill(s.convert_slip39_group_needed, &[&num]),
                    Text::fill(s.convert_slip39_group_made, &[&num]),
                )
            };
            if n > 1 {
                blocks.extend(self.stepper(
                    view,
                    s,
                    Shown::made(needed),
                    usize::from(k),
                    (Press::Slip(Slip::K(g8, -1)), Press::Slip(Slip::K(g8, 1))),
                    fits(Slip::K(g8, 1)),
                ));
            }
            blocks.extend(self.stepper(
                view,
                s,
                Shown::made(made),
                usize::from(n),
                (Press::Slip(Slip::N(g8, -1)), Press::Slip(Slip::N(g8, 1))),
                fits(Slip::N(g8, 1)),
            ));
        }
        blocks
    }

    /// How the last comparison went, at the top of the card.
    fn found_line<'s>(&self, s: &'static Strings) -> Option<Block<'s, Pressing>> {
        let line = match self.found? {
            true => {
                let groups = self.groups_made();
                match self.found_part {
                    Some(n) if groups.len() > 1 => {
                        let (g, m) = place_in(&groups, n - 1);
                        Text::fill(
                            s.convert_copy_matches_group_share,
                            &[&Text::num(g as u64), &Text::num(m as u64)],
                        )
                    }
                    Some(n) => Text::fill(s.convert_copy_matches_part, &[&Text::num(n as u64)]),
                    None => Text::of(s.convert_copy_matches),
                }
            }
            false => match self.found_scan {
                Some(Differs::Word(k)) => {
                    Text::fill(s.copy_check_word_differs, &[&Text::num(k as u64)])
                }
                Some(Differs::AnotherSeed) => Text::of(s.read_another_seed),
                None => Text::of(s.convert_copy_differs),
            },
        };
        let text = Shown::made(line);
        Some(if self.found == Some(true) {
            Block::Good(CautionModel {
                text,
                size: CautionSize::Body,
            })
        } else {
            Block::Lost(CautionModel {
                text,
                size: CautionSize::Body,
            })
        })
    }

    /// Check my copy while it is open: the copy typed back as dots with its count.
    fn check_blocks<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let Some(typed) = self.typed() else {
            return Vec::new();
        };
        let n = typed.chars().count();
        vec![
            Block::Field(FieldModel {
                keys: faraday_organisms::KeyFn::root(faraday_organisms::Typing::Private),
                label: Some(Shown::made(Text::fill(
                    s.convert_your_copy,
                    &[&Text::num(n as u64)],
                ))),
                text: Shown::made(Text::of(&"\u{2022}".repeat(n))), // public text: bullets, as many as the typed length
                focused: true,
                error: None,
                offered: Offered::No,
                edit: None,
            }),
            Block::Buttons(vec![
                self.button(
                    view,
                    Shown::plain(s.convert_compare),
                    Style::Tonal,
                    Press::Compare,
                ),
                self.button(
                    view,
                    Shown::plain(s.convert_clear),
                    Style::Text,
                    Press::CheckClear,
                ),
            ]),
        ]
    }

    fn result_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        match self.failed {
            Some(crate::Failed::NotSameWallet) => {
                blocks.push(Block::Refused(Shown::plain(s.convert_not_same_wallet)))
            }
            Some(crate::Failed::NotGiven) => {
                blocks.push(Block::Refused(Shown::plain(s.convert_not_given)))
            }
            None if self.set.is_some() => blocks.extend(self.set_value_blocks(view, s)),
            None => blocks.extend(self.value_blocks(view, s)),
        }
        blocks.push(Block::Buttons(vec![self.button(
            view,
            Shown::plain(s.convert_another),
            Style::Tonal,
            Press::Another,
        )]));
        blocks
    }

    fn value_blocks<'s>(
        &'s self,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        let Some(target) = self.target else {
            return Vec::new();
        };
        let keys = view.session.keys();
        let Some((_, info)) = self.source(keys) else {
            return Vec::new();
        };
        let mut blocks = Vec::new();
        blocks.extend(self.found_line(s));
        // A code open is the reveal's own, as a text is its row.
        let name = Shown::plain(secret_name(s, target));
        blocks.push(match self.code() {
            Some((code, _)) => faraday_present::reveal::code_block(
                &self.reveal,
                (),
                name.clone(),
                Some(QrModel {
                    code,
                    caption: name,
                }),
                self.reveal_form(view, s),
            ),
            None => self.value_block(view, s, vec![(name, self.shown())]),
        });
        if let Some((at, n)) = self.part_of() {
            let mut parts = Vec::new();
            if at > 0 {
                parts.push(self.button(
                    view,
                    Shown::plain(s.convert_previous_share),
                    Style::Tonal,
                    Press::Part(-1),
                ));
            }
            if at + 1 < n {
                parts.push(self.button(
                    view,
                    Shown::plain(s.convert_next_share),
                    Style::Tonal,
                    Press::Part(1),
                ));
            }
            blocks.push(Block::Buttons(parts));
        }
        let fact = |label: &'static str, value: Text| Block::Fact {
            label: Shown::plain(label),
            value: Shown::made(value),
            mono: false,
        };
        blocks.push(fact(
            s.convert_standard,
            self.standard(s, target, info.seed_len),
        ));
        blocks.push(fact(
            s.convert_restores_in,
            Text::of(restores_in(s, target)),
        ));
        // No key was loaded for an aezeed, so there is no source to be the same as.
        blocks.push(fact(
            s.convert_fingerprint,
            if self.aezeed {
                faraday_organisms::fp_text(info.fingerprint.0)
            } else {
                Text::fill(
                    s.convert_same_as_source,
                    &[&faraday_organisms::fp_text(info.fingerprint.0)],
                )
            },
        ));
        if target.lacks_list() && info.language != Language::English {
            blocks.push(fact(s.convert_word_list, Text::of(info.language.name())));
        }
        let paths = if self.aezeed {
            let coin = Text::of(if view.session.keys().network() == Network::Mainnet {
                "0"
            } else {
                "1"
            });
            Text::fill(s.convert_aezeed_paths, &[&coin, &coin, &coin])
        } else if self.paths.is_empty() {
            Text::of(s.convert_no_wallet)
        } else {
            let mut joined = Text::new();
            for (at, (name, path)) in self.paths.iter().enumerate() {
                if at > 0 {
                    joined.push_str("; ");
                }
                joined.push_str(&Text::fill(s.convert_wallet_path, &[name, path]));
            }
            joined
        };
        blocks.push(fact(s.convert_paths, paths));
        if let Some((y, m, d)) = view
            .session
            .keys()
            .aezeed_birthday()
            .filter(|_| self.aezeed)
        {
            blocks.push(fact(
                s.convert_birthday,
                Text::formatted(format_args!("{y}-{m:02}-{d:02}")),
            ));
            blocks.push(fact(s.convert_channels, Text::of(s.convert_aezeed_onchain)));
        }
        if info.has_passphrase {
            blocks.push(fact(
                s.convert_passphrase,
                Text::of(if target.keeps_passphrase_apart() {
                    s.convert_keeps_passphrase
                } else {
                    s.convert_holds_passphrase
                }),
            ));
        }
        blocks.extend(self.check_blocks(view, s));
        let mut actions = Vec::new();
        if self.checkable {
            actions.push(self.button(
                view,
                Shown::plain(s.convert_check),
                Style::Tonal,
                Press::Check,
            ));
        }
        actions.push(self.button(
            view,
            Shown::plain(self.save_label(s)),
            Style::Filled,
            Press::Save,
        ));
        blocks.push(Block::Buttons(actions));
        blocks
    }
}

impl ShowFlow for Convert {
    type Press = Press;

    /// Practice's aids, handed to the host strip and never drawn in a card: **Use a sample** and
    /// **Use faraday** on the aezeed's card, **Fill words** in Check my copy.
    fn aids<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Pressing> {
        let s = show.strings();
        let mut aids = Aids::new(view);
        if self.sample_offered(view) {
            aids.offer(
                Shown::plain(s.use_a_sample),
                Shown::plain(s.samples_aid_short),
                Offered::Yes(FlowPress::Own(Press::Sample)),
            );
        }
        if self.at == Step::From && self.entry == Some(crate::Entry::Aezeed) {
            aids.pass_chip(
                &self.pass.read(faraday_pass_field::Which::First, true, view),
                Offered::Yes(FlowPress::Own(Press::UseFaraday)),
                show,
            );
        }
        if self.at == Step::Result && self.fill_offered(view) {
            aids.offer(
                Shown::plain(s.fill_words),
                Shown::plain(s.fill_words),
                Offered::Yes(FlowPress::Own(Press::FillWords)),
            );
        }
        aids
    }

    /// The From step's pick: each held key with where it was loaded from, then what the flow
    /// holds apart from the keys (04 §12.6.10): the LND aezeed the session holds for it and the
    /// SLIP-39 set once an action is offered, each a row that opens To.
    fn pick<'s>(
        &'s self,
        at: Step,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, Press>> {
        if at != Step::From {
            return None;
        }
        let s = show.strings();
        let keys = view.session.keys();
        let (aezeed, chosen) = (self.aezeed, self.key);
        let mut decl = PickDecl::new("").keys(move |_, k| {
            let line = keys
                .position_of(k.fingerprint.0)
                .and_then(|i| keys.info(i))
                .map(|info| source(s, info));
            let take = PickTake::of(
                !aezeed && chosen == Some(k.fingerprint),
                Press::Key(k.fingerprint),
            );
            [match line {
                Some(line) => take.line(line),
                None => take,
            }]
        });
        if let Some((_, info)) = self.source(keys).filter(|_| self.aezeed) {
            decl = decl.apart(
                Text::formatted(format_args!(
                    "{} \u{b7} {}",
                    faraday_organisms::fp_text(info.fingerprint.0).as_str(),
                    s.convert_lnd_aezeed
                )),
                Text::of(s.convert_from_aezeed),
                PickTake::of(true, Press::Held),
            );
        }
        if let Some(f) = self
            .set
            .as_ref()
            .filter(|_| self.done[Step::From.index()])
            .and_then(|_| keys.slip39_set_facts())
        {
            decl = decl.apart(
                Text::fill(s.convert_set_summary, &[&text!("{:04x}", f.identifier)]),
                Text::fill(
                    s.convert_set_id_value,
                    &[
                        &text!("{:04x}", f.identifier),
                        &Text::num(u64::from(f.group_threshold)),
                        &Text::num(u64::from(f.group_count)),
                    ],
                ),
                PickTake::of(true, Press::Held),
            );
        }
        Some(decl)
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Settings => s.convert_make,
            Step::Result => s.convert_done,
            Step::From | Step::To => s.flow_continue,
        }
    }

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            Step::From => s.convert_from_title,
            Step::To => s.convert_to_title,
            Step::Settings => s.convert_settings_title,
            Step::Result => s.convert_result_title,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Key(fp) => Line::Filled(faraday_organisms::fp_text(fp.0)),
            Answer::Set(id) => {
                Line::Filled(Text::fill(s.convert_set_summary, &[&text!("{id:04x}")]))
            }
            Answer::Act(act) => Line::Fixed(act_name(s, *act)),
            Answer::Target(t) => {
                let network = if self.test_net {
                    Network::Testnet
                } else {
                    Network::Mainnet
                };
                Line::Fixed(target_name(s, *t, network))
            }
            Answer::Settings => match self.target {
                Some(t) => Line::Filled(self.standard(s, t, None)),
                None => Line::Fixed(s.convert_settings_title),
            },
            Answer::Made => Line::Fixed(s.convert_result_title),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::From => self.keys_card(view, s),
            Step::To => self.to_card(view, s),
            Step::Settings => self.settings_card(view, s),
            Step::Result => self.result_card(view, s),
        })
    }
}

/// The press that puts the aezeed words' caret where a press on them landed.
fn words_placed(p: faraday_organisms::Place) -> Pressing {
    FlowPress::Own(Press::Words(faraday_text_field::Press::placed(
        p.to, p.double, p.drag,
    )))
}

/// The press that puts the share's caret where a press on it landed.
fn share_placed(p: faraday_organisms::Place) -> Pressing {
    FlowPress::Own(Press::Share(faraday_text_field::Press::placed(
        p.to, p.double, p.drag,
    )))
}

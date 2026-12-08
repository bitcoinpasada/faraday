//! Make a new wallet's screens: the Kind, Quorum, Backup form, Keys and Check cards
//! (`main`'s `screens/create.rs` and `create_making.rs`). Drawing reads the flow and works
//! nothing out; every press goes through the flow's own gate.

use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_key_making::Press as Making;
use faraday_organisms::content::{Block, Content, InfoTip};
use faraday_organisms::{
    AddressModel, ButtonModel, ChoiceModel, HoldModel, HoldTone, Offered, OptionRow, OptionTip,
    RevealForm, SegmentedRowModel, Segments, Shown, StepperModel, Style,
};
use faraday_port::values::Anchor;
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::draft::{Paths, Source};
use crate::kind::{NewKind, backup_forms};
use crate::ways::{Offer, SlotWay};
use crate::{Answer, CosignerRefusal, MakeWallet, Own, Press, Refusal, Step};
use faraday_forms::Form;

type Pressing = FlowPress<Step, Press>;

/// The hold on the sheet that shows a wallet of several keys (F254).
const CONFIRM_HOLD: Anchor = Anchor {
    scope: "create.Hold",
    n: 0,
};

fn num(n: usize) -> Text {
    Text::formatted(format_args!("{n}"))
}

fn cosigner_words(why: &CosignerRefusal, s: &'static Strings) -> Text {
    match why {
        CosignerRefusal::NoKey => Text::fill(s.create_scan_no_key, &[s.create_key]),
        CosignerRefusal::OriginMissing => Text::of(s.create_scan_no_origin),
        CosignerRefusal::OtherPath { path } => {
            Text::fill(s.create_scan_not_for, &[path, s.create_key])
        }
        CosignerRefusal::OtherScript { path } => {
            Text::fill(s.create_scan_not_for, &[path, s.create_key])
        }
        CosignerRefusal::OtherCoin => Text::of(s.create_scan_coin),
        CosignerRefusal::NotOneKey { holds } => Text::fill(s.create_scan_keys, &[&num(*holds)]),
        CosignerRefusal::SameKeyTwice => Text::fill(s.create_scan_keys, &[&num(2)]),
    }
}

fn keys_words(why: &faraday_keys::Refusal, s: &'static Strings) -> Text {
    match why {
        faraday_keys::Refusal::Duplicate(fp) => Text::fill(
            s.wallet_is_already_loaded,
            &[&faraday_organisms::fp_text(fp.0)],
        ),
        faraday_keys::Refusal::Words(t) => Text::fill(s.wallet_not_a_valid, &[t]),
        faraday_keys::Refusal::StickAttached(noun) => Text::fill(s.stick_keys_keys_load, &[*noun]),
        _ => Text::of(s.wallet_not_a_valid),
    }
}

impl Refusal {
    fn text(&self, s: &'static Strings) -> Text {
        match self {
            Refusal::NoKind => Text::of(s.create_not_chosen),
            Refusal::BackupFormUnanswered => Text::of(s.create_not_answered),
            Refusal::SlotEmpty(_)
            | Refusal::SlotLater(_)
            | Refusal::KeyGone(_)
            | Refusal::KeyTaken { .. }
            | Refusal::NotHeld => Text::of(s.create_not_chosen),
            Refusal::Derive(t) => Text::fill(s.create_not_a_derivation, &[t]),
            Refusal::Policy(_) => Text::of(s.create_not_made_yet),
            Refusal::VaultStickPending | Refusal::VaultFixed => {
                Text::of(s.create_no_vault_on_stick)
            }
            Refusal::Cosigner(why) => cosigner_words(why, s),
            Refusal::Session(_) => Text::of(s.create_not_made_yet),
            Refusal::Keys(why) => keys_words(why, s),
            Refusal::Lock(_) => Text::of(s.keygen_not_made_yet),
            Refusal::Made => Text::of(s.create_make_again),
            Refusal::NotOffered | Refusal::SharesElsewhere => Text::of(s.keygen_not_yet),
        }
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        Line::Filled(self.text(show.strings()))
    }
}

impl Refused for Refusal {}

fn kind_name(kind: NewKind, s: &'static Strings) -> &'static str {
    match kind {
        NewKind::NativeSegwit => s.create_kind_single,
        NewKind::Multi => s.create_kind_multi,
        NewKind::Taproot => s.create_single_key_taproot,
        NewKind::NestedSegwit => s.create_single_key_nested,
        NewKind::Legacy => s.create_single_key_legacy,
        NewKind::MultiNested => s.create_multisig_nested,
        NewKind::MultiLegacy => s.create_multisig_legacy,
        NewKind::TapMulti => s.create_multisig_taproot,
        NewKind::MuSig => s.create_all_keys_musig2,
    }
}

fn kind_line(kind: NewKind, (m, n): (usize, usize), s: &'static Strings) -> Text {
    match kind {
        NewKind::NativeSegwit => Text::of(s.create_single_key_line),
        NewKind::Multi => Text::fill(s.create_multisig_line, &[&num(n), &num(m)]),
        NewKind::Taproot => Text::of(s.create_bc1p_addresses),
        NewKind::NestedSegwit => Text::of(s.create_3_addresses),
        NewKind::Legacy => Text::of(s.create_1_addresses),
        NewKind::MultiNested => Text::of(s.create_multisig_nested_line),
        NewKind::MultiLegacy => Text::of(s.create_multisig_legacy_line),
        NewKind::TapMulti => Text::of(s.create_multisig_taproot_line),
        NewKind::MuSig => Text::of(s.create_every_key_signs),
    }
}

/// A backup form's name and line on the Backup card: Create's own words for the forms it
/// offers, the registry's name for any other.
fn backup_words(form: Form, s: &'static Strings) -> (&'static str, &'static str) {
    match form {
        Form::Words => (s.create_backup_words, s.create_backup_words_line),
        Form::Codex32 => (s.create_backup_codex32, s.create_backup_codex32_line),
        other => (other.name(), ""),
    }
}

impl MakeWallet {
    /// A press as the card offers it: refused where the one gate refuses it.
    fn gate(&self, view: &View<'_>, press: Press) -> Offered<Pressing> {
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
            offered: self.gate(view, press),
            chosen: false,
            icon: None,
        }
    }

    fn buttons<'s>(
        &self,
        view: &View<'_>,
        list: Vec<(Shown<'s>, Style, Press)>,
    ) -> Block<'s, Pressing> {
        Block::Buttons(
            list.into_iter()
                .map(|(label, style, press)| self.button(view, label, style, press))
                .collect(),
        )
    }

    fn rows<'s>(
        &self,
        rows: Vec<OptionRow<'s, Pressing>>,
        more: Option<(Shown<'s>, Pressing)>,
    ) -> Block<'s, Pressing> {
        Block::Choose(ChoiceModel {
            rows,
            more,
            enabled: !self.draft.built(),
        })
    }

    fn row<'s>(
        &self,
        name: Shown<'s>,
        line: Shown<'s>,
        on: bool,
        press: Press,
    ) -> OptionRow<'s, Pressing> {
        OptionRow {
            name,
            line,
            on,
            press: FlowPress::Own(press),
            tip: None,
        }
    }

    fn kind_card<'s>(&'s self, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let d = &self.draft;
        let rows = NewKind::rows(d.more_kinds)
            .into_iter()
            .map(|k| {
                self.row(
                    Shown::plain(kind_name(k, s)),
                    Shown::made(kind_line(k, (d.m, d.n), s)),
                    !d.unchosen && d.kind == k,
                    Press::Kind(k.index()),
                )
            })
            .collect();
        let more = (!d.more_kinds).then(|| {
            (
                Shown::plain(s.kind_rows_more_kinds),
                FlowPress::Own(Press::MoreKinds),
            )
        });
        vec![self.rows(rows, more)]
    }

    fn backup_card<'s>(&'s self, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let rows = backup_forms()
            .into_iter()
            .map(|f| {
                let (name, line) = backup_words(f, s);
                let mut row = self.row(
                    Shown::plain(name),
                    Shown::plain(line),
                    self.draft.backup == Some(f),
                    Press::Backup(f.code()),
                );
                if f == Form::Codex32 {
                    row.tip = Some(OptionTip {
                        word: Shown::plain(s.create_backup_tip_word),
                        text: Shown::plain(s.create_backup_tip),
                        press: FlowPress::Own(Press::SharesInfo),
                    });
                }
                row
            })
            .collect();
        vec![self.rows(rows, None)]
    }

    /// A count with its two steps.
    fn stepper<'s>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
        label: &'static str,
        value: usize,
        (minus, plus): (Press, Press),
    ) -> Vec<Block<'s, Pressing>> {
        vec![self.stepper_block(view, s, label, value, (minus, plus))]
    }

    /// A count between − and + (`docs/DESIGN.md` §4.2), each press as the one gate offers it.
    fn stepper_block<'s>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
        label: &'static str,
        value: usize,
        (minus, plus): (Press, Press),
    ) -> Block<'s, Pressing> {
        Block::Stepper(StepperModel {
            label: Shown::plain(label),
            value,
            minus: self.gate(view, minus),
            plus: self.gate(view, plus),
            tips: (s.tip_decrease, s.tip_increase),
        })
    }

    /// The path choice of a multisig kind that has BIP-87, and the account row.
    fn path_blocks<'s>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
        step: Step,
    ) -> Vec<Block<'s, Pressing>> {
        let d = &self.draft;
        let mut blocks = Vec::new();
        if step == Step::Quorum && d.kind.has_bip87() {
            let network = view.session.keys().network();
            let value = Text::of(d.kind.path_with(network, d.account, d.at_bip87()).as_str());
            let info = || InfoTip {
                text: Shown::plain(s.create_path_tip),
                press: FlowPress::Own(Press::PathInfo),
            };
            let fact = Block::Fact {
                label: Shown::plain(s.create_path),
                value: Shown::made(value),
                mono: true,
            };
            if !d.path_open {
                blocks.push(Block::Info(Box::new(fact), info()));
            } else {
                blocks.push(fact);
            }
            if d.path_open {
                blocks.push(Block::Info(
                    Box::new(Block::Segmented(SegmentedRowModel {
                        label: None,
                        segments: Segments {
                            items: vec![
                                (
                                    Shown::plain(s.create_path_bip48),
                                    FlowPress::Own(Press::Path(false)),
                                ),
                                (
                                    Shown::plain(s.create_path_bip87),
                                    FlowPress::Own(Press::Path(true)),
                                ),
                            ],
                            chosen: Some(usize::from(d.at_bip87())),
                        },
                        label_beside: false,
                        dim: false,
                    })),
                    info(),
                ));
            } else {
                blocks.push(self.buttons(
                    view,
                    vec![(
                        Shown::plain(s.create_path_change),
                        Style::Text,
                        Press::PathChange,
                    )],
                ));
            }
        }
        if d.account_card() == Some(step) {
            // Change puts the stepper in the row's place (`docs/DESIGN.md` §5, Account).
            if d.account_open {
                blocks.push(self.stepper_block(
                    view,
                    s,
                    s.create_account,
                    d.account as usize,
                    (Press::Account(-1), Press::Account(1)),
                ));
            } else {
                blocks.push(Block::Fact {
                    label: Shown::plain(s.create_account),
                    value: Shown::made(num(d.account as usize)),
                    mono: true,
                });
                blocks.push(self.buttons(
                    view,
                    vec![(
                        Shown::plain(s.create_account_change),
                        Style::Text,
                        Press::Account(0),
                    )],
                ));
            }
        }
        blocks
    }

    fn quorum_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let d = &self.draft;
        let mut blocks = Vec::new();
        if !d.kind.all_sign() {
            blocks.extend(self.stepper(
                view,
                s,
                s.create_signatures_needed,
                d.m,
                (Press::M(-1), Press::M(1)),
            ));
        }
        blocks.extend(self.stepper(view, s, s.create_keys, d.n, (Press::N(-1), Press::N(1))));
        let sentence = if d.kind.all_sign() {
            Text::fill(s.create_all_keys_sign, &[&num(d.n)])
        } else {
            let spare = d.n.saturating_sub(d.m);
            Text::fill(
                s.create_any_of_the_keys,
                &[
                    &num(d.m),
                    &num(d.n),
                    &num(spare),
                    if spare == 1 {
                        s.create_key_inline
                    } else {
                        s.create_keys_inline
                    },
                    &num(d.m),
                ],
            )
        };
        blocks.push(Block::Heading(Shown::made(sentence)));
        blocks.extend(self.path_blocks(view, s, Step::Quorum));
        blocks
    }

    /// One slot's state, as its fact.
    fn slot_value(&self, i: usize, src: &Source, view: &View<'_>, s: &'static Strings) -> Text {
        match src {
            Source::Empty => Text::of(s.create_not_chosen),
            Source::Later => Text::of(s.create_someone_else),
            Source::Here(fp) => {
                let keys = view.session.keys();
                let name = keys
                    .position(*fp)
                    .and_then(|p| keys.info(p))
                    .map_or("", |k| k.label.as_str());
                Text::fill(
                    s.create_loaded_here,
                    &[
                        name,
                        &faraday_organisms::fp_text(fp.0),
                        &Text::num(i as u64 + 1),
                    ],
                )
            }
            Source::Cosigner(text) => Text::of(text.as_str()),
        }
    }

    fn keys_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let d = &self.draft;
        let mut blocks = self.path_blocks(view, s, Step::Keys);
        // Keys kept in a vault already on a stick: the switch, then, while it is on and no vault
        // is open, the line that its vault is unlocked first.
        if !d.built() {
            let on = d.vault == Some(true);
            blocks.push(Block::Switch(faraday_organisms::SwitchModel {
                on,
                offered: self.gate(view, Press::ExistingVault(!on)),
                label: Shown::plain(s.create_use_existing_vault),
            }));
            if on && view.vaults.current().is_none() {
                blocks.push(Block::Refused(Shown::plain(s.create_vault_to_unlock)));
            }
        }
        for (i, src) in d.slots.iter().enumerate() {
            blocks.push(Block::Fact {
                label: Shown::made(Text::fill(
                    s.create_slot_source,
                    &[&Text::fill(s.create_key, &[]), &num(i + 1)],
                )),
                value: Shown::made(self.slot_value(i, src, view, s)),
                mono: true,
            });
            // Every slot can be opened again or emptied, as `main` drew them.
            if !d.built() && d.kind.multi() {
                let k = u8::try_from(i).unwrap_or(u8::MAX);
                let mut list = Vec::new();
                if self.pick_slot() != Some(i) {
                    list.push((
                        Shown::plain(s.create_change_key),
                        Style::Text,
                        Press::SlotPick(k),
                    ));
                }
                if *src != Source::Empty {
                    list.push((
                        Shown::plain(s.create_clear),
                        Style::Text,
                        Press::SlotClear(k),
                    ));
                }
                if !list.is_empty() {
                    blocks.push(self.buttons(view, list));
                }
            }
        }
        blocks.push(Block::Heading(Shown::made(Text::fill(
            s.create_slots_progress,
            &[
                &num(d.filled()),
                &num(d.slots.len()),
                &num(d.slots.iter().filter(|x| **x == Source::Later).count()),
            ],
        ))));
        if !d.built() {
            blocks.extend(self.pick_blocks(view, s));
        }
        if let Some(why) = self.failed.as_ref() {
            blocks.push(Block::Refused(Shown::made(why.text(s))));
        }
        if self.confirm.is_some() {
            blocks.push(Block::Heading(Shown::plain(s.create_make_the_wallet)));
            blocks.push(Block::Hold(HoldModel {
                label: Shown::plain(s.wallet_confirm_hold),
                tone: HoldTone::Primary,
                id: CONFIRM_HOLD,
                offered: self.gate(view, Press::Confirm),
            }));
            blocks.push(self.buttons(
                view,
                vec![(
                    Shown::plain(s.wallet_confirm_cancel),
                    Style::Outlined,
                    Press::Decline,
                )],
            ));
        }
        blocks
    }

    /// Each open vault's keys the session does not hold, under the vault's name: a press loads
    /// the key into slot `slot` (WALLETS §14).
    fn vault_blocks<'s>(
        &'s self,
        slot: u8,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let mut rows: Vec<OptionRow<'s, Pressing>> = Vec::new();
        let mut under: Option<Text> = None;
        for row in crate::vault_keys::rows(view) {
            if under.as_ref() != Some(&row.vault_name) {
                if let Some(name) = under.take() {
                    blocks.push(Block::Heading(Shown::made(name)));
                    blocks.push(self.rows(core::mem::take(&mut rows), None));
                }
                under = Some(row.vault_name.clone());
            }
            let fp = faraday_organisms::fp_text(row.fingerprint.0);
            let (name, line) = if row.label.as_str().is_empty() {
                (Shown::plain(s.vaults_seed), Shown::made(fp))
            } else {
                (Shown::made(row.label), Shown::made(fp))
            };
            rows.push(self.row(name, line, false, Press::SlotVault(slot, row.fingerprint)));
        }
        if let Some(name) = under {
            blocks.push(Block::Heading(Shown::made(name)));
            blocks.push(self.rows(rows, None));
        }
        blocks
    }

    /// The slot whose key is being picked.
    fn pick_slot(&self) -> Option<usize> {
        self.pick_open()
            .or_else(|| (!self.draft.kind.multi() && !self.draft.built()).then_some(0))
    }

    /// The slot being picked: the keys held and the ways in, or the key being made.
    fn pick_blocks<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let d = &self.draft;
        // A multisig's picker is for the slot opened or the first empty one; with every slot
        // filled and none opened there is none, and a slot's Change opens it. A single key's
        // only slot is always open.
        let Some(slot) = self.pick_slot() else {
            return Vec::new();
        };
        let slot_n = u8::try_from(slot).unwrap_or(0);
        let mut blocks = Vec::new();
        if let Some(card) = self.card.as_ref()
            && card.slot == slot_n
        {
            blocks.extend(self.making_blocks(card, view, s));
            return blocks;
        }
        blocks.push(Block::Heading(Shown::plain(s.create_which_key)));
        let keys = view.session.keys();
        let rows: Vec<OptionRow<'s, Pressing>> = (0..keys.len())
            .filter_map(|p| keys.info(p))
            .map(|k| {
                let taken = self.offer(slot, k.fingerprint);
                let line = match taken {
                    Offer::Taken(other) => Text::fill(
                        s.create_slot_source,
                        &[s.create_key, &num(usize::from(other) + 1)],
                    ),
                    _ => faraday_organisms::fp_text(k.fingerprint.0),
                };
                self.row(
                    Shown::made(Text::of(k.label.as_str())),
                    Shown::made(line),
                    taken == Offer::Chosen,
                    Press::SlotHere(slot_n, k.fingerprint),
                )
            })
            .collect();
        if !rows.is_empty() {
            blocks.push(self.rows(rows, None));
        }
        blocks.extend(self.vault_blocks(slot_n, view, s));
        let list = self
            .ways(slot)
            .into_iter()
            .map(|way| match way {
                SlotWay::ScanXpub => (
                    Shown::plain(s.create_scan_its_xpub),
                    Style::Tonal,
                    Press::Scan,
                ),
                SlotWay::NewWords | SlotWay::NewKey => (
                    Shown::plain(s.create_new_key),
                    Style::Tonal,
                    Press::KeyOnCard(slot_n),
                ),
                SlotWay::TypeXpub => (
                    Shown::plain(s.create_type_xpub),
                    Style::Tonal,
                    Press::XpubOpen(slot_n),
                ),
                SlotWay::SomeoneLater => (
                    Shown::plain(s.create_someone_else),
                    Style::Text,
                    Press::SlotLater(slot_n),
                ),
            })
            .collect::<Vec<_>>();
        if !list.is_empty() {
            blocks.push(self.buttons(view, list));
        }
        if d.xpub_slot == Some(slot_n) {
            blocks.push(Block::Field(faraday_organisms::FieldModel {
                keys: faraday_organisms::KeyFn::root(),
                edit: None,
                label: Some(Shown::plain(s.create_type_xpub)),
                text: Shown::made(Text::of(&self.xpub.read(0).shown())),
                focused: true,
                error: self
                    .xpub_note
                    .as_ref()
                    .map(|why| Shown::made(cosigner_words(why, s))),
                offered: Offered::No,
            }));
            blocks.push(self.buttons(
                view,
                vec![(
                    Shown::plain(s.create_use_xpub),
                    Style::Filled,
                    Press::XpubTake,
                )],
            ));
        }
        blocks
    }

    /// A key made on the card: the ways and the pad of the way chosen (the key-making part's
    /// drawing, as New key's), then the words through the reveal part, the passphrase pair and
    /// Lock in.
    fn making_blocks<'s>(
        &'s self,
        card: &'s crate::state::OnCard,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        let making = &card.making;
        let mut blocks = Vec::new();
        if making.made() {
            let rows = (0..making.words())
                .map(|i| (Shown::made(num(i + 1)), self.word(i)))
                .collect();
            blocks.push(faraday_present::reveal::block(
                &self.reveal,
                (),
                rows,
                true,
                RevealForm::Button {
                    offered: self.gate(view, Press::Making(Making::Show)),
                    show: Shown::plain(s.keygen_show_words),
                    hide: Shown::plain(s.keygen_hide_words),
                },
            ));
            if making.asks_passphrase() && !making.locked() {
                let typing = view.facts.may_load_keys();
                for which in [
                    faraday_pass_field::Which::First,
                    faraday_pass_field::Which::Again,
                ] {
                    let mut pass = faraday_present::pass_model_keyed(
                        making.pass().read(which, typing, view),
                        |p| FlowPress::Own(Press::Pass(p)),
                        faraday_organisms::KeyFn::new(|t| FlowPress::Own(Press::PassKey(t))),
                    );
                    pass.focused &= card.pass_focus;
                    blocks.push(Block::Pass(pass));
                }
            }
            if !making.locked() {
                blocks.push(self.buttons(
                    view,
                    vec![(
                        Shown::plain(s.create_lock_button),
                        Style::Filled,
                        Press::Lock,
                    )],
                ));
            }
        } else {
            let gate = |p: Making| self.gate(view, Press::Making(p));
            blocks.push(faraday_present::making::ways(making, s, |p| {
                FlowPress::Own(Press::Making(p))
            }));
            blocks.extend(faraday_present::making::pad(making, s, &gate));
            blocks.push(self.buttons(
                view,
                vec![(
                    Shown::plain(s.keygen_make_the_words),
                    Style::Filled,
                    Press::Making(Making::Finish),
                )],
            ));
        }
        if let Some(why) = card.failed.as_ref() {
            blocks.push(Block::Refused(Shown::made(keys_words(why, s))));
        }
        blocks.push(self.buttons(
            view,
            vec![(
                Shown::plain(s.create_change_key),
                Style::Text,
                Press::CardAway,
            )],
        ));
        blocks
    }

    fn check_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let d = &self.draft;
        let Some(made) = d.made.as_ref() else {
            return vec![Block::Heading(Shown::plain(s.create_make_the_wallet))];
        };
        let mut blocks = Vec::new();
        if let Some(w) = view.session.wallet(made.wallet) {
            blocks.push(Block::Fact {
                label: Shown::plain(s.create_wallets),
                value: Shown::made(Text::of(w.name.as_str())),
                mono: false,
            });
            // The descriptor as its summary row, which opens the wallet's code (DESIGN §4.5).
            blocks.push(Block::Summary {
                label: Shown::plain(s.descriptor_row_descriptor),
                value: Shown::made(faraday_kernel::session::descriptor_summary(w, s)),
                offered: self.gate(view, Press::Descriptor),
            });
        }
        let path = match &made.paths {
            Paths::Empty => None,
            Paths::Same(p) => Some(
                p.clone()
                    .unwrap_or_else(|| Text::of(s.create_path_not_given)),
            ),
            Paths::Each(each) => Some(Text::of(
                &each
                    .iter()
                    .map(|(fp, p)| {
                        format!(
                            "{fp} {}",
                            p.as_ref().map_or(s.create_path_not_given, |t| t.as_str())
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            )),
        };
        if let Some(path) = path {
            blocks.push(Block::Fact {
                label: Shown::plain(s.create_path),
                value: Shown::made(path),
                mono: true,
            });
        }
        // The first addresses under their own label, so a multisig's rows do not read as one
        // address per key; each opens its code.
        if !made.addresses.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.first_addresses_heading)));
            let labels = [
                s.first_addresses_receive_0_0,
                s.first_addresses_receive_0_1,
                s.first_addresses_change,
            ];
            for (i, (label, address)) in labels.into_iter().zip(&made.addresses).enumerate() {
                let n = u8::try_from(i).unwrap_or(u8::MAX);
                blocks.push(Block::Address(
                    AddressModel {
                        label: Shown::plain(label),
                        address: Shown::plain(address),
                    },
                    self.gate(view, Press::Address(n)),
                ));
            }
        }
        let mut list = Vec::new();
        if self.can_take_back(view) {
            list.push((
                Shown::plain(s.create_path_change),
                Style::Text,
                Press::TakeBack,
            ));
        }
        if let Some(from) = d.moving
            && let Some(w) = view.session.wallet(from)
        {
            list.push((
                Shown::made(Text::fill(s.create_move_the_money, &[w.name.as_str()])),
                Style::Tonal,
                Press::MoveMoney,
            ));
        }
        if !list.is_empty() {
            blocks.push(self.buttons(view, list));
        }
        if let Some(why) = self.failed.as_ref() {
            blocks.push(Block::Refused(Shown::made(why.text(s))));
        }
        blocks
    }
}

impl ShowFlow for MakeWallet {
    type Press = Press;

    fn cancel_question(&self, show: &Show<'_>) -> &'static str {
        show.strings().flow_cancel_create
    }

    /// The BIP-85 child seed notice over Check, once for the wallet made (F166).
    fn notice(
        &self,
        _view: &View<'_>,
        show: &Show<'_>,
    ) -> Option<faraday_present::NoticeLine<Press>> {
        let s = show.strings();
        let made = self.draft.made.as_ref().filter(|m| m.notice)?;
        let fp = made.child?;
        Some(faraday_present::NoticeLine {
            head: s.create_child_head,
            body: Text::fill(s.create_child_body, &[&fp.to_string()]),
            action: s.create_child_ok,
            press: Press::NoticeOk,
        })
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Keys => s.create_make_the_wallet,
            Step::Check if self.draft.made.as_ref().is_some_and(|m| m.checked) => {
                s.wallet_done_back_up_now
            }
            Step::Check => s.create_it_matches,
            Step::Kind | Step::Quorum | Step::BackupForm => s.create_continue,
        }
    }

    fn title(&self, st: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match st {
            Step::Kind => s.create_make_a_new_wallet,
            Step::Quorum => s.create_signatures_needed,
            Step::BackupForm => s.create_backup,
            Step::Keys => s.create_keys,
            Step::Check => s.create_it_matches,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Kind(k) => Line::Fixed(kind_name(*k, s)),
            Answer::Quorum { m, n } => {
                Line::Filled(Text::fill(s.create_threshold, &[&num(*m), &num(*n)]))
            }
            Answer::Backup(f) => Line::Fixed(backup_words(*f, s).0),
            Answer::Keys {
                filled,
                of,
                waiting,
            } => Line::Filled(Text::fill(
                s.create_slots_progress,
                &[&num(*filled), &num(*of), &num(*waiting)],
            )),
            Answer::Check(_) => Line::Fixed(s.create_it_matches),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Kind => self.kind_card(s),
            Step::Quorum => self.quorum_card(view, s),
            Step::BackupForm => self.backup_card(s),
            Step::Keys => self.keys_card(view, s),
            Step::Check => self.check_card(view, s),
        })
    }
}

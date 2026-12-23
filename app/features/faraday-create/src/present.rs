//! Make a new wallet's screens: the Kind, Quorum, Backup form, Keys and Check cards
//! (`main`'s `screens/create.rs` and `create_making.rs`). Drawing reads the flow and works
//! nothing out; every press goes through the flow's own gate.

use faraday_kernel::medium::Words;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_key_making::Press as Making;
use faraday_organisms::content::{Block, Content, InfoTip};
use faraday_organisms::{
    AddressModel, ButtonModel, CautionModel, CautionSize, ChoiceModel, Offered, OptionRow,
    OptionTip, RevealForm, SegmentedRowModel, Segments, Shown, StepperModel, Style,
};
use faraday_present::key_block::over_addresses;
use faraday_present::{ChoiceLine, FlowPress, PickDecl, PickTake, ShowFlow};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::cards::key_file;
use crate::draft::{Paths, Source};
use crate::kind::{NewKind, backup_forms};
use crate::names::kind_name as full_name;
use crate::state::Shows;
use crate::ways::{Offer, SlotWay};
use crate::{Answer, CosignerRefusal, KeyOut, MakeWallet, Own, Press, Refusal, Step, Told};
use faraday_forms::Form;

type Pressing = FlowPress<Step, Press>;

fn num(n: usize) -> Text {
    Text::formatted(format_args!("{n}"))
}

fn cosigner_words(why: &CosignerRefusal, s: &'static Strings) -> Text {
    match why {
        CosignerRefusal::NoKey { kind } => Text::fill(s.create_scan_no_key, &[full_name(*kind)]),
        CosignerRefusal::OriginMissing => Text::of(s.create_scan_no_origin),
        CosignerRefusal::OtherPath { path, kind } | CosignerRefusal::OtherScript { path, kind } => {
            Text::fill(s.create_scan_not_for, &[path, full_name(*kind)])
        }
        CosignerRefusal::BeingMade => Text::of(s.create_scan_being_made),
        CosignerRefusal::OtherCoin => Text::of(s.create_scan_coin),
        CosignerRefusal::NotOneKey { holds } => Text::fill(s.create_scan_keys, &[&num(*holds)]),
        CosignerRefusal::SameKeyTwice => Text::fill(s.create_scan_keys, &[&num(2)]),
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
            Refusal::PassphraseTyped => Text::of(s.create_not_passphrase),
            Refusal::BeingMade(k) => {
                Text::fill(s.create_not_being_made, &[&num(usize::from(*k) + 1)])
            }
            Refusal::Loading(k) => Text::fill(s.create_not_loading, &[&num(usize::from(*k) + 1)]),
            Refusal::Derive(t) => Text::fill(s.create_not_a_derivation, &[t]),
            Refusal::Policy(_) => Text::of(s.create_not_made_yet),
            Refusal::VaultUnanswered => Text::of(s.create_not_answered),
            Refusal::Vault(why) => faraday_present::vault_first::words(*why, s),
            Refusal::Cosigner(why) => cosigner_words(why, s),
            Refusal::FileNotInSlot(name, k, why) => Text::fill(
                s.create_scan_not_in_slot,
                &[name, &num(usize::from(*k) + 1), &cosigner_words(why, s)],
            ),
            Refusal::SlotFilled(k) => {
                Text::fill(s.create_scan_slot_filled, &[&num(usize::from(*k) + 1)])
            }
            Refusal::NoPicture => Text::fill(s.open_qr_cannot_make, &[s.qr_send_code_failed]),
            Refusal::Session(_) => Text::of(s.create_not_made_yet),
            Refusal::Keys(why) => faraday_present::refused::refusal_words(s, why),
            Refusal::Lock(_) => Text::of(s.keygen_not_made_yet),
            Refusal::Made => Text::of(s.create_made_already),
            Refusal::NotOffered => Text::of(s.keygen_not_yet),
        }
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        Line::Filled(self.text(show.strings()))
    }
}

impl Worded for Told {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        let key = |k: &u8| num(usize::from(*k) + 1);
        Line::Filled(match self {
            Told::IsKey(name, k) => Text::fill(s.scanned_is_key, &[name, &key(k)]),
            Told::NotInSlot(name, k, why) => Text::fill(
                s.create_scan_not_in_slot,
                &[name, &key(k), &cosigner_words(why, s)],
            ),
            Told::InFiles(name) => Text::fill(s.scanned_is_in_files, &[name]),
            Told::NotFiled(why) => faraday_present::refused::refusal_words(s, why),
            Told::Added(name, unchecked) => {
                faraday_present::confirm::added_words(s, name.as_str(), *unchecked)
            }
            Told::Waits(name, medium) => {
                Text::fill(s.toast_out_waits, &[name, show.medium(*medium).for_the()])
            }
        })
    }
}

/// Every refusal dims its control, a part not built yet (the Vault question's Lock and start
/// again) as well: pressed, it still says "Not yet" (03 A10, 04
/// V11).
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

    fn keys_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let d = &self.draft;
        let mut blocks = self.path_blocks(view, s, Step::Keys);
        // A key's answer is a row in Your choices under the Keys row (`rows_under`), and a press
        // on it opens its question again; the card holds the progress alone.
        if d.kind.multi() {
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.create_slots_progress,
                &[
                    &num(d.filled()),
                    &num(d.slots.len()),
                    &num(d.slots.iter().filter(|x| **x == Source::Later).count()),
                ],
            ))));
        }
        if !d.built() {
            blocks.extend(self.slot_pass_blocks(view, s));
            blocks.extend(self.pick_blocks(view, s));
        }
        blocks
    }

    /// The slot's passphrase fields, opened from Back up's passphrase line, and **Add a
    /// passphrase** under them: drawn by the pass field part and the card's buttons.
    fn slot_pass_blocks<'s>(
        &'s self,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        let Some(p) = self.slot_pass.as_ref() else {
            return Vec::new();
        };
        let mut blocks: Vec<Block<'s, Pressing>> = [
            faraday_pass_field::Which::First,
            faraday_pass_field::Which::Again,
        ]
        .into_iter()
        .map(|which| {
            Block::Pass(faraday_present::pass_model_keyed(
                // The field itself takes no key with a stick in (the shared gate).
                p.field.read(which, true, view),
                |x| FlowPress::Own(Press::SlotPass(x)),
                faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
                    FlowPress::Own(Press::SlotPassKey(t))
                }),
            ))
        })
        .collect();
        blocks.push(self.buttons(
            view,
            vec![(
                Shown::plain(s.create_add_a_passphrase),
                Style::Filled,
                Press::SlotPassAdd,
            )],
        ));
        blocks
    }

    /// The slot whose key is being picked: the only slot a making is drawn on.
    pub(crate) fn pick_slot(&self) -> Option<usize> {
        self.pick_open()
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
        // The held keys are the step's pick (`ShowFlow::pick`). Then the open vaults' keys, the key being made in place of New key
        // (F282: a key from a vault, a key file or one already loaded fills the slot as before),
        // then the slot's other ways.
        // Each open vault's keys the session does not hold, under the vault's name: a press
        // loads the key into this slot (WALLETS §14), each row as `refuses` offers it.
        blocks.extend(faraday_present::vault_keys::blocks(view, s, |fp| {
            self.gate(view, Press::SlotVault(slot_n, fp))
        }));
        // Each locked vault whose file Files holds: its Unlock, after which its keys stand here.
        let locked: Vec<_> = view
            .vaults
            .files_kept()
            .iter()
            .map(|vault| {
                (
                    Shown::made(Text::fill(s.vaults_unlock, &[vault.name.as_str()])),
                    Style::Tonal,
                    Press::UnlockVault(vault.file),
                )
            })
            .collect();
        if !locked.is_empty() {
            blocks.push(self.buttons(view, locked));
        }
        if let Some(card) = self.card.as_ref()
            && card.slot == slot_n
        {
            blocks.extend(self.making_blocks(card, view, s));
        }
        let mut list = self
            .ways(slot)
            .into_iter()
            .map(|way| match way {
                SlotWay::ScanXpub => (
                    Shown::plain(s.create_scan_its_xpub),
                    Style::Tonal,
                    Press::Scan(slot_n),
                ),
                SlotWay::NewWords => (
                    Shown::plain(s.create_new_words),
                    Style::Tonal,
                    Press::KeyOnCard(slot_n),
                ),
                SlotWay::NewKey => (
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
        // A key held here goes out to the cosigners, who need it to make the same wallet.
        if self.out_key(slot_n).is_some() {
            let stick = Words::of(s, view.facts.medium).for_the();
            list.extend([
                (
                    Shown::plain(s.create_show_xpub_qr),
                    Style::Tonal,
                    Press::KeyOut(slot_n, KeyOut::Code),
                ),
                (
                    Shown::made(Text::fill(s.create_xpub_png, &[stick])),
                    Style::Tonal,
                    Press::KeyOut(slot_n, KeyOut::Picture),
                ),
                (
                    Shown::made(Text::fill(s.create_xpub_file, &[stick])),
                    Style::Tonal,
                    Press::KeyOut(slot_n, KeyOut::File),
                ),
            ]);
        }
        // A slot opened again from its row holds a key: Clear empties it.
        if d.slots.get(slot).is_some_and(|src| *src != Source::Empty) {
            list.push((
                Shown::plain(s.create_clear),
                Style::Text,
                Press::SlotClear(slot_n),
            ));
        }
        if !list.is_empty() {
            blocks.push(self.buttons(view, list));
        }
        if d.xpub_slot == Some(slot_n) {
            let read = self.xpub.read(0);
            let edit = read.window_edit();
            blocks.push(Block::Field(faraday_organisms::FieldModel {
                keys: faraday_organisms::KeyFn::new(
                    faraday_organisms::Typing::Public(faraday_organisms::PublicField::Address),
                    |t| FlowPress::Own(Press::XpubKey(t)),
                )
                .of(faraday_organisms::KeyKind::Text)
                .placed(|p| {
                    FlowPress::Own(Press::XpubField(faraday_text_field::Press::placed(
                        p.to, p.double, p.drag,
                    )))
                }),
                edit: Some(faraday_organisms::FieldEdit {
                    first: read.first(),
                    caret: edit.caret,
                    anchor: edit.anchor,
                }),
                label: Some(Shown::plain(s.create_type_xpub)),
                text: Shown::made(Text::of(&read.shown_window())),
                focused: true,
                error: self
                    .xpub_note
                    .as_ref()
                    .map(|r| Shown::made(cosigner_words(&r.why, s))),
                offered: Offered::Yes(FlowPress::Own(Press::XpubField(
                    faraday_text_field::Press::Field,
                ))),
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

    /// A key made on the card (F282): the count, 12 words · 24 words; once one is pressed the
    /// pad of the way chosen, dice that name the words unless Other ways chose another (the
    /// key-making part's drawing, as New key's), Words so far, Make the
    /// words and Other ways; then the words (behind the reveal part's eye only where the
    /// generator made them), Make again, Add a
    /// passphrase and its pair, and Make the wallet or Lock in.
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
                .map(|i| (Shown::made(num(i + 1)), self.word(i, view)))
                .collect();
            if card.making.words_behind_eye() {
                blocks.push(faraday_present::reveal::block(
                    &self.reveal,
                    Shows::Words,
                    rows,
                    true,
                    RevealForm::Button {
                        offered: self.gate(view, Press::Making(Making::Show)),
                        show: Shown::plain(s.keygen_show_words),
                        hide: Shown::plain(s.keygen_hide_words),
                    },
                ));
            } else {
                blocks.extend(faraday_present::making::words_made(view, rows));
            }
            if !making.locked() {
                let mut again = vec![(
                    Shown::plain(s.create_make_again),
                    Style::Text,
                    Press::MakeAgain,
                )];
                if making.asks_passphrase() && !card.passphrase {
                    again.push((
                        Shown::plain(s.create_add_a_passphrase),
                        Style::Text,
                        Press::AddPassphrase,
                    ));
                }
                blocks.push(self.buttons(view, again));
            }
            if making.asks_passphrase() && card.passphrase && !making.locked() {
                for which in [
                    faraday_pass_field::Which::First,
                    faraday_pass_field::Which::Again,
                ] {
                    let mut pass = faraday_present::pass_model_keyed(
                        making.pass().read(which, true, view),
                        |p| FlowPress::Own(Press::Pass(p)),
                        faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
                            FlowPress::Own(Press::PassKey(t))
                        }),
                    );
                    pass.focused &= card.pass_focus;
                    blocks.push(Block::Pass(pass));
                }
            }
            if !making.locked() {
                // The filled button is named for the kind: a single key's makes the wallet, a
                // multisig's fills its slot.
                let label = if self.draft.kind.multi() {
                    s.create_lock_button
                } else {
                    s.create_make_the_wallet_button
                };
                blocks.push(self.buttons(
                    view,
                    vec![(Shown::plain(label), Style::Filled, Press::Lock)],
                ));
            }
        } else {
            blocks.push(faraday_present::making::length(
                making,
                s,
                card.length,
                |p| FlowPress::Own(Press::Making(p)),
            ));
            if card.length {
                let gate = |p: Making| self.gate(view, Press::Making(p));
                if card.other_ways {
                    blocks.extend(faraday_present::making::ways(making, s, |p| {
                        FlowPress::Own(Press::Making(p))
                    }));
                }
                blocks.extend(faraday_present::making::pad_with(
                    making,
                    s,
                    &gate,
                    faraday_present::making::PadAt::on(
                        view,
                        faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, |t| {
                            FlowPress::Own(Press::EntryKey(t))
                        }),
                    ),
                ));
                let mut foot = vec![(
                    Shown::plain(s.keygen_make_the_words),
                    Style::Filled,
                    Press::Making(Making::Finish),
                )];
                if !card.other_ways {
                    foot.push((
                        Shown::plain(s.create_other_ways),
                        Style::Text,
                        Press::OtherWays,
                    ));
                }
                blocks.push(self.buttons(view, foot));
            }
        }
        // A card opened by a press has Change; one in place has none (F282, Where).
        if !card.in_place {
            blocks.push(self.buttons(
                view,
                vec![(
                    Shown::plain(s.create_change_key),
                    Style::Text,
                    Press::CardAway,
                )],
            ));
        }
        blocks
    }

    fn check_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let d = &self.draft;
        let Some(made) = d.made.as_ref() else {
            return vec![Block::Heading(Shown::plain(s.create_make_the_wallet))];
        };
        let mut blocks = Vec::new();
        // Checked, the card is the wallet's end card (`main`'s `wallet_done`): it is made, and its
        // backup is not, which Back up now at the foot leads to.
        if let Some(w) = view.session.wallet(made.wallet).filter(|_| made.checked) {
            blocks.push(Block::Good(CautionModel {
                text: Shown::made(Text::fill(s.wallet_done_made, &[w.name.as_str()])),
                size: CautionSize::Body,
            }));
            blocks.push(Block::Warned {
                label: Shown::plain(s.create_backup),
                value: Shown::plain(s.wallet_done_not_made),
            });
        }
        if let Some(w) = view.session.wallet(made.wallet) {
            blocks.push(Block::Fact {
                label: Shown::plain(s.create_wallets),
                value: Shown::made(Text::of(w.name.as_str())),
                mono: false,
            });
            // The descriptor as its summary row, which opens the wallet's code (DESIGN §4.5).
            blocks.push(faraday_present::descriptor_row(
                w,
                s,
                self.gate(view, Press::Descriptor),
            ));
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
        // A single key made as codex32 shares names its set (`main`'s Backup row).
        if let Some(set) = d
            .shares
            .as_ref()
            .filter(|set| d.slots.first() == Some(&Source::Here(set.fingerprint)))
        {
            blocks.push(Block::Fact {
                label: Shown::plain(s.create_backup),
                value: Shown::made(Text::fill(
                    s.create_shares_set,
                    &[
                        set.identifier.as_str(),
                        &num(usize::from(set.k)),
                        &num(usize::from(set.n)),
                    ],
                )),
                mono: false,
            });
        }
        // The first addresses under their own label, so a multisig's rows do not read as one
        // address per key; each opens its code.
        if !made.addresses.is_empty() && self.receive_held(view) {
            // A key made here whose backup is not written: no address stands for it.
            blocks.push(Block::Heading(Shown::plain(s.first_addresses_heading)));
            blocks.push(Block::Caution(CautionModel {
                text: Shown::plain(s.glance_back_up_before),
                size: CautionSize::Body,
            }));
        } else if !made.addresses.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.first_addresses_heading)));
            if let Some(w) = view.session.wallet(made.wallet) {
                blocks.extend(over_addresses(view, w, s));
            }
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
                        mark: None,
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
        blocks
    }
}

impl ShowFlow for MakeWallet {
    type Press = Press;

    /// "Discard this key?" over another slot opened while the making holds rolls, words or a
    /// passphrase (`docs/FLOWS.md`, Keys; `main`'s Discard sheet): Keep going leaves the making
    /// where it is, Discard wipes it and opens the slot pressed.
    fn question(
        &self,
        _view: &View<'_>,
        show: &Show<'_>,
    ) -> Option<faraday_present::Question<Press>> {
        self.asked?;
        let s = show.strings();
        Some(faraday_present::Question {
            head: Line::Fixed(s.flow_cancel_key_title),
            lines: vec![Text::fill(s.keygen_cancel_line, &[])],
            answers: vec![
                (s.flow_keep_going, Press::MakingKeep),
                (s.flow_cancel_key_discard, Press::MakingDiscard),
            ],
            close: Press::MakingKeep,
        })
    }

    /// The Keys step's pick: the slot's held keys, the one standing in it ticked and one
    /// standing in another slot refused, with that slot named, and the Inbox's files a cosigner's
    /// key can come from, on a slot that takes one (04 §12.6.10). The slot's other
    /// ways in stay in the card.
    fn pick<'s>(
        &'s self,
        at: Step,
        _view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, Press>> {
        if at != Step::Keys || self.draft.built() {
            return None;
        }
        let slot = self.pick_slot()?;
        let slot_n = u8::try_from(slot).unwrap_or(0);
        let s = show.strings();
        let pick = PickDecl::new(s.create_which_key).keys(move |_, k| {
            let fp = k.fingerprint;
            let take = PickTake::of(
                self.offer(slot, fp) == Offer::Chosen,
                Press::SlotHere(slot_n, fp),
            );
            [match self.offer(slot, fp) {
                Offer::Taken(other) => take.refused(Text::fill(
                    s.create_slot_source,
                    &[s.create_key, &num(usize::from(other) + 1)],
                )),
                Offer::Free | Offer::Chosen => take,
            }]
        });
        // The Inbox's key and wallet files, each read for this slot when pressed.
        Some(if self.draft.takes_cosigner(slot_n) {
            pick.files(move |f| {
                key_file(f).then(|| PickTake::of(false, Press::SlotFile(slot_n, f.id)))
            })
        } else {
            pick
        })
    }

    /// Each key taken for a slot is a row under Keys in Your choices: its fingerprint, its name
    /// and the slot's number; a press on it opens that slot's question again, with the key
    /// ticked (F351 point 4).
    fn rows_under(
        &self,
        step: Step,
        view: &View<'_>,
        show: &Show<'_>,
    ) -> Vec<faraday_present::KeyLine<Press>> {
        use faraday_present::KeyLine;
        if step != Step::Keys || self.draft.built() {
            return Vec::new();
        }
        let s = show.strings();
        let keys = view.session.keys();
        self.draft
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, src)| {
                let (fingerprint, name) = match src {
                    Source::Empty => return None,
                    // Left for a cosigner whose key the wallet it was started from has at another
                    // account: the path's kind, where it is BIP-87's, and the account its xpub is
                    // needed at (WALLETS §14).
                    Source::Later => (
                        Text::of(""),
                        self.slot_needs(i).map_or_else(
                            || Text::of(s.create_someone_else),
                            |account| {
                                let needs = if self.draft.at_bip87() {
                                    s.create_needs_xpub_bip87_account
                                } else {
                                    s.create_needs_xpub_account
                                };
                                Text::fill(needs, &[&num(i + 1), &Text::num(u64::from(account))])
                            },
                        ),
                    ),
                    Source::Here(fp) => (
                        Text::of(&faraday_organisms::fp_text(fp.0)),
                        keys.position(*fp)
                            .and_then(|p| keys.info(p))
                            .map(|k| k.display_name())
                            .unwrap_or_default(),
                    ),
                    Source::Cosigner(text) => (Text::of(""), Text::of(text.as_str())),
                };
                Some(KeyLine {
                    fingerprint: Line::Filled(fingerprint),
                    name: Line::Filled(name),
                    mark: Some(Line::Filled(Text::fill(s.create_slot_mark, &[&num(i + 1)]))),
                    press: Some(Press::SlotPick(u8::try_from(i).unwrap_or(u8::MAX))),
                })
            })
            .collect()
    }

    fn cancel_question(&self, show: &Show<'_>) -> &'static str {
        show.strings().flow_cancel_create
    }

    /// The wallet confirmation sheet over Keys while the session holds the wallet for it (F254):
    /// the template places it; its hold adds the wallet and Cancel leaves it unadded.
    fn confirm_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<faraday_present::ConfirmLine<'_, Press>> {
        let standing = self.confirm.as_ref()?;
        Some(standing.sheet.line(Press::Confirm, Press::Decline, |i| {
            Press::Tick(u8::try_from(i).unwrap_or(u8::MAX))
        }))
    }

    /// The BIP-39 list, open at a word of Words so far on the Keys card's making, or on the Pi's
    /// panel Words so far as a page of their own.
    fn sheet<'s>(
        &'s self,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<faraday_present::FlowSheet<'s, Step, Press>> {
        let card = self.card.as_ref().filter(|_| self.at == Step::Keys)?;
        let sheet = faraday_present::making::sheet(
            &card.making,
            show.strings(),
            &|p| self.gate(view, Press::Making(p)),
            view,
        )?;
        Some(faraday_present::FlowSheet {
            head: sheet.head,
            body: sheet.body,
            close: Press::Making(sheet.close),
            opening: sheet.opening,
        })
    }

    /// The BIP-85 child seed notice over Check, once for the wallet made (F166).
    fn notice_line(
        &self,
        _view: &View<'_>,
        show: &Show<'_>,
    ) -> Option<faraday_present::NoticeLine<Press>> {
        let s = show.strings();
        let made = self.draft.made.as_ref().filter(|m| m.notice)?;
        let fp = made.child?;
        Some(faraday_present::NoticeLine {
            head: s.create_child_head,
            body: Text::fill(
                s.create_child_body,
                &[faraday_organisms::fp_text(fp.0).as_str()],
            ),
            action: s.create_child_ok,
            press: Press::NoticeOk,
        })
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Keys => s.create_make_the_wallet_button,
            Step::Check if self.draft.made.as_ref().is_some_and(|m| m.checked) => {
                s.wallet_done_back_up_now
            }
            Step::Check => s.create_it_matches,
            Step::Vault | Step::Kind | Step::Quorum | Step::BackupForm => s.create_continue,
        }
    }

    fn title(&self, st: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match st {
            Step::Vault => s.vault_first_title,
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
            Answer::Vault(v) => faraday_present::vault_first::choice(v, s),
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

    /// What the open step could not do: the key made on the Keys card, or the wallet's make; the
    /// template stands it at the step's foot.
    fn failure(&self, _view: &View<'_>, show: &Show<'_>) -> Option<Line> {
        let s = show.strings();
        let own = || self.failed.as_ref().map(|r| Line::Filled(r.why.text(s)));
        match self.at {
            Step::Keys => self
                .card
                .as_ref()
                .and_then(|c| c.failed.as_ref())
                .map(|why| Line::Filled(faraday_present::refused::refusal_words(s, why)))
                .or_else(own),
            Step::Check => own(),
            Step::Vault | Step::Kind | Step::Quorum | Step::BackupForm => None,
        }
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            // The Vault question is the shared part's: its words, its answers, its warning.
            Step::Vault => self
                .draft
                .vault
                .blocks(view, s, |p| self.gate(view, Press::Vault(p))),
            Step::Kind => self.kind_card(s),
            Step::Quorum => self.quorum_card(view, s),
            Step::BackupForm => self.backup_card(s),
            Step::Keys => self.keys_card(view, s),
            Step::Check => self.check_card(view, s),
        })
    }
}

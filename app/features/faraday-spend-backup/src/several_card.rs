//! The form that shapes the wallet of several seeds by hand, as What do you have? draws it
//! (`main`'s seeds piece, `shape`).

use faraday_kernel::View;
use faraday_kernel::session::FileKind;
use faraday_organisms::content::Block;
use faraday_organisms::{
    ButtonModel, ChoiceModel, FieldEdit, FieldModel, KeyFn, KeyKind, Offered, OptionRow,
    PublicField, Shown, StepperModel, Style, Typing as Types,
};
use faraday_present::FlowPress;
use faraday_strings::Strings;
use faraday_text::Text;

use crate::guess::MULTI_ORDER;
use crate::present::{Pressed, button, kind_name};
use crate::several::{First, Typing};
use crate::{Form, Kind, Lacks, NotTaken, Press, Several, SpendBackup};

/// Why a cosigner's key was not taken, in words.
pub(crate) fn not_taken(why: NotTaken, s: &Strings) -> &'static str {
    match why {
        NotTaken::NotAKey => s.seeds_not_an_account,
        NotTaken::NoOrigin => s.restore_scan_no_origin,
        NotTaken::Network => s.restore_xpub_network,
        NotTaken::InSet => s.seeds_in_set,
        NotTaken::NoneInFile => s.seeds_no_account_key,
    }
}

/// What the form lacks, in words.
pub(crate) fn lacks_line(lacks: &Lacks, s: &Strings) -> Text {
    match lacks {
        Lacks::Path => Text::of(s.seeds_type_a_derivation),
        Lacks::Seed => Text::of(s.seeds_seed_unloaded),
        Lacks::Key(at) => Text::fill(s.seeds_key_has_no_account, &[&Text::num(*at as u64)]),
        Lacks::Count(have, of) => Text::fill(
            s.seeds_of_keys_in_hand,
            &[&Text::num(*have as u64), &Text::num(*of as u64)],
        ),
        Lacks::Refused(why) => Text::fill(s.wallet_not_a_wallet, &[why]),
    }
}

/// The line under a kind's name.
fn kind_line(kind: Kind, s: &Strings) -> &'static str {
    match kind {
        Kind::NativeSegwit => s.create_bc1q_addresses,
        Kind::Taproot => s.create_bc1p_addresses,
        Kind::NestedSegwit => s.create_3_addresses,
        Kind::Legacy => s.create_1_addresses,
        Kind::Multi => s.create_several_keys,
        Kind::TapMulti => s.create_multisig_taproot_line,
        Kind::MultiNested => s.create_multisig_nested_line,
        Kind::MultiLegacy => s.create_multisig_legacy_line,
    }
}

/// A count between its two steps, each offered where the form goes on that way.
fn stepper<'s>(
    s: &Strings,
    (label, value): (&'static str, usize),
    press: fn(bool) -> Form,
    goes: impl Fn(bool) -> bool,
) -> Block<'s, Pressed> {
    let step = |more: bool| {
        if goes(more) {
            Offered::Yes(FlowPress::Own(Press::Form(press(more))))
        } else {
            Offered::No
        }
    };
    Block::Stepper(StepperModel {
        label: Shown::plain(label),
        value,
        minus: step(false),
        plus: step(true),
        tips: (s.tip_decrease, s.tip_increase),
    })
}

impl SpendBackup {
    /// The form: the quorum, the cosigners' keys, the kind, the path, the first address and Make
    /// the wallet.
    pub(crate) fn shape_blocks<'s>(&self, view: &View<'_>, s: &Strings) -> Vec<Block<'s, Pressed>> {
        let Some(form) = self.several.as_ref() else {
            return Vec::new();
        };
        let press = |label, style, form| button(self, view, label, style, Press::Form(form));
        let mut blocks = Vec::new();
        if form.n > form.seeds_here() {
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.spend_backup_without_description,
                &[&Text::num(form.n as u64)],
            ))));
        }
        blocks.push(Block::Heading(Shown::made(Text::fill(
            s.seeds_of_keys,
            &[
                &Text::num(form.m as u64),
                if form.m == 1 {
                    s.seeds_signature
                } else {
                    s.seeds_signatures_inline
                },
                &Text::num(form.n as u64),
            ],
        ))));
        blocks.push(stepper(
            s,
            (s.seeds_signatures, form.m),
            Form::Signatures,
            |more| form.signatures_go(more),
        ));
        blocks.push(stepper(s, (s.seeds_keys, form.n), Form::Keys, |more| {
            form.keys_go(more)
        }));
        blocks.extend(self.cosigner_blocks(form, view, s));
        blocks.push(Block::Heading(Shown::plain(s.seeds_kind)));
        blocks.push(Block::Choose(ChoiceModel {
            rows: MULTI_ORDER
                .into_iter()
                .map(|kind| OptionRow {
                    name: Shown::plain(kind_name(s, kind)),
                    line: Shown::plain(kind_line(kind, s)),
                    on: kind == form.kind,
                    press: FlowPress::Own(Press::Form(Form::Kind(kind))),
                    tip: None,
                })
                .collect(),
            more: None,
            enabled: true,
        }));
        blocks.extend(self.path_blocks(form, view, s));
        blocks.push(match &form.first {
            First::Address(address) => Block::Fact {
                label: Shown::plain(s.seeds_first_receive),
                value: Shown::made(address.clone()),
                mono: true,
            },
            First::Lacks(lacks) => Block::Heading(Shown::made(lacks_line(lacks, s))),
        });
        blocks.push(Block::Buttons(vec![press(
            s.seeds_make_the_wallet,
            Style::Filled,
            Form::Make,
        )]));
        blocks
    }

    /// The cosigners' keys, each with Change, and the ways in for the first that is not here: the
    /// field, the scanner and the key files of Files.
    fn cosigner_blocks<'s>(
        &self,
        form: &Several,
        view: &View<'_>,
        s: &Strings,
    ) -> Vec<Block<'s, Pressed>> {
        if form.cosigners.is_empty() {
            return Vec::new();
        }
        let press = |label, style, form| button(self, view, label, style, Press::Form(form));
        let mut blocks = vec![Block::Heading(Shown::plain(s.seeds_cosigners_account))];
        for (at, cosigner) in form.cosigners.iter().enumerate() {
            let Some(cosigner) = cosigner else {
                continue;
            };
            blocks.push(Block::Fact {
                label: Shown::made(Text::of(
                    Text::num((form.seeds_here() + at + 1) as u64).as_str(),
                )),
                value: Shown::made(cosigner.label.clone()),
                mono: true,
            });
            blocks.push(Block::Buttons(vec![press(
                s.seeds_change,
                Style::Text,
                Form::Change(at),
            )]));
        }
        let typing = matches!(form.typing, Some(Typing::Key(_)));
        if typing {
            blocks.extend(self.field_blocks(
                form,
                view,
                s,
                (s.seeds_type_or_paste, s.create_use_xpub),
            ));
        }
        if form.open_place().is_some() {
            let mut ways = Vec::new();
            if !typing {
                ways.push(press(s.seeds_type_or_paste, Style::Outlined, Form::TypeKey));
            }
            ways.push(press(s.seeds_scan, Style::Outlined, Form::ScanKey));
            let files = view.session.inbox().iter();
            ways.extend(
                files
                    .filter(|f| matches!(f.kind, FileKind::Key | FileKind::KeyWithSecret))
                    .map(|f| ButtonModel {
                        label: Shown::made(Text::fill(s.seeds_use, &[f.name.as_str()])),
                        ..press(s.seeds_scan, Style::Outlined, Form::FileKey(f.id))
                    }),
            );
            blocks.push(Block::Buttons(ways));
        }
        blocks
    }

    /// The path the keys are taken at: the kind's standard one at its account, or one typed.
    fn path_blocks<'s>(
        &self,
        form: &Several,
        view: &View<'_>,
        s: &Strings,
    ) -> Vec<Block<'s, Pressed>> {
        if form.typing == Some(Typing::Path) {
            return self.field_blocks(form, view, s, (s.seeds_custom_path, s.restore_use_path));
        }
        let mut blocks = vec![Block::Fact {
            label: Shown::plain(s.seeds_derivation_path),
            value: Shown::made(form.path(view.session.keys().network())),
            mono: true,
        }];
        let mut ways = vec![button(
            self,
            view,
            s.seeds_custom_path,
            Style::Text,
            Press::Form(Form::Path),
        )];
        if form.custom.is_some() {
            ways.push(button(
                self,
                view,
                s.seeds_standard,
                Style::Text,
                Press::Form(Form::Standard),
            ));
        }
        blocks.push(Block::Buttons(ways));
        // Legacy multisig's path has no account.
        if form.kind != Kind::MultiLegacy {
            blocks.push(stepper(
                s,
                (s.seeds_account, form.account as usize),
                Form::Account,
                |more| form.account_goes(more),
            ));
        }
        blocks
    }

    /// The form's field, `label` over it and why the key typed was not taken under it, and the
    /// button that takes what is typed as Enter does.
    fn field_blocks<'s>(
        &self,
        form: &Several,
        view: &View<'_>,
        s: &Strings,
        (label, take): (&'static str, &'static str),
    ) -> Vec<Block<'s, Pressed>> {
        let read = form.field.read(view.clock.now_ms);
        let edit = read.window_edit();
        let keyboard = if form.typing == Some(Typing::Path) {
            KeyKind::Path
        } else {
            KeyKind::Text
        };
        vec![
            Block::Field(FieldModel {
                keys: KeyFn::new(Types::Public(PublicField::Path), |t| {
                    FlowPress::Own(Press::FieldKey(t))
                })
                .of(keyboard)
                .placed(|p| {
                    FlowPress::Own(Press::FieldAt(faraday_text_field::Press::placed(
                        p.to, p.double, p.drag,
                    )))
                }),
                edit: Some(FieldEdit {
                    first: read.first(),
                    caret: edit.caret,
                    anchor: edit.anchor,
                }),
                label: Some(Shown::plain(label)),
                text: Shown::made(Text::of(read.window())),
                focused: true,
                error: form.note.map(|why| Shown::plain(not_taken(why, s))),
                offered: Offered::Yes(FlowPress::Own(Press::FieldAt(
                    faraday_text_field::Press::Field,
                ))),
            }),
            Block::Buttons(vec![button(
                self,
                view,
                take,
                Style::Filled,
                Press::Form(Form::UseTyped),
            )]),
        ]
    }
}

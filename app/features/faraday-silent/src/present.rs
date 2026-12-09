use faraday_kernel::vaults::{PutRefusal, Unraised};
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    AddressModel, ButtonModel, FieldEdit, FieldModel, Icon, Offered, Shown as Said, Style,
};
use faraday_port::Text;
use faraday_present::take_away;
use faraday_present::{
    ChoiceLine, FlowPress, PickDecl, PickTake, ShowFlow, Take, TakeCode, TakeNext,
};
use faraday_strings::Strings;

use crate::check::RecordCheck;
use crate::payment::{Checked, is_transaction};
use crate::state::DnsField;
use crate::{Answer, Own, Press, Refusal, Silent, Step, Toast};

/// The session's own words for a wallet it refused (`main`'s `Refusal::text`), every refusal
/// named: the ones about files are worded by the domain.
fn refusal_words(s: &'static Strings, why: &faraday_keys::Refusal) -> Text {
    use faraday_keys::Refusal as R;
    match why {
        R::Words(t) => Text::fill(s.wallet_not_a_valid, &[t]),
        R::Duplicate(fp) => Text::fill(
            s.wallet_is_already_loaded,
            &[&faraday_organisms::fp_text(fp.0)],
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

type Pressing = FlowPress<Step, Press>;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Refusal::NoKey => s.silent_choose_a_key,
            Refusal::NoAddress => s.silent_no_address,
            Refusal::Practice => s.practice_refused,
            Refusal::IsWallet | Refusal::Adding => s.silent_added_to_your,
            Refusal::LoadTheKey => s.silent_load_the_key,
        })
    }
}

impl Refused for Refusal {}

impl Worded for Toast {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Toast::NoVault => Line::Fixed(s.silent_no_vault_open),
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
                PutRefusal::NoVault => Text::of(s.silent_no_vault_open),
            }),
            Toast::Short(need, free) => {
                Line::Filled(faraday_present::memory_short(s, *need, *free))
            }
            Toast::InVault(fp) => {
                let title = Text::fill(
                    s.silent_silent_payments_scan,
                    &[&*faraday_organisms::fp_text(fp.0)],
                );
                Line::Filled(Text::fill(s.silent_is_in_the_vault, &[&*title]))
            }
            Toast::Added => Line::Fixed(s.silent_added_to_your),
            Toast::NeedsKey(fp) => Line::Filled(Text::fill(
                s.silent_descriptor_needs_key,
                &[&*faraday_organisms::fp_text(fp.0)],
            )),
            Toast::NotATransaction => Line::Fixed(s.silent_not_a_transaction),
            Toast::NotAdded(why) => Line::Filled(refusal_words(s, why)),
            Toast::NotSaved(vaults) => {
                let lines: Vec<Text> = vaults
                    .iter()
                    .map(|(name, why)| {
                        let name = name.clone().unwrap_or_else(|| Text::of(s.vaults_vault));
                        let why = match why {
                            Unraised::ReadOnly | Unraised::Unwritable => {
                                Text::of(s.vaults_cannot_write)
                            }
                            Unraised::Sealing => Text::of(s.vault_save_sealing),
                            Unraised::NoRoom => Text::of(s.vaults_slot_too_small),
                            Unraised::Short(mib) => {
                                Text::fill(s.vault_error_memory, &[&Text::num(u64::from(*mib))])
                            }
                        };
                        Text::fill(s.silent_label_count_not_saved, &[&name, &why])
                    })
                    .collect();
                Line::Filled(Text::joined(&lines, " · "))
            }
            Toast::Waits(name, card) => {
                let on = if *card {
                    s.medium_for_the_card_or_stick_inline
                } else {
                    s.medium_for_the_stick_inline
                };
                Line::Filled(Text::fill(s.toast_out_waits, &[name, on]))
            }
        }
    }
}

/// What a check came to, as a line.
fn checked_line(r: &Checked, s: &Strings) -> Text {
    match r {
        Checked::Paid(paid) => {
            let n = paid.len();
            let noun = if n == 1 {
                s.silent_output
            } else {
                s.silent_outputs
            };
            Text::fill(s.silent_pays_this_wallet, &[&Text::num(n as u64), noun])
        }
        Checked::NotPaid => Text::of(s.silent_pays_nothing),
        Checked::NoInputs => Text::of(s.silent_spends_nothing),
        Checked::Unsigned => Text::of(s.silent_input_key_missing),
        Checked::KeyNotLoaded => Text::of(s.silent_key_not_loaded),
    }
}

impl Silent {
    fn offered(&self, view: &View<'_>, press: Press) -> Offered<Pressing> {
        match StepFlow::refuses(self, &Own::from(press.clone()), view) {
            None => Offered::Yes(FlowPress::Own(press)),
            Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
        }
    }

    fn button<'s>(
        &self,
        view: &View<'_>,
        label: Said<'s>,
        press: Press,
    ) -> ButtonModel<'s, Pressing> {
        ButtonModel {
            label,
            style: Style::Text,
            offered: self.offered(view, press),
            chosen: false,
            icon: None,
        }
    }

    fn address_card<'s>(
        &'s self,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let Some(shown) = self.shown(view) else {
            return blocks;
        };
        match (&shown.address, shown.held, shown.check) {
            (Some(address), _, _) => blocks.push(Block::Address(
                AddressModel {
                    label: Said::plain(s.silent_address),
                    address: Said::made(address.clone()),
                },
                self.offered(view, Press::Code),
            )),
            (None, true, _) => blocks.push(Block::Fact {
                label: Said::plain(s.silent_address),
                value: Said::plain(s.glance_back_up_before),
                mono: false,
            }),
            (None, false, Some(RecordCheck::Differs)) => {
                let named = self
                    .key
                    .map(|k| faraday_organisms::fp_text(k.0))
                    .unwrap_or_default();
                let line = if self
                    .key
                    .is_some_and(|k| view.session.keys().position(k).is_some())
                {
                    Text::fill(s.silent_record_differs, &[&named])
                } else {
                    Text::fill(s.silent_record_differs_unloaded, &[&named])
                };
                blocks.push(Block::Fact {
                    label: Said::plain(s.silent_address),
                    value: Said::made(line),
                    mono: false,
                });
            }
            (None, false, _) => blocks.push(Block::Fact {
                label: Said::plain(s.silent_address),
                value: Said::plain(s.silent_no_address),
                mono: false,
            }),
        }
        if shown.check == Some(RecordCheck::Unchecked) {
            let named = self
                .key
                .map(|k| faraday_organisms::fp_text(k.0))
                .unwrap_or_default();
            blocks.push(Block::Fact {
                label: Said::plain(s.silent_key),
                value: Said::made(Text::fill(s.silent_not_checked, &[&named])),
                mono: false,
            });
        }
        let label = if self.label == 0 {
            Said::plain(s.silent_no_label)
        } else {
            Said::made(Text::fill(
                s.silent_label,
                &[&Text::num(u64::from(self.label))],
            ))
        };
        blocks.push(Block::Fact {
            label,
            value: Said::plain(""),
            mono: false,
        });
        let named = self
            .key
            .map(|k| faraday_organisms::fp_text(k.0))
            .unwrap_or_default();
        blocks.push(Block::Buttons(vec![
            self.button(view, Said::plain("-"), Press::LabelDown),
            self.button(view, Said::plain("+"), Press::LabelUp),
            self.button(
                view,
                Said::made(Text::fill(s.silent_record, &[&named])),
                Press::Record,
            ),
            self.button(view, Said::plain(s.silent_record_as_qr), Press::RecordCode),
            self.button(
                view,
                Said::plain(s.silent_add_as_a_wallet),
                Press::AddWallet,
            ),
        ]));
        if shown.address.is_some() {
            self.dns_blocks(view, shown, s, &mut blocks);
        }
        blocks
    }

    /// The address's DNS record: a name and a domain, and once both are filled and valid the name
    /// as it reads and the record line. A part that is not a valid DNS name has its line under
    /// its box. Drawn only beside an address, so never while the key waits for its backup.
    fn dns_blocks<'s>(
        &'s self,
        view: &View<'s>,
        shown: &'s crate::state::Shown,
        s: &'static Strings,
        blocks: &mut Vec<Block<'s, Pressing>>,
    ) {
        blocks.push(Block::Fact {
            label: Said::plain(s.silent_dns_record),
            value: Said::plain(""),
            mono: false,
        });
        for (field, label, state, bad) in [
            (
                DnsField::Name,
                s.silent_dns_name,
                &self.name,
                shown.dns.name_bad,
            ),
            (
                DnsField::Domain,
                s.silent_dns_domain,
                &self.domain,
                shown.dns.domain_bad,
            ),
        ] {
            let read = state.read(view.clock.now_ms);
            let edit = read.window_edit();
            blocks.push(Block::Field(FieldModel {
                keys: match field {
                    DnsField::Name => faraday_organisms::KeyFn::new(
                        faraday_organisms::Typing::Public(faraday_organisms::PublicField::Name),
                        |t| FlowPress::Own(Press::Typing(DnsField::Name, t)),
                    ),
                    DnsField::Domain => faraday_organisms::KeyFn::new(
                        faraday_organisms::Typing::Public(faraday_organisms::PublicField::Name),
                        |t| FlowPress::Own(Press::Typing(DnsField::Domain, t)),
                    ),
                }
                .placed(move |p| {
                    let press = faraday_text_field::Press::placed(p.to, p.double, p.drag);
                    FlowPress::Own(match field {
                        DnsField::Name => Press::Name(press),
                        DnsField::Domain => Press::Domain(press),
                    })
                }),
                label: Some(Said::plain(label)),
                text: Said::made(Text::of(read.window())),
                focused: self.focus == Some(field),
                error: bad.then(|| Said::plain(s.silent_dns_invalid)),
                offered: Offered::Yes(FlowPress::Own(match field {
                    DnsField::Name => Press::Name(faraday_text_field::Press::Field),
                    DnsField::Domain => Press::Domain(faraday_text_field::Press::Field),
                })),
                edit: Some(FieldEdit {
                    first: read.first(),
                    caret: edit.caret,
                    anchor: edit.anchor,
                }),
            }));
        }
        if let Some((name, domain, record)) = &shown.dns.record {
            blocks.push(Block::Fact {
                label: Said::made(Text::fill(
                    s.silent_dns_reads_as,
                    &[name.as_str(), domain.as_str()],
                )),
                value: Said::plain(""),
                mono: false,
            });
            blocks.push(Block::Fact {
                label: Said::made(record.clone()),
                value: Said::plain(""),
                mono: true,
            });
            blocks.push(Block::Buttons(vec![self.button(
                view,
                Said::plain(s.silent_dns_record_as_qr),
                Press::DnsCode,
            )]));
        }
    }

    /// The transaction last checked and what it came to, then a button for each transaction in
    /// the Inbox.
    fn check_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        if let Some(v) = &self.answered {
            blocks.push(Block::Fact {
                label: Said::made(v.name.clone()),
                value: Said::plain(""),
                mono: false,
            });
            match (&v.checked, &v.needs) {
                (Some(checked), _) => {
                    blocks.push(Block::Fact {
                        label: Said::made(checked_line(checked, s)),
                        value: Said::plain(""),
                        mono: false,
                    });
                    if let Checked::Paid(paid) = checked {
                        for p in paid {
                            let to = match p.label {
                                None => Text::of(s.silent_the_address),
                                Some(0) => Text::of(s.silent_change),
                                Some(m) => {
                                    Text::fill(s.silent_label_inline, &[&Text::num(u64::from(m))])
                                }
                            };
                            blocks.push(Block::Fact {
                                label: Said::made(Text::fill(
                                    s.silent_output_row,
                                    &[
                                        &Text::num(u64::from(p.vout)),
                                        &faraday_organisms::btc(p.sats),
                                        &to,
                                    ],
                                )),
                                value: Said::plain(""),
                                mono: true,
                            });
                        }
                    }
                }
                (None, needs) => blocks.push(Block::Fact {
                    label: Said::made(Text::fill(
                        s.silent_needs_the_transaction,
                        &[&needs.clone().unwrap_or_default()],
                    )),
                    value: Said::plain(""),
                    mono: false,
                }),
            }
        }
        // The held transactions are the step's pick (`ShowFlow::pick`); with none the card says so.
        if !crate::payment::holds_transaction(view) {
            blocks.push(Block::Empty(EmptyModel {
                line: Said::plain(s.silent_no_transaction),
                ways: Vec::new(),
            }));
        }
        blocks
    }

    fn scan_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        vec![
            Block::Fact {
                label: Said::plain(s.silent_scan_key),
                value: Said::plain(s.silent_a_secret_shows),
                mono: false,
            },
            Block::Buttons(vec![
                self.button(view, Said::plain(s.silent_scan_key), Press::ScanVault),
                self.button(view, Said::plain(s.silent_scan_key_out), Press::ScanOut),
                self.button(
                    view,
                    Said::plain(s.silent_descriptor_out),
                    Press::DescriptorOut,
                ),
            ]),
        ]
    }
}

impl ShowFlow for Silent {
    type Press = Press;

    /// The Key step's pick: each held key, the one chosen ticked.
    fn pick<'s>(
        &'s self,
        at: Step,
        view: &View<'s>,
        _show: &Show<'s>,
    ) -> Option<PickDecl<'s, Press>> {
        if at == Step::Check && crate::payment::holds_transaction(view) {
            // A held transaction to check the key's address against: a press checks it.
            return Some(PickDecl::new("").files(|f| {
                is_transaction(f.kind).then(|| PickTake::of(false, Press::Check(f.id)).opens())
            }));
        }
        if at != Step::Key {
            return None;
        }
        let chosen = self.key;
        // The step's title asks the question.
        Some(PickDecl::new("").keys(move |_, k| {
            [PickTake::of(
                chosen == Some(k.fingerprint),
                Press::Key(k.fingerprint),
            )]
        }))
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        match at {
            Step::Check => show.strings().flow_done,
            Step::Key | Step::Address | Step::ScanKey => show.strings().flow_continue,
        }
    }

    fn title(&self, s: Step, show: &Show<'_>) -> Line {
        let w = show.strings();
        Line::Fixed(match s {
            Step::Key => w.silent_key,
            Step::Address => w.silent_address,
            Step::ScanKey => w.silent_scan_key,
            Step::Check => w.silent_check_a_payment,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Key(fp) => Line::Filled(Text::fill(
                s.silent_silent_payment,
                &[&faraday_organisms::fp_text(fp.0)],
            )),
        })
    }

    /// The record file the Outbox took, ticked, with the address and the record as codes, Write to
    /// stick and Make another record, at the last step (`docs/WORKSPACE.md` §15).
    fn take<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Option<Take<'s, Pressing>> {
        let file = self.record.as_ref().filter(|_| self.at == Step::Check)?;
        let s = show.strings();
        let files = take_away::placed(
            view,
            vec![(file.name.clone(), s.stick_kind_text)],
            file.wrote,
        );
        let mut take = take_away::files(view, show, files, true, FlowPress::Own(Press::Write))
            .unwrap_or_else(|| Take {
                head: Said::plain(s.take_away_head),
                files: Vec::new(),
                codes: Vec::new(),
                write: None,
                next: Vec::new(),
            });
        // The address and the record the file holds, each as a code.
        take.codes = self
            .shown(view)
            .filter(|shown| shown.address.is_some())
            .map(|_| {
                [
                    (s.silent_address, Press::Code),
                    (s.silent_silent_payments_record, Press::RecordCode),
                ]
                .map(|(name, press)| TakeCode {
                    name: Said::plain(name),
                    line: Said::plain(s.take_away_code),
                    tag: Said::plain(s.show_as_qr),
                    offered: self.offered(view, press),
                })
            })
            .into_iter()
            .flatten()
            .collect();
        take.next = vec![TakeNext {
            label: Said::plain(s.silent_make_another_record),
            icon: Icon::Add,
            press: FlowPress::Own(Press::Another),
        }];
        Some(take)
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            // The held keys are the step's pick (`ShowFlow::pick`).
            Step::Key => Vec::new(),
            Step::Address => self.address_card(view, s),
            Step::ScanKey => self.scan_card(view, s),
            Step::Check => self.check_card(view, s),
        })
    }
}

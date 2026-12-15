use faraday_bip::keys::Fingerprint;
use faraday_forms::Form;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{ButtonModel, Look, Offered, RowModel, Shown, StepperModel, Style};
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_ways_in::{Opening, SlotRefusal, Way};

use crate::msg::{Count, Then};
use crate::state::{Mark, Typing};
use crate::{Answer, NotRead, Own, Press, Refusal, Restore, Step};

/// What a refusal says.
fn refusal_text(why: &Refusal, s: &'static Strings) -> Text {
    match why {
        Refusal::SlotsOpen(open) => Text::fill(
            s.restore_described_make_still,
            &[
                &Text::num(u64::from(*open)),
                if *open == 1 {
                    s.restore_described_make_slot
                } else {
                    s.restore_described_make_slots
                },
            ],
        ),
        Refusal::Path => Text::of(s.seeds_type_a_derivation),
        Refusal::Derive | Refusal::Session | Refusal::Keys(_) => Text::of(s.restore_not_made_yet),
        Refusal::NotOffered => Text::of(s.keygen_not_yet),
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        Line::Filled(refusal_text(self, show.strings()))
    }
}

impl Refused for Refusal {}

impl Worded for crate::NotAdded {
    fn words(&self, show: &Show<'_>) -> Line {
        Line::Filled(faraday_present::refused::refusal_words(
            show.strings(),
            &self.0,
        ))
    }
}

impl Worded for NotRead {
    fn words(&self, show: &Show<'_>) -> Line {
        not_read_line(self, show.strings())
    }
}

/// What a text read for a description or a cosigner's key says where it is not taken.
fn not_read_line(why: &NotRead, s: &'static Strings) -> Line {
    match why {
        NotRead::NotAWallet(Some(said)) => Line::Filled(said.clone()),
        NotRead::NotAWallet(None) => Line::Fixed(s.restore_scan_not_description),
        NotRead::NoOrigin => Line::Fixed(s.restore_scan_no_origin),
        NotRead::KeyTwice(fp) => Line::Filled(Text::fill(s.restore_scan_key_twice, &[fp])),
        NotRead::OtherWallet => Line::Fixed(s.restore_scan_other_wallet),
        NotRead::WrongScript(fp) => Line::Filled(Text::fill(s.restore_scan_wrong_script, &[fp])),
        NotRead::Network => Line::Fixed(s.restore_scan_network),
        NotRead::Ambiguous => Line::Fixed(s.restore_scan_ambiguous),
        NotRead::TooManyKeys => Line::Fixed(s.restore_scan_too_many),
        NotRead::Kind => Line::Fixed(s.restore_scan_kind),
        NotRead::NotAKey => Line::Fixed(s.restore_xpub_not_a_key),
        NotRead::OtherPath(its, kinds) => {
            Line::Filled(Text::fill(s.restore_xpub_other_path, &[its, kinds]))
        }
        NotRead::KeyNetwork => Line::Fixed(s.restore_xpub_network),
        NotRead::InHand(slot) => Line::Filled(Text::fill(
            s.restore_key_in_hand,
            &[&Text::num(u64::from(*slot))],
        )),
    }
}

/// What the slots said of the last key.
fn slot_text(why: SlotRefusal, s: &Strings) -> &'static str {
    match why {
        SlotRefusal::NotAKey => s.app_not_wallet_key,
        SlotRefusal::EverySlot => s.restore_refusal_every,
    }
}

type Pressed = FlowPress<Step, Press>;

/// A press the flow's own refusals gate.
fn gate(flow: &Restore, view: &View<'_>, press: Press) -> Offered<Pressed> {
    match <Restore as StepFlow>::refuses(flow, &Own::from(press.clone()), view) {
        None => Offered::Yes(FlowPress::Own(press)),
        Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
    }
}

/// A button whose press the flow's own refusals gate.
fn button<'s>(
    flow: &Restore,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
    chosen: bool,
) -> ButtonModel<'s, Pressed> {
    let offered = gate(flow, view, press);
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered,
        chosen,
        icon: None,
    }
}

/// A button of the count whose press goes nowhere at its limit.
fn count<'s>(label: &'static str, press: Press, on: bool) -> ButtonModel<'s, Pressed> {
    ButtonModel {
        label: Shown::plain(label),
        style: Style::Tonal,
        offered: if on {
            Offered::Yes(FlowPress::Own(press))
        } else {
            Offered::No
        },
        chosen: false,
        icon: None,
    }
}

impl Restore {
    /// The Kind card: the rows, then More kinds.
    fn kind_card<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let rows = Kind::rows(self.more_kinds)
            .into_iter()
            .map(|(i, kind)| {
                let own = Own::Kind(i);
                let press = FlowPress::Own(Press::Kind(i));
                let offered = match <Restore as StepFlow>::refuses(self, &own, view) {
                    // A single key is not offered over more seeds than one.
                    None if self.holds_more_than(kind) => Offered::No,
                    None => Offered::Yes(press),
                    Some(why) => Offered::Refused(press, faraday_present::refused(&why)),
                };
                RowModel {
                    headline: Shown::plain(kind.row_name(s)),
                    supporting: Shown::made(kind.row_line(s, (self.m, self.n))),
                    trailing: None,
                    offered,
                    chosen: self.done[Step::Kind.index()] && kind == self.kind,
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        let mut blocks = vec![Block::Rows(rows)];
        if !self.more_kinds {
            blocks.push(Block::Buttons(vec![button(
                self,
                view,
                s.kind_rows_more_kinds,
                Style::Text,
                Press::MoreKinds,
                false,
            )]));
        }
        blocks.extend(self.scan_blocks(view, s));
        blocks
    }

    /// I have the descriptor, and its Scan it.
    fn scan_blocks<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        vec![
            Block::Heading(Shown::plain(s.restore_have_description)),
            Block::Buttons(vec![button(
                self,
                view,
                s.restore_scan_button,
                Style::Tonal,
                Press::Scan,
                false,
            )]),
        ]
    }

    /// The Quorum card: "m of n", what it says, and the two counts with their buttons.
    fn quorum_card<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let (m, n) = (self.m, self.n);
        let said = if n <= 1 {
            Text::of(s.seeds_one_key_signs)
        } else {
            Text::fill(
                s.seeds_of_keys,
                &[
                    &Text::num(u64::from(m)),
                    if m == 1 {
                        s.seeds_signature
                    } else {
                        s.seeds_signatures_inline
                    },
                    &Text::num(u64::from(n)),
                ],
            )
        };
        // A described wallet's quorum is its description's: nothing to step.
        let signs = !self.kind.all_sign() && self.described.is_none();
        let keys = self.described.is_none();
        let mut blocks = vec![
            Block::Heading(Shown::made(Text::fill(
                s.seeds_quorum,
                &[
                    &Text::num(u64::from(m.max(1))),
                    &Text::num(u64::from(n.max(1))),
                ],
            ))),
            Block::Heading(Shown::made(said)),
            Block::Heading(Shown::plain(s.seeds_signatures)),
            Block::Buttons(vec![
                count(
                    s.restore_fewer,
                    Press::Signatures(Count::Fewer),
                    signs && m > 1,
                ),
                count(
                    s.restore_more,
                    Press::Signatures(Count::More),
                    signs && m < n,
                ),
            ]),
            Block::Heading(Shown::plain(s.seeds_keys)),
            Block::Buttons(vec![
                count(
                    s.restore_fewer,
                    Press::Keys(Count::Fewer),
                    keys && n > self.least().max(2),
                ),
                count(
                    s.restore_more,
                    Press::Keys(Count::More),
                    keys && n < crate::kind::MAX_KEYS,
                ),
            ]),
        ];
        // A multisig's Account row stands at the foot of Quorum, under the quorum's line.
        blocks.extend(self.account_blocks(view, s));
        blocks
    }

    /// The Description card: the wallet from the seeds alone.
    fn description_card<'s>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressed>> {
        let (label, style) = if self.kind.multi() {
            (s.restore_description_i, Style::Tonal)
        } else {
            (s.restore_description_i_have, Style::Filled)
        };
        let mut blocks = Vec::new();
        // Pieces of a description in hand that do not say all of it: how many keys, of how many.
        let keys = self.pieces.keys();
        if !keys.is_empty() {
            let have = keys
                .iter()
                .map(|k| k.fingerprint())
                .collect::<Vec<_>>()
                .join(" ");
            let of = self.pieces.quorum().map_or(keys.len(), |(_, n)| n);
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.restore_description_progress,
                &[&Text::num(keys.len() as u64), &Text::num(of as u64), &have],
            ))));
        }
        blocks.extend(self.scan_blocks(view, s));
        blocks.push(Block::Buttons(vec![button(
            self,
            view,
            label,
            style,
            Press::Seeds,
            false,
        )]));
        blocks
    }

    /// The open slot's ways in, drawn by the ways-in component: Type the words and codex32 first,
    /// Other forms with its rows. A SeedQR's scan and the Krux code form have no screen that
    /// fills a slot yet, so neither is drawn: no way is drawn that cannot be finished.
    fn ways<'s>(&self) -> Block<'s, Pressed> {
        Block::Part(Organism::WaysIn(faraday_present::ways_model(
            &faraday_present::Ways {
                opening: Opening::RestoreSlot,
                to: |p| FlowPress::Own(Press::Ways(p)),
                drawn: |w| matches!(w, Way::Form(f) if f != Form::Krux),
                chosen: None,
                open: self.slot_forms,
                look: Look::Tonal,
            },
        )))
    }

    /// The Account row of a kind whose path has one: "Account" and its number with Change, or
    /// the − n + stepper Change opened in its place. Not drawn once the wallet is made.
    fn account_blocks<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        if !self.kind.has_account() || self.made.is_some() || self.described.is_some() {
            return Vec::new();
        }
        // A custom path says the account: its third step, and no Change; no row where it has none.
        if self.custom.is_some() {
            return self
                .account_shown()
                .map(|account| Block::Fact {
                    label: Shown::plain(s.restore_account),
                    value: Shown::made(Text::formatted(format_args!("{account}"))),
                    mono: true,
                })
                .into_iter()
                .collect();
        }
        if self.account_open {
            let step = |by: Count, on: bool| {
                if on {
                    Offered::Yes(FlowPress::Own(Press::Account(Some(by))))
                } else {
                    Offered::No
                }
            };
            return vec![Block::Stepper(StepperModel {
                label: Shown::plain(s.restore_account),
                value: self.account as usize,
                minus: step(Count::Fewer, self.account > 0),
                plus: step(Count::More, self.account < crate::state::MOST_ACCOUNT),
                tips: (s.tip_decrease, s.tip_increase),
            })];
        }
        vec![
            Block::Fact {
                label: Shown::plain(s.restore_account),
                value: Shown::made(Text::formatted(format_args!("{}", self.account))),
                mono: true,
            },
            Block::Buttons(vec![button(
                self,
                view,
                s.restore_seeds_change,
                Style::Text,
                Press::Account(None),
                false,
            )]),
        ]
    }

    /// The Custom path row of a wallet made from the seeds alone: the path the keys are taken
    /// at with Change, and Clear once a custom path is set; Change opens the field in its place.
    /// Not drawn once a description says the paths, or once the wallet is made.
    fn path_blocks<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        if self.made.is_some() || self.described.is_some() {
            return Vec::new();
        }
        if self.typing == Some(Typing::Path) {
            return self.field_blocks(view, s, (s.seeds_custom_path, s.restore_use_path));
        }
        let network = view.session.keys().network();
        let mut buttons = vec![button(
            self,
            view,
            s.restore_seeds_change,
            Style::Text,
            Press::CustomPath,
            false,
        )];
        if self.custom.is_some() {
            buttons.push(button(
                self,
                view,
                s.restore_path_clear,
                Style::Text,
                Press::ClearPath,
                false,
            ));
        }
        vec![
            Block::Fact {
                label: Shown::plain(s.seeds_custom_path),
                value: Shown::made(self.path(network)),
                mono: true,
            },
            Block::Buttons(buttons),
        ]
    }

    /// Keys' typed field, `label` over it, with why the text was not taken under it, and the
    /// button `take` that takes it as Enter does.
    fn field_blocks<'s>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
        (label, take): (&'static str, &'static str),
    ) -> Vec<Block<'s, Pressed>> {
        let read = self.field.read(view.clock.now_ms);
        let edit = read.window_edit();
        // A path is typed on the path keyboard, an xpub on the text one.
        let keyboard = if self.typing == Some(Typing::Path) {
            faraday_organisms::KeyKind::Path
        } else {
            faraday_organisms::KeyKind::Text
        };
        vec![
            Block::Field(faraday_organisms::FieldModel {
                keys: faraday_organisms::KeyFn::new(
                    faraday_organisms::Typing::Public(faraday_organisms::PublicField::Path),
                    |t| FlowPress::Own(Press::FieldKey(t)),
                )
                .of(keyboard)
                .placed(|p| {
                    FlowPress::Own(Press::FieldAt(faraday_text_field::Press::placed(
                        p.to, p.double, p.drag,
                    )))
                }),
                edit: Some(faraday_organisms::FieldEdit {
                    first: read.first(),
                    caret: edit.caret,
                    anchor: edit.anchor,
                }),
                label: Some(Shown::plain(label)),
                text: Shown::made(Text::of(read.window())),
                focused: true,
                error: self.field_note.as_ref().map(|why| {
                    Shown::made(match not_read_line(why, s) {
                        Line::Fixed(t) => Text::of(t),
                        Line::Filled(t) => t,
                    })
                }),
                offered: Offered::Yes(FlowPress::Own(Press::FieldAt(
                    faraday_text_field::Press::Field,
                ))),
            }),
            Block::Buttons(vec![button(
                self,
                view,
                take,
                Style::Filled,
                Press::UseTyped,
                false,
            )]),
        ]
    }

    /// The Check card: how the wallet was made, its descriptor's summary row, its first receive
    /// addresses, and I have nothing to compare beside the container's It matches.
    fn check_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let Some(made) = self.made.as_ref() else {
            return vec![Block::Heading(Shown::plain(s.restore_make_the_wallet))];
        };
        // The line names the account where the kind's path has one, the path alone otherwise.
        let shown = self
            .account_shown()
            .filter(|_| self.kind.has_account() || self.custom.is_some());
        let account = Text::formatted(format_args!("{}", shown.unwrap_or(0)));
        let line = if shown.is_some() {
            Text::fill(
                s.restore_made_from_seed,
                &[self.kind.name(s), account.as_str(), made.path.as_str()],
            )
        } else {
            Text::fill(
                s.restore_made_from_seed_path,
                &[self.kind.name(s), made.path.as_str()],
            )
        };
        // A described wallet is its description's: no line says how the seeds alone made it.
        let mut blocks = if self.described.is_some() {
            Vec::new()
        } else {
            vec![Block::Heading(Shown::made(line))]
        };
        if let Some(w) = view.session.wallet(made.wallet) {
            // The descriptor as its summary row, which opens the wallet's code (DESIGN §4.5).
            blocks.push(faraday_present::descriptor_row(
                w,
                s,
                gate(self, view, Press::Descriptor),
            ));
        }
        if !made.addresses.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.restore_first_addresses)));
            for a in &made.addresses {
                blocks.push(Block::Address(
                    faraday_organisms::AddressModel {
                        label: Shown::plain(""),
                        address: Shown::made(a.clone()),
                    },
                    Offered::No,
                ));
            }
        }
        blocks.push(Block::Buttons(vec![button(
            self,
            view,
            s.restore_nothing_to_compare,
            Style::Text,
            Press::NothingToCompare,
            false,
        )]));
        blocks
    }

    /// The Done card: the wallet's name; its ways on are the template's (`ShowFlow::ways_on`).
    fn done_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let Some(made) = self.made.as_ref() else {
            return vec![Block::Heading(Shown::plain(s.restore_make_the_wallet))];
        };
        let mut blocks = Vec::new();
        if let Some(w) = view.session.wallet(made.wallet) {
            blocks.push(Block::Fact {
                label: Shown::plain(s.restore_sources_wallet),
                value: Shown::made(Text::of(w.name.as_str())),
                mono: false,
            });
        }
        blocks
    }

    /// The Seeds card: a row for each slot, the open one under the ways that fill it.
    fn seeds_card<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        // A single key's Account row stands at the head of Keys.
        let mut blocks = if self.kind.multi() {
            Vec::new()
        } else {
            self.account_blocks(view, s)
        };
        blocks.extend(self.path_blocks(view, s));
        if let Some(d) = self.described.as_ref() {
            blocks.extend(self.described_slots(d, view, s));
        } else {
            self.seed_slots(view, s, &mut blocks);
        }
        blocks
    }

    /// The slots of a wallet made from the seeds: a row for each filled slot, the ways in and Its
    /// xpub while one is empty, and a row for each empty one.
    fn seed_slots<'s>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
        blocks: &mut Vec<Block<'s, Pressed>>,
    ) {
        let (here, all) = self.filled();
        let row = |k: usize, fp: Option<Fingerprint>, line: &'static str| RowModel {
            headline: Shown::made(match fp {
                Some(fp) => Text::formatted(format_args!("{}  {fp}", k + 1)),
                None => Text::formatted(format_args!("{}", k + 1)),
            }),
            supporting: Shown::plain(line),
            trailing: None,
            offered: Offered::No,
            chosen: false,
            whole: false,
            chevron: false,
        };
        // A seed is here; a cosigner's key is its xpub.
        let filled: Vec<RowModel<'s, Pressed>> = self
            .taken
            .iter()
            .map(|fp| (*fp, s.restore_seeds_here))
            .chain(
                self.xpubs
                    .iter()
                    .map(|c| (c.fingerprint, s.restore_seeds_its_xpub)),
            )
            .enumerate()
            .map(|(k, (fp, line))| row(k, Some(fp), line))
            .collect();
        if !filled.is_empty() {
            blocks.push(Block::Rows(filled));
        }
        if here < all {
            blocks.push(self.ways());
            // A multisig's open slot takes a cosigner's key instead: Its xpub.
            if self.takes_xpub() {
                blocks.push(Block::Buttons(vec![
                    button(
                        self,
                        view,
                        s.restore_seeds_its_xpub,
                        Style::Text,
                        Press::ItsXpub,
                        false,
                    ),
                    button(
                        self,
                        view,
                        s.create_type_xpub,
                        Style::Text,
                        Press::TypeXpub,
                        false,
                    ),
                ]));
                if self.typing == Some(Typing::Xpub) {
                    blocks.extend(self.field_blocks(
                        view,
                        s,
                        (s.create_type_xpub, s.create_use_xpub),
                    ));
                }
            }
            blocks.push(Block::Rows(
                (here..all)
                    .map(|k| row(k, None, s.restore_seeds_empty))
                    .collect(),
            ));
        }
    }
}

impl Restore {
    /// A described wallet's slots: a row for each key, "Key k of the wallet" with what it holds
    /// and its fingerprint, a slot Not here pressed to open it again; then, while a slot is
    /// empty, the ways in and Not here.
    fn described_slots<'s>(
        &self,
        d: &crate::state::Described,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, Pressed>> {
        let rows = d
            .slots
            .iter()
            .zip(&d.marks)
            .enumerate()
            .map(|(k, (slot, mark))| {
                let at = u8::try_from(k).unwrap_or(u8::MAX);
                RowModel {
                    headline: Shown::made(Text::fill(
                        s.restore_seeds_key_number,
                        &[&Text::num(k as u64 + 1)],
                    )),
                    supporting: Shown::plain(match mark {
                        Mark::Seed => s.restore_seeds_here,
                        Mark::Away => s.restore_seeds_not_here,
                        Mark::Empty => s.restore_seeds_empty,
                    }),
                    trailing: Some((
                        Shown::made(faraday_organisms::fp_text(slot.fingerprint.0)),
                        faraday_organisms::Role::OnSurfaceVariant.paint(),
                    )),
                    offered: match mark {
                        Mark::Away => gate(self, view, Press::Reopen(at)),
                        Mark::Seed | Mark::Empty => Offered::No,
                    },
                    chosen: false,
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        let mut blocks = vec![Block::Rows(rows)];
        if d.marks.contains(&Mark::Empty) {
            blocks.push(self.ways());
            blocks.push(Block::Buttons(vec![button(
                self,
                view,
                s.restore_seeds_not_here,
                Style::Text,
                Press::NotHere,
                false,
            )]));
        }
        blocks
    }
}

use crate::Kind;

impl ShowFlow for Restore {
    type Press = Press;

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            // With the wallet waiting for the person's confirmation, Continue confirms it.
            Step::Seeds if self.confirm.is_some() => s.restore_continue,
            Step::Seeds => s.restore_seeds_make,
            Step::Check => s.restore_it_matches_record,
            Step::Kind | Step::Quorum | Step::Description | Step::Done => s.restore_continue,
        }
    }

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            Step::Kind => s.app_kind,
            Step::Quorum => s.app_quorum,
            Step::Description => s.app_description,
            Step::Seeds => s.app_keys,
            Step::Check => s.app_check,
            Step::Done => s.app_done,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        let num = |n: u64| Text::num(n);
        // A row's value, with the account where the path has one and it is not 0 (WALLETS §11,
        // "2 of 3 · account 1").
        let at = |value: Text, account: Option<u32>| match account {
            Some(account) if account != 0 => Text::fill(
                s.restore_with_account,
                &[value.as_str(), &num(u64::from(account))],
            ),
            _ => value,
        };
        ChoiceLine::plain(match a {
            Answer::Kind(kind) => Line::Fixed(kind.name(s)),
            Answer::Quorum { m, n, account } => Line::Filled(at(
                Text::fill(
                    s.restore_threshold,
                    &[&num(u64::from(*m)), &num(u64::from(*n))],
                ),
                *account,
            )),
            Answer::NoDescription => Line::Fixed(s.restore_none),
            Answer::Described => Line::Fixed(s.descriptor_row_descriptor),
            Answer::Filled { here, all } => Line::Filled(Text::fill(
                s.restore_of_filled,
                &[&num(u64::from(*here)), &num(u64::from(*all))],
            )),
            Answer::FilledAt { here, all, account } => Line::Filled(at(
                Text::fill(
                    s.restore_of_filled,
                    &[&num(u64::from(*here)), &num(u64::from(*all))],
                ),
                *account,
            )),
            Answer::Checked(true) => Line::Fixed(s.restore_it_matches),
            Answer::Checked(false) => Line::Fixed(s.restore_nothing_to_compare),
        })
    }

    /// The Done card's ways on: Back up this wallet, make another, or the Wallets tab; the
    /// template draws them, all secondary.
    fn ways_on(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> Vec<(&'static str, Press)> {
        let s = show.strings();
        if at != Step::Done || self.made.is_none() {
            return Vec::new();
        }
        vec![
            (s.restore_back_up_button, Press::Then(Then::BackUp)),
            (s.restore_another_wallet, Press::Then(Then::Another)),
            (s.restore_wallets, Press::Then(Then::Wallets)),
        ]
    }

    /// The Coldcard export of two accounts Files' Load the wallet read: the template places the
    /// account sheet over the card; a choice loads that account, Cancel neither.
    fn account_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<faraday_present::AccountLine<'_, Press>> {
        Some(faraday_present::AccountLine {
            ask: self.account_ask.as_ref()?,
            choose: Press::Which,
            cancel: Press::WhichNot,
        })
    }

    /// What the step could not do: a slot's refusal, a custom path that is not one (it says why in
    /// place of Make the wallet) or the make's own refusal; the template stands it at the foot.
    fn failure(&self, _view: &View<'_>, show: &Show<'_>) -> Option<Line> {
        let s = show.strings();
        match self.at {
            Step::Seeds => {
                if let Some(why) = self.problem {
                    return Some(Line::Fixed(slot_text(why, s)));
                }
                if self.custom.as_ref().is_some_and(|c| c.path.is_none()) {
                    return Some(Line::Filled(refusal_text(&Refusal::Path, s)));
                }
                self.failed
                    .as_ref()
                    .map(|why| Line::Filled(refusal_text(why, s)))
            }
            Step::Check => self
                .failed
                .as_ref()
                .map(|why| Line::Filled(refusal_text(why, s))),
            Step::Kind | Step::Quorum | Step::Description | Step::Done => None,
        }
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Kind => self.kind_card(view, s),
            Step::Quorum => self.quorum_card(view, s),
            Step::Description => self.description_card(view, s),
            Step::Seeds => self.seeds_card(view, s),
            Step::Check => self.check_card(view, s),
            Step::Done => self.done_card(view, s),
        })
    }
}

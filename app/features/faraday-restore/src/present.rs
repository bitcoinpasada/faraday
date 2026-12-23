use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::KeyView;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, Look, Offered, RowModel, Shown, StepperModel, Style,
};
use faraday_present::key_block::over_addresses;
use faraday_present::vault_first;
use faraday_present::{ChoiceLine, FlowPress, KeyLine, PickDecl, PickTake, ShowFlow};
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_ways_in::{Opening, SlotRefusal, Way};

use crate::msg::{Count, Then};
use crate::state::{Mark, Typing};
use crate::vault_sheets::{FromVaults, Tie};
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
        Refusal::Vault(why) => vault_first::words(*why, s),
        Refusal::VaultUnanswered => Text::of(s.create_not_answered),
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        Line::Filled(refusal_text(self, show.strings()))
    }
}

impl Refused for Refusal {}

impl Worded for crate::Added {
    fn words(&self, show: &Show<'_>) -> Line {
        Line::Filled(faraday_present::confirm::added_words(
            show.strings(),
            self.0.as_str(),
            self.1,
        ))
    }
}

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
/// Two wallets the sheets make, each by its name; where they have one name, by its keys too, and
/// where those are the same by its checksum. With what ends it, where opening one vault does.
fn two_wallets(tie: &Tie, s: &Strings) -> Text {
    let name = |told: &crate::vault_sheets::Told| {
        if told.name.is_empty() {
            Text::of(s.wallet_default_name)
        } else {
            told.name.clone()
        }
    };
    let (one, other) = (name(&tie.one), name(&tie.other));
    let (one, other) = if one != other {
        (one, other)
    } else if tie.one.keys != tie.other.keys {
        let with =
            |keys: &Text| Text::formatted(format_args!("{} ({})", one.as_str(), keys.as_str()));
        (with(&tie.one.keys), with(&tie.other.keys))
    } else {
        let with =
            |sum: &Text| Text::formatted(format_args!("{} (#{})", one.as_str(), sum.as_str()));
        (with(&tie.one.checksum), with(&tie.other.checksum))
    };
    let mut out = Text::fill(s.restore_two_wallets, &[&one, &other]);
    if tie.one_vault_ends {
        out.push(' ');
        out.push_str(s.restore_two_wallets_vault);
    }
    out
}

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
    fn kind_card<'s>(&self, view: &View<'_>, show: &Show<'_>) -> Vec<Block<'s, Pressed>> {
        let s = show.strings();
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
        blocks.extend(self.scan_blocks(view, show));
        blocks
    }

    /// I have the descriptor: its Scan it, and Copy files in from a stick.
    fn scan_blocks<'s>(&self, view: &View<'_>, show: &Show<'_>) -> Vec<Block<'s, Pressed>> {
        let s = show.strings();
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
            faraday_present::stick_way::copy_in(
                view,
                show,
                FlowPress::Own(Press::Stick),
                FlowPress::Own(Press::Lock),
            ),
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
    fn description_card<'s>(&self, view: &View<'_>, show: &Show<'_>) -> Vec<Block<'s, Pressed>> {
        let s = show.strings();
        let (label, style) = if self.kind.multi() {
            (s.restore_description_i, Style::Tonal)
        } else {
            (s.restore_description_i_have, Style::Filled)
        };
        let mut blocks = Vec::new();
        // Pieces of a description in hand that do not say all of it: how many keys, of how many.
        // The keys an open vault's share sheets know of the same wallet count with them.
        let keys: Vec<&str> = match &self.from_vaults {
            FromVaults::Short(known) => known.iter().map(Text::as_str).collect(),
            _ => self.pieces.keys().iter().map(|k| k.fingerprint()).collect(),
        };
        if !keys.is_empty() {
            let have = keys.join(" ");
            let of = self.pieces.quorum().map_or(keys.len(), |(_, n)| n);
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.restore_description_progress,
                &[&Text::num(keys.len() as u64), &Text::num(of as u64), &have],
            ))));
        }
        blocks.extend(self.scan_blocks(view, show));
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
    /// Other forms with its rows. Scan, which `main` draws here too, is not drawn yet: the
    /// form that opens for the slot has its own.
    fn ways<'s>(&self) -> Block<'s, Pressed> {
        Block::Part(Organism::WaysIn(faraday_present::ways_model(
            &faraday_present::Ways {
                opening: Opening::RestoreSlot,
                to: |p| FlowPress::Own(Press::Ways(p)),
                drawn: |w| matches!(w, Way::Form(_)),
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
        let held = view.session.wallet(made.wallet).is_some_and(|w| {
            faraday_kernel::session::wallet_need(
                w,
                view.session.waiting(),
                &faraday_kernel::session::held_fingerprints(view.session),
            ) == Some(faraday_kernel::session::Need::NotBackedUp)
        });
        if !made.addresses.is_empty() && held {
            // A key made here whose backup is not written: no address stands for it.
            blocks.push(Block::Heading(Shown::plain(s.restore_first_addresses)));
            blocks.push(Block::Caution(CautionModel {
                text: Shown::plain(s.glance_back_up_before),
                size: CautionSize::Body,
            }));
        } else if !made.addresses.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.restore_first_addresses)));
            if let Some(w) = view.session.wallet(made.wallet) {
                blocks.extend(over_addresses(view, w, s));
            }
            for a in &made.addresses {
                blocks.push(Block::Address(
                    faraday_organisms::AddressModel {
                        label: Shown::plain(""),
                        address: Shown::made(a.clone()),
                        mark: None,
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

    /// The Done card: the wallet restored, by its name, what it was restored from and, where no
    /// open vault keeps its plan, that its backup is not recorded here; its ways on are the template's (`ShowFlow::ways_on`).
    fn done_card<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        let Some(made) = self.made.as_ref() else {
            return vec![Block::Heading(Shown::plain(s.restore_make_the_wallet))];
        };
        let mut blocks = Vec::new();
        if let Some(w) = view.session.wallet(made.wallet) {
            let name = faraday_present::pick::wallet_name(w, s);
            blocks.push(Block::Good(CautionModel {
                text: Shown::made(Text::fill(s.wallet_done_restored, &[name.as_str()])),
                size: CautionSize::Body,
            }));
        }
        blocks.push(Block::Fact {
            label: Shown::plain(s.wallet_done_restored_from),
            value: Shown::plain(if self.described.is_some() {
                s.wallet_done_from_description
            } else {
                s.wallet_done_from_seeds
            }),
            mono: false,
        });
        // Its paper backup exists: only the app's record of it is missing, unless an open vault
        // keeps the wallet's plan.
        if view.vaults.kept_plan(made.wallet).is_none() {
            blocks.push(Block::Fact {
                label: Shown::plain(s.create_backup),
                value: Shown::plain(s.wallet_done_not_recorded),
                mono: false,
            });
        }
        blocks
    }

    /// The Seeds card: the Account and path rows, then, while a slot is empty, what answers its
    /// question: the ways in, Its xpub for a multisig's cosigner, or Not here for a described
    /// wallet's key. The slots filled are rows of Your choices under Keys and the keys held are
    /// the pick beneath them (F351): the card lists neither.
    fn seeds_card<'s>(&self, view: &View<'_>, s: &'static Strings) -> Vec<Block<'s, Pressed>> {
        // A single key's Account row stands at the head of Keys.
        let mut blocks = if self.kind.multi() {
            Vec::new()
        } else {
            self.account_blocks(view, s)
        };
        blocks.extend(self.path_blocks(view, s));
        let Some(k) = self.asked_slot() else {
            return blocks;
        };
        // Your choices' pick asks the question over the keys it lists; with none, the card asks it.
        if !lists_a_key(view) {
            blocks.push(Block::Heading(Shown::made(where_from(k, s))));
        }
        if let Some(d) = self.described.as_ref() {
            // The key the description names for the slot: its fingerprint.
            if let Some(slot) = d.slots.get(k) {
                blocks.push(Block::Fact {
                    label: Shown::made(Text::fill(
                        s.restore_seeds_key_number,
                        &[&Text::num(k as u64 + 1)],
                    )),
                    value: Shown::made(faraday_organisms::fp_text(slot.fingerprint.0)),
                    mono: true,
                });
            }
            blocks.push(self.ways());
            blocks.push(Block::Buttons(vec![button(
                self,
                view,
                s.restore_seeds_not_here,
                Style::Text,
                Press::NotHere,
                false,
            )]));
            return blocks;
        }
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
                blocks.extend(self.field_blocks(view, s, (s.create_type_xpub, s.create_use_xpub)));
            }
        }
        blocks
    }

    /// The slot Keys asks about, counted from 0: a described wallet's first empty slot, else the
    /// next one to fill; none once every slot is filled.
    fn asked_slot(&self) -> Option<usize> {
        match &self.described {
            Some(d) => d.marks.iter().position(|m| *m == Mark::Empty),
            None => {
                let (here, all) = self.filled();
                (here < all).then_some(here)
            }
        }
    }

    /// What the pick takes of a key the session holds: a press that fills the open slot with it,
    /// or the row dimmed with why not (a slot holds it already, or the description has no such
    /// key).
    fn pick_take(&self, key: &KeyView<'_>, s: &'static Strings) -> PickTake<Press> {
        let fp = key.fingerprint;
        let take = PickTake::of(false, Press::Loaded(fp));
        let holds = match &self.described {
            Some(d) => d
                .slots
                .iter()
                .zip(&d.marks)
                .position(|(slot, mark)| slot.fingerprint == fp && *mark == Mark::Seed),
            None => self.taken.iter().position(|t| *t == fp),
        };
        if let Some(at) = holds {
            let slot = Text::fill(s.create_slot_mark, &[&Text::num(at as u64 + 1)]);
            return take.refused(Text::fill(s.restore_seeds_here_n, &[slot.as_str()]));
        }
        match self.wants().refusal(fp, None) {
            Some(why) => take.refused(Text::of(slot_text(why, s))),
            None => take,
        }
    }
}

/// The question Keys asks of slot `k`, counted from 0: "Where does Key 2 come from?".
fn where_from(k: usize, s: &'static Strings) -> Text {
    Text::fill(s.restore_where_from, &[&Text::num(k as u64 + 1)])
}

/// Whether the pick lists a key: the session holds one.
fn lists_a_key(view: &View<'_>) -> bool {
    !view.session.key_ids().is_empty()
}

use crate::Kind;

impl ShowFlow for Restore {
    type Press = Press;

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Seeds => s.restore_seeds_make,
            Step::Check => s.restore_it_matches_record,
            Step::Vault | Step::Kind | Step::Quorum | Step::Description | Step::Done => {
                s.restore_continue
            }
        }
    }

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match step {
            Step::Vault => s.vault_first_title,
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
            Answer::Vault(v) => vault_first::choice(v, s),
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

    /// The wallet confirmation sheet over Keys while the session holds the wallet for it (F254):
    /// the template places it; its hold adds the wallet and Cancel leaves it unadded.
    fn confirm_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<faraday_present::ConfirmLine<'_, Press>> {
        let standing = self.confirm.as_ref()?;
        Some(standing.line(Press::Confirm, Press::Decline, |i| {
            Press::Tick(u8::try_from(i).unwrap_or(u8::MAX))
        }))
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

    /// What the step could not do: two wallets the sheets make, a slot's refusal, a custom path that is not one (it says why in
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
            // What the open vaults' sheets came to, for as long as it holds.
            Step::Description => match &self.from_vaults {
                FromVaults::Two(tie) => Some(Line::Filled(two_wallets(tie, s))),
                FromVaults::NotTaken(why) => Some(not_read_line(why, s)),
                FromVaults::Nothing | FromVaults::Short(_) | FromVaults::Whole(_) => None,
            },
            Step::Vault | Step::Kind | Step::Quorum | Step::Done => None,
        }
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            // The shared part draws the question and its answers, each through Restore's gate.
            Step::Vault => self
                .vault
                .blocks(view, s, |p| gate(self, view, Press::Vault(p))),
            Step::Kind => self.kind_card(view, show),
            Step::Quorum => self.quorum_card(view, s),
            Step::Description => self.description_card(view, show),
            Step::Seeds => self.seeds_card(view, s),
            Step::Check => self.check_card(view, s),
            Step::Done => self.done_card(view, s),
        })
    }

    /// Keys' question for its open slot, "Where does Key n come from?", over the keys the
    /// session holds (F351): a press fills the slot. Asked while the wallet is not made and a
    /// slot is empty.
    fn pick<'s>(
        &'s self,
        at: Step,
        _view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, Press>> {
        if at != Step::Seeds || self.made.is_some() {
            return None;
        }
        let k = self.asked_slot()?;
        let s = show.strings();
        Some(
            PickDecl::asking(Line::Filled(where_from(k, s)))
                .keys(move |_, key| [self.pick_take(key, s)]),
        )
    }

    /// Keys' slots filled, each a row under Keys in Your choices: "Key 1", its fingerprint and the
    /// key's name, Its xpub for a cosigner's, Not here for a described key whose seed is elsewhere,
    /// whose row opens the slot again while Keys is open and the wallet not made.
    fn rows_under(&self, step: Step, view: &View<'_>, show: &Show<'_>) -> Vec<KeyLine<Press>> {
        if step != Step::Seeds {
            return Vec::new();
        }
        let s = show.strings();
        let keys = view.session.keys();
        let named = |fp: Fingerprint| {
            Line::Filled(
                keys.position(fp)
                    .and_then(|p| keys.info(p))
                    .map(|k| k.display_name())
                    .unwrap_or_default(),
            )
        };
        let line = |k: usize, fp: Fingerprint, said: Line, press: Option<Press>| KeyLine {
            fingerprint: Line::Filled(faraday_organisms::fp_text(fp.0)),
            name: said,
            mark: Some(Line::Filled(Text::fill(
                s.create_slot_mark,
                &[&Text::num(k as u64 + 1)],
            ))),
            press,
        };
        let reopens = self.at == Step::Seeds && self.made.is_none();
        match &self.described {
            Some(d) => d
                .slots
                .iter()
                .zip(&d.marks)
                .enumerate()
                .filter_map(|(k, (slot, mark))| match mark {
                    Mark::Empty => None,
                    Mark::Seed => Some(line(k, slot.fingerprint, named(slot.fingerprint), None)),
                    Mark::Away => Some(line(
                        k,
                        slot.fingerprint,
                        Line::Fixed(s.restore_seeds_not_here),
                        reopens.then_some(Press::Reopen(u8::try_from(k).unwrap_or(u8::MAX))),
                    )),
                })
                .collect(),
            // The seeds taken, then the cosigners' keys, as the slots were filled.
            None => self
                .taken
                .iter()
                .map(|fp| (*fp, named(*fp)))
                .chain(
                    self.xpubs
                        .iter()
                        .map(|c| (c.fingerprint, Line::Fixed(s.restore_seeds_its_xpub))),
                )
                .enumerate()
                .map(|(k, (fp, said))| line(k, fp, said, None))
                .collect(),
        }
    }
}

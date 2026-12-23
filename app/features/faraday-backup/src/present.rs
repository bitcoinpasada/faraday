use faraday_kernel::medium::Words;
use faraday_kernel::vaults::{Gap, Need, Part, Unread};
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::board::BoardModel;
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{ButtonModel, Offered, RevealForm, RowModel, Shown, Style};
use faraday_plan::Item;
use faraday_present::kef_options::Problem;
use faraday_present::vault_put::string_letter;
use faraday_present::{ChipLine, ChoiceLine, FlowPress, LeadLine, ShowFlow, board};
use faraday_strings::EN;
use faraday_text::{Text, text};

use crate::board::BoardView;
use crate::checklist::{Kind, Row, Title};
use crate::codex32::C32Onward;
use crate::kef::KefOnward;
use crate::state::Stage;
use crate::{Answer, BackUp, ItemState, KeepPress, PlainPress, Press, Refusal, Step};

/// An item's title, in words.
pub(crate) fn title_text(t: &Title) -> Text {
    let n = Text::num(t.n as u64);
    let one = |template: &str| Text::fill(template, &[t.names.as_str()]);
    match t.kind {
        Kind::Templates => Text::fill(
            EN.item_title_print_blank,
            &[
                n.as_str(),
                if t.n == 1 {
                    EN.item_title_template_inline
                } else {
                    EN.item_title_templates
                },
            ],
        ),
        Kind::Copy => one(EN.item_title_copy_seed),
        Kind::Codex32 => one(EN.c32_item_title),
        Kind::Parts => one(EN.item_title_parts),
        Kind::Passphrase => one(EN.item_title_passphrase),
        Kind::KefCode => one(EN.item_title_kef),
        Kind::Vault if t.names.is_empty() => Text::fill(EN.item_title_vault_number, &[n.as_str()]),
        Kind::Vault => Text::fill(EN.item_title_vault, &[n.as_str(), t.names.as_str()]),
        Kind::SeedFiles => Text::of(EN.item_title_the_seeds),
        Kind::Shares => Text::of(EN.item_title_the_shares),
        Kind::Wallet => Text::of(EN.item_title_the_wallet),
        Kind::PublicFiles => Text::of(EN.item_title_the_public),
        Kind::ShowDescriptor => Text::of(EN.item_title_show_descriptor),
        Kind::Envelopes => Text::of(EN.item_title_one_envelope),
        Kind::Sticks => Text::of(EN.medium_write_to_sticks),
        Kind::SticksCards => Text::of(EN.medium_write_to_cards_or_sticks),
    }
}

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match self {
            Refusal::NoWallet => Line::Fixed(EN.backup_wallet_not_loaded),
            Refusal::NotListed => Line::Fixed(EN.backup_item_not_listed),
            Refusal::Waits(title) => {
                Line::Filled(Text::fill(EN.backup_after, &[title_text(title).as_str()]))
            }
            Refusal::NotDone => Line::Fixed(EN.backup_item_not_done),
            Refusal::ItemsLeft => Line::Fixed(EN.backup_items_left),
            Refusal::KeptNowhere(line) => Line::Filled(line.clone()),
            Refusal::FileNotWritten(file) => {
                Line::Filled(Text::fill(EN.backup_file_not_written, &[file.as_str()]))
            }
            Refusal::FileNotMade(file) => {
                Line::Filled(Text::fill(EN.backup_file_not_made, &[file.as_str()]))
            }
            Refusal::StringNotHere(share, set) => Line::Filled(Text::fill(
                EN.c32_vault_missing,
                &[share.as_str(), set.as_str()],
            )),
            Refusal::FileNeedsKey(file) => {
                Line::Filled(Text::fill(EN.backup_file_needs_key, &[file.as_str()]))
            }
            Refusal::EmptyStick => Line::Fixed(EN.backup_stick_holds_nothing),
            Refusal::EmptyVault => Line::Fixed(EN.backup_vault_holds_nothing),
            Refusal::NoMoreOldParts => Line::Fixed(EN.paper_old_too_many),
            Refusal::NoWordsToSplit => Line::Fixed(EN.paper_no_words_to_split),
            Refusal::SetNotOnPlan => Line::Fixed(EN.paper_set_not_on_plan),
            Refusal::SetNotRecorded => Line::Fixed(EN.paper_set_not_recorded),
            Refusal::KeyNotLoaded => Line::Fixed(EN.message_key_not_held),
            Refusal::PartsEnglishOnly => Line::Fixed(EN.convert_not_given),
            Refusal::NoRandomness => Line::Fixed(EN.no_randomness),
            Refusal::FilesAfterLock => Line::Fixed(EN.backup_flow_files_after_lock),
            Refusal::Practice => Line::Fixed(EN.practice_refused),
            Refusal::SetNeedsVault => Line::Fixed(EN.c32_set_needs_vault),
            Refusal::OtherKeyOrder => Line::Fixed(EN.plan_store_other_key_order),
            Refusal::StringDiffers => Line::Fixed(EN.c32_not_the_keys),
            Refusal::PlansDiffer => Line::Fixed(EN.backup_plans_differ),
            Refusal::UnlockFirst => Line::Fixed(EN.backup_flow_unlock_first),
            Refusal::PastLock => Line::Fixed(EN.backup_flow_past_lock),
            Refusal::VaultLacks(v) => {
                Line::Filled(Text::fill(EN.backup_vault_lacks, &[&*text!("{}", v + 1)]))
            }
            Refusal::VaultTaken(v) => {
                Line::Filled(Text::fill(EN.backup_vault_taken, &[&*text!("{}", v + 1)]))
            }
            Refusal::VaultHoldsAnothers(into) => {
                Line::Filled(Text::fill(EN.vault_item_holds_another, &[into.as_str()]))
            }
            Refusal::VaultHolds(v) => {
                Line::Filled(Text::fill(EN.backup_vault_holds, &[&*text!("{}", v + 1)]))
            }
            Refusal::PlanNotSaved(why) => Line::Filled(plan_refusal_words(*why)),
            Refusal::NoVaultOpen => Line::Fixed(EN.vault_no_vault_is_open),
            Refusal::VaultNotSaved(r) => Line::Filled(Text::fill(
                EN.backup_vault_not_saved,
                &[r.vault.as_str(), save_refusal_words(r.why, _show).as_str()],
            )),
            Refusal::KefPassphrasesDiffer => Line::Fixed(EN.pass_pair_differ),
            Refusal::KefPassphrase => Line::Fixed(EN.kef_refuse_passphrase),
            Refusal::KefCheckEmpty => Line::Fixed(EN.seed_read_type_passphrase),
            Refusal::SeedNotShown => Line::Fixed(EN.quick_show_first),
            Refusal::KefOptions(why) => Line::Fixed(match why {
                Problem::Count => EN.kef_refuse_count,
                Problem::Id => EN.kef_refuse_id,
                Problem::Version => EN.kef_refuse_version,
            }),
            Refusal::KefNotOffered => Line::Fixed(EN.kef_not_offered),
        }
    }
}

impl Refused for Refusal {}

pub(crate) type Press2 = FlowPress<Step, Press>;

/// A row of the checklist: its title; under it what it waits for, or Done once it is.
fn row<'s>(
    r: &'s Row,
    waits: Option<&Text>,
    reachable: bool,
    status: Option<&'static str>,
) -> RowModel<'s, Press2> {
    let supporting = match (r.done, waits) {
        (true, _) => Shown::plain(EN.backup_done),
        (false, Some(first)) if !reachable => {
            Shown::made(Text::fill(EN.backup_after, &[first.as_str()]))
        }
        (false, _) => Shown::plain(status.unwrap_or("")),
    };
    RowModel {
        headline: Shown::made(title_text(&r.title)),
        supporting,
        trailing: None,
        // An item waiting for one before it takes no press.
        offered: if reachable {
            Offered::Yes(FlowPress::Own(Press::Open(r.item)))
        } else {
            Offered::No
        },
        chosen: false,
        whole: false,
        chevron: reachable,
    }
}

impl ShowFlow for BackUp {
    type Press = Press;

    /// The quick paper backup's screens each a face of their own, the board another: Make a backup
    /// plan opens the board at its top, as a new plan opens it (`docs/BACKUP-FLOW.md` §19.3).
    fn face(&self, _at: Step) -> u16 {
        self.quick_face()
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        if let Some(label) = self.quick_label(at) {
            return label;
        }
        let s = show.strings();
        match at {
            Step::Plan => s.plan_make_the_checklist,
            Step::Checklist => s.flow_done,
            Step::Item(_) if self.open_c32_onward() != C32Onward::Item => s.item_action_continue,
            Step::Item(_) if self.kef_onward() == Some(KefOnward::Make) => s.kef_form_make,
            Step::Item(_) if self.kef_onward() == Some(KefOnward::Check) => s.krux_check,
            Step::Item(Item::Sticks) => s.backup_flow_lock_and_write,
            Step::Item(Item::SeedFiles) if !self.item_done(Item::SeedFiles) => s.item_action_make,
            Step::Item(item @ (Item::Sheets | Item::PublicFiles)) if !self.item_done(item) => {
                match self.files_make(item) {
                    crate::files::Make::It => s.item_action_make,
                    crate::files::Make::Them => s.item_action_make_them,
                }
            }
            Step::Item(item) if self.copy_onward(item) => match self.open_copy() {
                Some(of) if self.copy().check(of).is_some() => s.item_action_compare,
                _ => s.item_action_check_my,
            },
            Step::Item(_) => match self
                .open_row()
                .and_then(|n| self.rows().get(n).map(|r| (n, r)))
            {
                Some((n, r))
                    if n + 1 == self.rows().len()
                        || (matches!(r.item, Item::Templates) && !r.done) =>
                {
                    s.item_action_done
                }
                _ => s.item_action_continue,
            },
        }
    }

    /// A vault item's Continue names the vault it saves into, while it is to do.
    fn onward_text(&self, at: Step, view: &View<'_>, _show: &Show<'_>) -> Option<Text> {
        let Step::Item(item @ Item::Vault(_)) = at else {
            return None;
        };
        let done = self
            .index_of(item)
            .and_then(|n| self.rows().get(n))
            .is_some_and(|r| r.done);
        let name = Self::vault_target_name(view).filter(|_| !done)?;
        Some(Text::fill(EN.item_action_save_into, &[name.as_str()]))
    }

    /// **Keep the words only** beside Check my copy, once the open copy item's SeedQR has had
    /// three scans without a match (`docs/WALLETS.md` §13).
    fn onward_beside(
        &self,
        at: Step,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<(&'static str, Press)> {
        match at {
            Step::Item(Item::Copy(_))
                if self.keep_words_at() == Some(crate::copy::KeepAt::Foot) =>
            {
                Some((EN.copy_check_keep_the_words, Press::CopyKeepWords))
            }
            _ => None,
        }
    }

    fn title(&self, s: Step, _show: &Show<'_>) -> Line {
        if let Some(title) = self.quick_title(s) {
            return title;
        }
        match s {
            Step::Plan | Step::Checklist => Line::Fixed(EN.backup_back_up_a_wallet),
            Step::Item(item) => match self.index_of(item).and_then(|n| self.rows().get(n)) {
                Some(r) => Line::Filled(title_text(&r.title)),
                None => Line::Fixed(EN.backup_back_up_a_wallet),
            },
        }
    }

    /// The wallet as a chip over the card where more than one is loaded; it only says, since the
    /// list of loaded wallets it opens is not built. From Create the card says what comes next.
    fn chip(&self, view: &View<'_>, _show: &Show<'_>) -> Option<ChipLine<Press>> {
        if self.after_create() || view.session.wallets().len() < 2 {
            return None;
        }
        let wallet = self.wallet().and_then(|id| view.session.wallet(id))?;
        Some(ChipLine {
            label: Line::Filled(Text::of(wallet.name.as_str())),
            press: None,
        })
    }

    /// The wallet as Your choices' first row, which only says.
    fn lead(&self, view: &View<'_>, _show: &Show<'_>) -> Option<LeadLine<Press>> {
        let wallet = self.wallet().and_then(|id| view.session.wallet(id))?;
        Some(LeadLine {
            title: Line::Fixed(EN.app_wallet),
            answer: Line::Filled(Text::of(wallet.name.as_str())),
            press: None,
        })
    }

    fn choice(&self, a: &Answer, _show: &Show<'_>) -> ChoiceLine {
        match a {
            Answer::Count { done, of } => ChoiceLine::plain(Line::Filled(Text::fill(
                EN.backup_items_done,
                &[
                    Text::num(*done as u64).as_str(),
                    Text::num(*of as u64).as_str(),
                ],
            ))),
            Answer::Item(ItemState::Done) => ChoiceLine::plain(Line::Fixed(EN.backup_done)),
            Answer::Item(ItemState::After(title)) => ChoiceLine::plain(Line::Filled(Text::fill(
                EN.backup_after,
                &[title_text(title).as_str()],
            ))),
            Answer::Item(ItemState::ToDo) => ChoiceLine::plain(Line::Fixed(EN.backup_to_do)),
        }
    }

    /// An item's card names the checklist as the step before it, whichever item it is.
    fn before(&self, at: Step, _steps: &[Step]) -> Option<Step> {
        // The quick paper backup's screens stand alone: Back leaves.
        if self.quick().is_some() {
            return None;
        }
        match at {
            Step::Item(_) => Some(Step::Checklist),
            Step::Plan | Step::Checklist => None,
        }
    }

    /// What the records of the seeds a vault item saves keep, asked before they are saved.
    fn keep_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<faraday_present::KeepLine<'_, Press>> {
        let k = self.keeping()?;
        Some(faraday_present::KeepLine {
            asks: &k.asks,
            into: k.into.clone(),
            tick: |i, n| Press::Keep(KeepPress::Tick(i, n)),
            save: Press::Keep(KeepPress::Save),
            cancel: Press::Keep(KeepPress::Cancel),
        })
    }

    /// A seed's file for a stick at a place, before it is let out unencrypted.
    fn plain_line(
        &self,
        view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<faraday_present::PlainLine<Press>> {
        let ask = self.plain_asked()?;
        let noun = faraday_kernel::medium::Words::of(&EN, view.facts.medium).noun();
        let place = self.old_place_name(ask.place);
        Some(faraday_present::PlainLine {
            plain: faraday_kernel::Plain {
                name: ask.name.clone(),
                on: Text::fill(EN.plain_stick_at, &[noun, place.as_str()]),
                keep: Text::of(noun),
                then: faraday_kernel::Then::Plan,
            },
            hold: Press::Plain(PlainPress::Hold),
            cancel: Press::Plain(PlainPress::Cancel),
        })
    }

    /// Whether to replace the strings a vault holds under the names of the plan's: a set made anew
    /// under its old identifier, whose strings do not go together with the old ones.
    fn question(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<faraday_present::Question<Press>> {
        let asked = self.replacing()?;
        let line = |&j: &usize| {
            let letter = faraday_present::vault_put::string_letter(j);
            Text::fill(EN.backup_replace_string, &[letter.as_str()])
        };
        Some(faraday_present::Question {
            head: Line::Filled(Text::fill(EN.backup_replace_title, &[asked.into.as_str()])),
            lines: asked.strings.iter().map(line).collect(),
            answers: vec![
                (EN.backup_replace_keep, Press::Replace(false)),
                (EN.backup_replace_yes, Press::Replace(true)),
            ],
            close: Press::Replace(false),
        })
    }

    /// Blank template's sheet on the quick paper backup, or the Krux code's Options.
    fn sheet<'s>(
        &'s self,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<faraday_present::FlowSheet<'s, Step, Press>> {
        self.quick_sheet(view)
            .or_else(|| self.kef_sheet(view, show.strings()))
    }

    /// The map of the backup under the rows, once the checklist stands: the plan card is the map
    /// itself.
    fn under<'s>(
        &'s self,
        view: &View<'s>,
        _show: &Show<'s>,
    ) -> Option<Content<'s, FlowPress<Step, Press>>> {
        if self.stage() != Stage::Checklist || self.quick().is_some() {
            return None;
        }
        let v = self.view()?;
        Some(Content(vec![Block::Part(Organism::Board(
            self.board_model(v, view),
        ))]))
    }

    fn card<'s>(
        &'s self,
        view: &View<'s>,
        _show: &Show<'s>,
    ) -> Content<'s, FlowPress<Step, Press>> {
        let Some(wallet) = self.wallet().and_then(|id| view.session.wallet(id)) else {
            return Content(Vec::new());
        };
        if let Some(quick) = self.quick_blocks(view, _show) {
            return quick;
        }
        let heading = Block::Heading(Shown::made(Text::fill(
            EN.backup_back_up,
            &[wallet.name.as_str()],
        )));
        match (self.stage(), self.open_row()) {
            (Stage::Plan, _) => {
                let mut blocks = vec![heading];
                // The board: the plan as it stands, drawn once the backup is begun.
                if let Some(v) = self.view() {
                    blocks.push(Block::Part(Organism::Board(self.board_model(v, view))));
                }
                Content(blocks)
            }
            (Stage::Checklist, None) => {
                let first = self
                    .waiting()
                    .and_then(|n| self.rows().get(n))
                    .map(|r| title_text(&r.title));
                let rows = self
                    .rows()
                    .iter()
                    .enumerate()
                    .map(|(i, r)| row(r, first.as_ref(), self.reachable(i), self.status(r.item)))
                    .collect();
                let mut blocks = vec![heading];
                if self.after_create() {
                    blocks.push(Block::Heading(Shown::plain(EN.backup_then_wallets)));
                }
                blocks.push(Block::Rows(rows));
                blocks.push(Block::Buttons(vec![ButtonModel {
                    label: Shown::plain(EN.backup_change_the_plan),
                    style: Style::Outlined,
                    offered: Offered::Yes(FlowPress::Own(Press::ChangePlan)),
                    chosen: false,
                    icon: None,
                }]));
                // Back up's paper sections: the kept old parts and shares (§17.26).
                blocks.extend(self.old_blocks(view));
                Content(blocks)
            }
            (Stage::Checklist, Some(n)) => {
                let Some(r) = self.rows().get(n) else {
                    return Content(vec![heading]);
                };
                let mut blocks = vec![Block::Heading(Shown::made(title_text(&r.title)))];
                // The string open is typed back before the item goes on.
                match r.item {
                    Item::Codex32(i) if self.codex().item(i).is_some_and(|s| s.at().is_some()) => {
                        blocks.extend(self.c32_blocks(i, r.item, view));
                    }
                    Item::Codex32(i) => blocks.extend(self.c32_blocks(i, r.item, view)),
                    Item::KefCode(i) => blocks.extend(self.kef_blocks(i, view, _show.strings())),
                    Item::Copy(_) | Item::Passphrase(_) => blocks.extend(self.copy_blocks(view)),
                    Item::Parts(i) => blocks.extend(self.parts_blocks(i, view)),
                    Item::Templates => blocks.extend(self.templates_blocks(view)),
                    Item::Envelopes => blocks.extend(self.envelope_blocks(view)),
                    Item::ShowDescriptor => blocks.extend(self.descriptor_blocks(r.done, view)),
                    Item::Vault(v) => blocks.extend(self.vault_blocks(v, r.done, view)),
                    Item::Sticks => blocks.extend(self.sticks_blocks(view)),
                    _ => {}
                }
                Content(blocks)
            }
        }
    }
}

impl BackUp {
    /// The board drawn from the view `v`, as the plan stage and beside the checklist show it.
    fn board_model<'s>(
        &'s self,
        v: &'s BoardView,
        view: &View<'_>,
    ) -> BoardModel<'s, FlowPress<Step, Press>> {
        board::model(
            v,
            self.board(),
            Some(&self.naming(view)),
            &board::Presses {
                board: |p| FlowPress::Own(Press::Board(Box::new(p))),
                passphrase: Some(|| FlowPress::Own(Press::AddPassphrase)),
            },
        )
    }
}

impl crate::BackUp {
    /// A vault item's body (`docs/BACKUP-FLOW.md` §10.2): the vault it saves into, then a row for
    /// each seed (with its passphrase where the plan keeps it there), the wallet's description
    /// and the copy of the plan, each Done once Save into wrote it; a vault left out of keeping
    /// the plan says so. Draws only through the content's heading and rows.
    fn vault_blocks<'s>(&'s self, v: usize, done: bool, view: &View<'s>) -> Vec<Block<'s, Press2>> {
        let head = match Self::vault_target_name(view) {
            Some(name) => Shown::made(Text::fill(EN.vault_item_into, &[name.as_str()])),
            None => Shown::plain(EN.vault_item_into_vault),
        };
        let line = |headline: Shown<'s>, supporting: &'static str| RowModel {
            headline,
            supporting: Shown::plain(supporting),
            trailing: None,
            offered: Offered::No,
            chosen: false,
            whole: false,
            chevron: false,
        };
        let needs = self.want(v);
        let mut rows: Vec<RowModel<'s, Press2>> = needs
            .iter()
            .map(|n| line(self.part_shown(n), if done { EN.backup_done } else { "" }))
            .collect();
        if !needs.iter().any(|n| n.part == Part::Plan) {
            rows.push(line(Shown::plain(EN.vault_item_plan_not_kept), ""));
        }
        // What the vault holds beside it, which no save takes out.
        let stays = self.staying_needs(v);
        let stays = stays
            .iter()
            .map(|n| line(self.part_shown(n), EN.vault_item_stays));
        rows.extend(stays);
        vec![Block::Heading(head), Block::Rows(rows)]
    }

    /// One thing the plan puts in a vault, as its item's card names it.
    fn part_shown<'s>(&self, need: &Need) -> Shown<'s> {
        let name = |i: usize| {
            self.fingerprint_of(i)
                .map_or_else(Text::new, |fp| faraday_organisms::fp_text(fp.0))
        };
        if need.part == Part::Plan {
            return Shown::plain(EN.board_keeps_plan);
        }
        let keys = self.shape().keys;
        Shown::made(faraday_present::vault_put::part_words(
            &EN, need, &name, keys,
        ))
    }

    /// An item's own line under its title while it is not done: a Krux code item says whether
    /// its code is made, the seeds' files that they are not.
    fn status(&self, item: Item) -> Option<&'static str> {
        match item {
            Item::KefCode(i) if self.kef().code(i).is_some() => Some(EN.item_title_not_checked),
            Item::KefCode(_) | Item::SeedFiles => Some(EN.item_title_not_made),
            _ => None,
        }
    }
}

/// The side of the Krux code's blank template the Templates item names: the Starter's size for
/// a 12 or 24 word seed at the default version (`docs/KEF.md` §15.5).
const KEF_TEMPLATE_SIDE: usize = 33;

/// Why a vault item's Save into stopped, as the toast says it after the vault's name.
fn save_refusal_words(why: faraday_kernel::vaults::BackupRefusal, show: &Show<'_>) -> Text {
    use faraday_kernel::vaults::BackupRefusal;
    match why {
        BackupRefusal::Put(put) => faraday_present::vault_put::put_words(show.strings(), put, None),
        BackupRefusal::Plan(p) => plan_refusal_words(p),
        BackupRefusal::Lacks(gap) => gap_words(gap),
        BackupRefusal::Holds => Text::of(EN.backup_vault_still_holds),
    }
}

/// Why a vault does not hold one thing the plan puts there, and what to do.
fn gap_words(gap: Gap) -> Text {
    match gap {
        Gap::Unknown(Part::String(_, j), why) => Text::fill(
            match why {
                Unread::NoKey => EN.backup_vault_string_no_key,
                Unread::FewStrings => EN.backup_vault_string_unproved,
            },
            &[string_letter(j).as_str()],
        ),
        Gap::Missing(Part::String(_, j)) => Text::fill(
            EN.backup_vault_string_not_here,
            &[string_letter(j).as_str()],
        ),
        Gap::Missing(Part::Share(_)) => Text::of(EN.backup_sheets_rebuild_another),
        Gap::Missing(Part::Seed(_) | Part::Passphrase(_)) | Gap::Unknown(..) => {
            Text::of(EN.backup_vault_key_not_here)
        }
        Gap::Missing(Part::Wallet | Part::Plan | Part::OldString(..)) => {
            Text::of(EN.vaults_cannot_write)
        }
    }
}

/// Why the open vaults did not take the plan, as the toast says it.
fn plan_refusal_words(why: faraday_kernel::vaults::PlanRefusal) -> Text {
    use faraday_kernel::vaults::PlanRefusal;
    Text::of(match why {
        PlanRefusal::NoVault | PlanRefusal::Unwritable => EN.vaults_cannot_write,
        PlanRefusal::OtherOrder => EN.plan_store_other_key_order,
        PlanRefusal::NotCurrent => EN.chart_edit_not_current,
        PlanRefusal::NoRoom => EN.vaults_slot_too_small,
        PlanRefusal::Short { need, free } => {
            return faraday_present::memory_short(&EN, need, free);
        }
    })
}

impl crate::BackUp {
    /// The open copy item's body (`docs/WALLETS.md` §13): the seed's words with their numbers (or
    /// the passphrase) through the reveal part, masked until the device check answers Show; once
    /// Check my copy is pressed, the typed check in its place, with what the last comparison found
    /// and Clear. Draws only through the reveal part, the kit's buttons, the word grid and the
    /// passphrase field.
    pub(crate) fn copy_blocks<'s>(&'s self, view: &View<'s>) -> Vec<Block<'s, Press2>> {
        use crate::copy::{Found, Of};
        use faraday_organisms::KeyFn;
        let Some(of) = self.open_copy() else {
            return Vec::new();
        };
        let mut blocks = Vec::new();
        let words = matches!(of, Of::Words(_));
        let (show, hide) = if words {
            (EN.backup_show_the_seed, EN.backup_hide_the_seed)
        } else {
            (EN.backup_show_the_passphrase, EN.backup_hide_the_passphrase)
        };
        match self.copy().check(of) {
            Some(check) => {
                if let Some(grid) = check.grid() {
                    blocks.push(Block::Heading(Shown::plain(EN.copy_check_your_copys_words)));
                    let read = faraday_word_grid::Read::of(grid);
                    blocks.extend(faraday_present::word_grid(
                        &read,
                        &faraday_present::Grid {
                            count_label: EN.seed_check_words_n,
                            heading: None,
                            count: &|_| Offered::No,
                            key: |t| FlowPress::Own(Press::CopyKey(t)),
                            pick: |n| FlowPress::Own(Press::CopyPick(n)),
                            place: |to| FlowPress::Own(Press::CopyAt(to)),
                            field: Offered::Yes(FlowPress::Own(Press::CopyField)),
                            focused: true,
                            online: view.mode.online,
                        },
                    ));
                }
                if let Some(pass) = check.pass() {
                    blocks.push(Block::Heading(Shown::plain(
                        EN.copy_check_your_copys_passphrase,
                    )));
                    blocks.push(Block::Pass(faraday_present::pass_model_keyed(
                        pass.read(faraday_pass_field::Which::First, true, view),
                        |p| FlowPress::Own(Press::CopyPass(p)),
                        KeyFn::new(faraday_organisms::Typing::Private, |t| {
                            FlowPress::Own(Press::CopyKey(t))
                        }),
                    )));
                }
            }
            None => {
                // The words with their numbers (or the passphrase) through the reveal part: the
                // kit's mask while shut, what the key store lent while open.
                let shown = self.copy().shown(of);
                let rows: Vec<(Shown<'s>, Option<&'s str>)> = if words {
                    let mut lent = shown.map(|t| t.split(' '));
                    (0..self.copy_words(of, view))
                        .map(|k| {
                            let word = lent.as_mut().and_then(Iterator::next);
                            (
                                Shown::made(Text::of(Text::num(k as u64 + 1).as_str())),
                                word,
                            )
                        })
                        .collect()
                } else {
                    vec![(
                        Shown::made(Text::fill(
                            EN.backup_passphrase_item,
                            &[self.title_names(of).as_str()],
                        )),
                        shown,
                    )]
                };
                blocks.push(faraday_present::reveal::block(
                    self.copy().reveal(),
                    crate::copy::Shows::Text(of),
                    rows,
                    true,
                    RevealForm::Button {
                        offered: Offered::Yes(FlowPress::Own(Press::CopyShow)),
                        show: Shown::plain(show),
                        hide: Shown::plain(hide),
                    },
                ));
                if words {
                    blocks.extend(self.seedqr_blocks(of, view));
                    // Seed XOR is the board's (§19.3): the quick paper backup's card has none.
                    if self.quick().is_none() {
                        blocks.extend(self.split_blocks(of.seed(), view));
                    }
                }
            }
        }
        match self.copy().found() {
            Some(Found::Matches) => blocks.push(Block::Headline(Shown::plain(if words {
                EN.copy_check_your_copy
            } else {
                EN.copy_check_passphrase_matches
            }))),
            Some(Found::Differs(line) | Found::Refused(line)) => {
                blocks.push(Block::Refused(Shown::plain(line)))
            }
            None => {}
        }
        blocks.extend(self.copy_after(of, view));
        if self.copy().check(of).is_some() {
            blocks.push(Block::Buttons(vec![ButtonModel {
                label: Shown::plain(EN.copy_check_clear),
                style: Style::Text,
                offered: Offered::Yes(FlowPress::Own(Press::CopyClear)),
                chosen: false,
                icon: None,
            }]));
        }
        blocks
    }

    /// The SeedQR block of a seed the plan copies as one (`docs/BACKUP-FLOW.md` §19.2, one
    /// block for the copy item and the quick paper backup): Standard or Compact SeedQR, and the
    /// ruled grid to copy by hand, its fixed squares in grey, through the reveal part's QR grid
    /// (masked until the device check answers Show the SeedQR); for
    /// a seed in another word list, the line that SeedQR is for English words only.
    pub(crate) fn seedqr_blocks<'s>(
        &'s self,
        of: crate::copy::Of,
        view: &View<'s>,
    ) -> Vec<Block<'s, Press2>> {
        use faraday_organisms::qr_grid::{GridWords, QrGridModel, copy_block_name};
        use faraday_organisms::{CautionModel, CautionSize};
        if !self.copy_forms(of).seedqr {
            return Vec::new();
        }
        if !self.copy_english(of, view) {
            return vec![Block::Caution(CautionModel {
                text: Shown::plain(EN.backup_seedqr_english_only),
                size: CautionSize::Body,
            })];
        }
        let copy = self.copy();
        let form = |label: &'static str, compact: bool| ButtonModel {
            label: Shown::plain(label),
            style: Style::Outlined,
            offered: Offered::Yes(FlowPress::Own(Press::CopyCompact(compact))),
            chosen: copy.compact() == compact,
            icon: None,
        };
        let mut blocks = vec![Block::Buttons(vec![
            form(EN.backup_standard_seedqr, false),
            form(EN.backup_compact_seedqr, true),
        ])];
        // The grid to copy by hand through the reveal part: lent only while it holds it open.
        let grid = copy.qr().map(|code| {
            let n = code.size();
            let name = if copy.rows() {
                Text::fill(EN.seed_grid_row, &[Text::num(copy.pin() as u64).as_str()])
            } else {
                Text::fill(
                    EN.copy_grid_block,
                    &[copy_block_name(copy.pin(), n, false).as_str()],
                )
            };
            QrGridModel {
                code,
                printed: faraday_paper::pdf::structural_fixed,
                lettered: false,
                rows: copy.rows(),
                pin: copy.pin(),
                pick: |b| FlowPress::Own(Press::CopyBlock(b)),
                mode: |r| FlowPress::Own(Press::CopyRows(r)),
                words: GridWords {
                    blocks: Shown::plain(EN.copy_grid_blocks),
                    rows: Shown::plain(EN.copy_grid_rows),
                    printed: Shown::plain(EN.copy_grid_printed),
                    draw: Shown::plain(EN.copy_grid_draw),
                    previous: Shown::plain(EN.copy_grid_prev),
                    next: Shown::plain(EN.copy_grid_next),
                },
                name: Shown::made(name),
            }
        });
        blocks.extend(faraday_present::reveal::qr_block(
            copy.reveal(),
            crate::copy::Shows::SeedQr(of.seed()),
            Shown::plain(EN.board_seedqr),
            grid,
            RevealForm::Button {
                offered: Offered::Yes(FlowPress::Own(Press::CopySeedQr)),
                show: Shown::plain(EN.quick_seedqr),
                hide: Shown::plain(EN.quick_hide_seedqr),
            },
        ));
        blocks
    }

    /// What follows the copy item's check: **Which copy was this?** after a match where the plan
    /// keeps the form at more than one place, one button a place; and, while the item is not
    /// done, the scans without a match, **Scan my copy** and **Keep the words only**.
    fn copy_after<'s>(&'s self, of: crate::copy::Of, view: &View<'s>) -> Vec<Block<'s, Press2>> {
        let button = |label: Shown<'s>, press: Press| ButtonModel {
            label,
            style: Style::Outlined,
            offered: Offered::Yes(FlowPress::Own(press)),
            chosen: false,
            icon: None,
        };
        let mut blocks = Vec::new();
        // A SeedQR copy kept as the words instead: the grid drawn so far stays on the map, marked
        // drawn in part, until it is destroyed (`docs/WALLETS.md` §13).
        if let crate::copy::Of::Words(i) = of
            && self.answers().part.iter().any(|&(_, s)| s == i)
        {
            blocks.push(Block::Caution(faraday_organisms::CautionModel {
                text: Shown::made(Text::fill(
                    EN.copy_check_drawn_in_part,
                    &[self.title_names(of).as_str()],
                )),
                size: faraday_organisms::CautionSize::Body,
            }));
        }
        blocks.extend(self.which_blocks());
        let done = self
            .open_row()
            .and_then(|n| self.rows().get(n))
            .is_some_and(|r| r.done);
        if done || !matches!(of, crate::copy::Of::Words(_)) {
            return blocks;
        }
        let misses = self.copy_misses(of.seed());
        if misses > 0 {
            blocks.push(Block::Fact {
                label: Shown::plain(EN.c32_scan_my_copy),
                value: Shown::made(Text::fill(
                    EN.copy_check_scans_without,
                    &[Text::num(u64::from(misses)).as_str()],
                )),
                mono: false,
            });
        }
        let mut row = Vec::new();
        if self.copy_scan_offered(view) {
            row.push(button(Shown::plain(EN.c32_scan_my_copy), Press::CopyScan));
        }
        // After the scans without a match it stands at the foot instead ([`ShowFlow::onward_beside`]).
        if self.keep_words_at() == Some(crate::copy::KeepAt::Card) {
            row.push(button(
                Shown::plain(EN.copy_check_keep_the_words),
                Press::CopyKeepWords,
            ));
        }
        if !row.is_empty() {
            blocks.push(Block::Buttons(row));
        }
        blocks
    }

    /// **Which copy was this?**, where the copy matched is one the plan keeps at several places.
    pub(crate) fn which_blocks<'s>(&self) -> Vec<Block<'s, Press2>> {
        let Some((_, _, places)) = self.copy().which() else {
            return Vec::new();
        };
        vec![
            Block::Heading(Shown::plain(EN.copy_check_which_copy)),
            Block::Buttons(
                places
                    .iter()
                    .map(|&p| {
                        ButtonModel::new(
                            Shown::made(crate::board::view::place_name(p)),
                            Style::Outlined,
                            Offered::Yes(FlowPress::Own(Press::CopyWhich(p))),
                        )
                    })
                    .collect(),
            ),
        ]
    }

    /// The Templates item's body (`docs/BACKUP-FLOW.md` §10.2): the blank templates to print
    /// from Faraday Starter, a line a kind, as the Starter names its choices: the words' by word
    /// count and copy, codex32's by length and copy, and the Krux code's at the Starter's size
    /// for 12 or 24 words at the default version. The device makes none; Done is the press.
    pub(crate) fn templates_blocks<'s>(&'s self, view: &View<'s>) -> Vec<Block<'s, Press2>> {
        use faraday_plan::At;
        use faraday_plan::codex32::PaperCopy;
        let Some(m) = self.mapped() else {
            return Vec::new();
        };
        let num = |n: usize| Text::num(n as u64);
        let mut lines = Vec::new();
        // The words: one template a place copying a seed's BIP-39 words, by word count and copy.
        // An Electrum seed's words have no template: the Starter has no Electrum form.
        let mut words: Vec<(usize, Option<&'static str>, usize)> = Vec::new();
        for i in self.shape().here() {
            let places = m
                .map
                .iter()
                .filter(|s| matches!(s.at, At::Place(_)))
                .filter(|s| {
                    s.holds
                        .iter()
                        .any(|(w, _)| w.templated_words_seed() == Some(i))
                })
                .count();
            if places == 0 {
                continue;
            }
            let forms = faraday_plan::copy_forms_on(m, i);
            let copy = match (forms.words, forms.seedqr) {
                (true, true) => Some(EN.starter_tpl_both),
                (false, true) => Some(EN.starter_tpl_seedqr),
                _ => None,
            };
            let count = self.copy_words(crate::copy::Of::Words(i), view);
            match words.iter_mut().find(|(w, c, _)| *w == count && *c == copy) {
                Some((_, _, n)) => *n += places,
                None => words.push((count, copy, places)),
            }
        }
        for (count, copy, n) in words {
            lines.push(match copy {
                Some(copy) => Text::fill(
                    EN.item_templates_starter_copy,
                    &[
                        num(n).as_str(),
                        EN.starter_tpl_form_words,
                        num(count).as_str(),
                        copy,
                    ],
                ),
                None => Text::fill(
                    EN.item_templates_starter,
                    &[
                        num(n).as_str(),
                        EN.starter_tpl_form_words,
                        num(count).as_str(),
                    ],
                ),
            });
        }
        for (length, copy, n) in faraday_plan::codex32::templates_of(self.answers(), m) {
            let length = num(usize::from(length));
            lines.push(match copy {
                PaperCopy::Written => Text::fill(
                    EN.c32_templates_starter,
                    &[num(n).as_str(), length.as_str()],
                ),
                PaperCopy::Codex32Qr | PaperCopy::Both => Text::fill(
                    EN.c32_templates_starter_copy,
                    &[
                        num(n).as_str(),
                        length.as_str(),
                        if copy == PaperCopy::Both {
                            EN.starter_tpl_both
                        } else {
                            EN.starter_tpl_codex32qr
                        },
                    ],
                ),
            });
        }
        let kef: usize = self
            .shape()
            .here()
            .into_iter()
            .map(|i| faraday_plan::kef_paper_places(m, i))
            .sum();
        if kef > 0 {
            let side = num(KEF_TEMPLATE_SIDE);
            lines.push(Text::fill(
                EN.kef_templates_starter,
                &[num(kef).as_str(), side.as_str(), side.as_str()],
            ));
        }
        lines
            .into_iter()
            .map(|t| Block::Fact {
                label: Shown::plain(EN.starter_tpl_print),
                value: Shown::made(t),
                mono: false,
            })
            .collect()
    }

    /// Show the descriptor's body: whether the wallet's code was shown, and the wallet's
    /// descriptor row, whose press shows the code for the watch-only software to read (done once
    /// shown, `docs/WALLETS.md` §13).
    fn descriptor_blocks<'s>(&'s self, done: bool, view: &View<'s>) -> Vec<Block<'s, Press2>> {
        let Some(wallet) = self.wallet().and_then(|id| view.session.wallet(id)) else {
            return Vec::new();
        };
        vec![
            Block::Fact {
                label: Shown::plain(""),
                value: Shown::plain(if done {
                    EN.backup_shown
                } else {
                    EN.backup_not_shown
                }),
                mono: false,
            },
            faraday_present::descriptor_row(
                wallet,
                &EN,
                Offered::Yes(FlowPress::Own(Press::ShowDescriptor)),
            ),
        ]
    }

    /// One envelope per place's body: what each place's envelope holds, as the plan's map
    /// names it. Done is the press: the device cannot see an envelope.
    fn envelope_blocks<'s>(&'s self, view: &View<'s>) -> Vec<Block<'s, Press2>> {
        let Some(m) = self.mapped() else {
            return Vec::new();
        };
        let cap = Words::of(&EN, view.facts.medium).cap();
        m.map
            .iter()
            .filter_map(|s| match s.at {
                faraday_plan::At::Place(p) if !s.holds.is_empty() => {
                    let mut holds = Text::new();
                    for (k, (w, _)) in s.holds.iter().enumerate() {
                        if k > 0 {
                            holds.push_str(", ");
                        }
                        holds.push_str(w.label(self.shape(), cap).as_str());
                    }
                    Some(Block::Fact {
                        label: Shown::made(crate::board::view::place_name(p)),
                        value: Shown::made(holds),
                        mono: false,
                    })
                }
                _ => None,
            })
            .collect()
    }

    /// The seed's name, as the item's title fills it.
    fn title_names(&self, of: crate::copy::Of) -> Text {
        self.rows()
            .iter()
            .find(|r| crate::copy::Of::item(r.item) == Some(of))
            .map_or_else(Text::new, |r| r.title.names.clone())
    }
}

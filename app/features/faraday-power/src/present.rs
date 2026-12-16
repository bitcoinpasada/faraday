use faraday_kernel::medium::Words;
use faraday_kernel::vaults::FileKept;
use faraday_kernel::{SelfTest, Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, Head, HeadTone, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, CautionModel, CautionSize, HoldModel, HoldTone, Icon, QrModel,
    Shown, Style,
};
use faraday_port::values::Anchor;
use faraday_present::lock_read::{Wiped, keys, keys_and_wallets};
use faraday_present::{Present, offer};
use faraday_strings::{Strings, fill};
use faraday_text::Text;

use crate::{
    FailedModel, HOLD_LEAVE, HOLD_REMOVE, HOLD_RESTART, Locked, Model, Msg, Power, Press, State,
    Which, idle,
    rules::{lock_loses, lock_short, seal_waits},
    scroll, secure_boot,
};

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: Shown<'s>,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label,
        style,
        offered: offer::<Press, Power>(state, &Msg::Press(press.clone()), press, view),
        chosen: false,
        icon: None,
    }
}

/// The name of a mode asked for, by its number (`Top::ModeLock`); `None` for a number no mode has.
fn mode_name(s: &Strings, mode: u8) -> Option<&'static str> {
    match mode {
        0 => Some(s.mode_demo),
        1 => Some(s.wallet_mainnet),
        2 => Some(s.wallet_testnet),
        3 => Some(s.wallet_signet),
        4 => Some(s.wallet_regtest),
        _ => None,
    }
}

/// Which sheet reads what is wiped: the Power sheet, the plain Lock sheet, a mode change's Lock
/// sheet or the idle warning.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leaving {
    Power,
    LockAsk,
    Move,
    Idle,
}

/// What a lock wipes, from what the session holds, as `main`'s `kept_wiped_now` lists it for a
/// mode change: the files for the stick, each key by its name and where else it is, and each
/// wallet (the one read the Lock card shares, `faraday_present::lock_read`); what is nowhere else
/// first. There is no line for Make a new wallet under way: nothing the session holds says which
/// feature held a key (open: a read of whether Make a new wallet holds one). The Kept list is
/// `kept`: a plain Lock carries the files for the stick, so it lists them there.
fn wiped(s: &Strings, view: &View<'_>, leaving: Leaving) -> Vec<Wiped> {
    let mut lines = Vec::new();
    let n = view.session.outbox().len();
    if n > 0 && leaving != Leaving::LockAsk {
        let noun = if n == 1 {
            s.vaults_file
        } else {
            s.vaults_files
        };
        lines.push(Wiped {
            line: Text::of(&format!(
                "{n} {noun} {}",
                Words::of(s, view.facts.medium).for_the()
            )),
            nowhere: true,
        });
    }
    // An open vault with changes a seal would write: a power off does not seal, so they are lost.
    // A lock seals them, so a lock sheet names one only where the seals wait for randomness or
    // where a sealing lock would lose it (`main`'s `kept_wiped_now`); the Lock sheet leaves out a
    // vault its block lines name already, and the idle warning draws no block lines.
    let losing: Vec<&Text> = view
        .vaults
        .lock_blocks()
        .iter()
        .filter(|b| b.loses())
        .map(|b| &b.name)
        .collect();
    let waits = seal_waits(view);
    let mut named = losing.clone();
    for name in view.vaults.unsealed() {
        let listed = match leaving {
            Leaving::Power => true,
            Leaving::LockAsk | Leaving::Move => {
                let at = named.iter().position(|n| **n == *name);
                if let Some(at) = at {
                    named.remove(at);
                }
                waits && at.is_none()
            }
            Leaving::Idle => idle_loses(view).contains(&name),
        };
        if listed {
            lines.push(Wiped {
                line: Text::of(&format!(
                    "{} \u{b7} {}",
                    name.as_str(),
                    s.vaults_changes_not_sealed
                )),
                nowhere: true,
            });
        }
    }
    // A vault unlocked from its file in the Outbox (a new vault is) has no other copy, and a
    // power off wipes the Outbox.
    if leaving == Leaving::Power {
        let unsealed = view.vaults.unsealed();
        for name in outbox_only(view) {
            if !unsealed.contains(name) {
                lines.push(Wiped {
                    line: Text::of(&format!(
                        "{} \u{b7} {}",
                        name.as_str(),
                        s.vaults_nowhere_else
                    )),
                    nowhere: true,
                });
            }
        }
        // So has a locked vault file that is in the Outbox alone.
        for f in view.vaults.files_kept().iter().filter(|f| never_written(f)) {
            lines.push(Wiped {
                line: Text::of(&format!(
                    "{} \u{b7} {}",
                    f.name.as_str(),
                    currency(s, f).as_str()
                )),
                nowhere: true,
            });
        }
    }
    // What a lock that changes the mode drops and a plain one carries: a backup under way
    // (`Facts::lost_by_move`; 03 §7.4), unless the sheet's own loss lines name it.
    if leaving == Leaving::Move {
        let asked: Vec<_> = view.facts.holds.asks_first.iter().collect();
        for loss in view
            .facts
            .lost_by_move
            .iter()
            .filter(|l| !asked.contains(l))
        {
            lines.push(Wiped {
                line: Text::of(&fill(s.lock_sheet_loses, &[loss.words(s)])),
                nowhere: true,
            });
        }
    }
    lines.extend(keys_and_wallets(view, s));
    // What is nowhere else first, where it is read.
    lines.sort_by_key(|l| !l.nowhere);
    lines
}

/// The medium's words for where a file comes from, mid-sentence.
/// The open vaults whose source file is in the Outbox, by name.
fn outbox_only<'a>(view: &'a View<'_>) -> Vec<&'a Text> {
    let outbox = view.session.outbox();
    view.vaults
        .open_names()
        .iter()
        .zip(view.vaults.open_sources())
        .filter(|(_, source)| outbox.iter().any(|f| f.id == **source))
        .map(|(name, _)| name)
        .collect()
}

/// The changed vaults the idle lock loses: all of them where the seals wait for randomness or
/// none has arrived, else those past the ceiling or that cannot be written (`lock_blocks`).
fn idle_loses<'a>(view: &'a View<'_>) -> Vec<&'a Text> {
    let all = !view.session.seeded() || seal_waits(view);
    let blocks = view.vaults.lock_blocks();
    view.vaults
        .unsealed()
        .iter()
        .filter(|name| {
            all || blocks
                .iter()
                .any(|b| b.name == **name && chain_loses(blocks, b))
        })
        .collect()
}

/// Whether the idle lock loses a block: it loses itself, or its item moved to a vault whose
/// chain ends at one that is lost (a `short` target stops the lock rather than losing).
fn chain_loses(
    blocks: &[faraday_kernel::vaults::LockBlock],
    start: &faraday_kernel::vaults::LockBlock,
) -> bool {
    let mut at = start;
    for _ in 0..=blocks.len() {
        match &at.moved {
            None => return at.loses(),
            Some(target) => match blocks.iter().find(|b| b.name == *target) {
                Some(next) => at = next,
                None => return false,
            },
        }
    }
    false
}

/// Where open vault `i` stands (`vaults::Read::standings`), or, from a reader that keeps none,
/// changed where `unsealed` names it.
fn standing(view: &View<'_>, i: usize, name: &Text) -> faraday_kernel::vaults::Standing {
    view.vaults
        .standings()
        .get(i)
        .cloned()
        .unwrap_or_else(|| faraday_kernel::vaults::Standing {
            changed: view.vaults.unsealed().contains(name),
            ..Default::default()
        })
}

/// What a sheet keeps (`main`'s `kept_wiped_now`): each open vault no power-off or lock loses,
/// in `docs/VAULT.md` §6's words, and on a plain Lock the files for the stick, which it carries.
/// A power-off keeps each vault with no changes and a copy outside the Outbox, by its currency:
/// "On {label} · current" where a stick is known to hold the bytes it was opened from, else
/// "Unchanged"; one with changes, or kept in the Outbox alone, is on the wiped list. A Lock says
/// what it does to each: seals one with changes ("Sealed with all its items before the lock"),
/// closes a read-only one as it is, and has nothing to seal in one without changes ("Already
/// sealed, no changes since" where its file waits in the Outbox and no stick holds it, else
/// "Already written"); one whose changes it would lose is under Wiped (`wiped`, `loss_blocks`). A
/// mode change keeps nothing but the mode.
fn kept(s: &Strings, view: &View<'_>, leaving: Leaving) -> Vec<Wiped> {
    if !matches!(leaving, Leaving::Power | Leaving::LockAsk) {
        return Vec::new();
    }
    let outbox = outbox_only(view);
    let waits = seal_waits(view);
    let lost = |name: &Text| {
        waits
            || view
                .vaults
                .lock_blocks()
                .iter()
                .any(|b| b.name == *name && (b.loses() || b.moved.is_some()))
    };
    let mut lines = Vec::new();
    for (i, name) in view.vaults.open_names().iter().enumerate() {
        let at = standing(view, i, name);
        let said = if leaving == Leaving::Power {
            if at.changed || (outbox.contains(&name) && at.on_stick.is_none()) {
                continue;
            }
            at.on_stick.map_or_else(
                || Text::of(s.vaults_unchanged),
                |label| Text::of(&fill(s.vaults_on_current, &[label.as_str()])),
            )
        } else if at.read_only {
            Text::of(s.vaults_lock_read_only)
        } else if at.changed {
            if lost(name) {
                continue;
            }
            Text::of(s.vaults_lock_seals)
        } else if outbox.contains(&name) && at.on_stick.is_none() {
            Text::of(s.vaults_lock_sealed_already)
        } else {
            Text::of(s.vaults_lock_nothing_to_seal)
        };
        lines.push(Wiped {
            line: Text::of(&format!("{} \u{b7} {}", name.as_str(), said.as_str())),
            nowhere: false,
        });
    }
    // Each vault file no open vault came from, by where its bytes stand (`main`'s
    // `kept_wiped_now` listed every vault file seen): one never written is the power-off's loss.
    for f in view.vaults.files_kept() {
        if leaving == Leaving::Power && never_written(f) {
            continue;
        }
        lines.push(Wiped {
            line: Text::of(&format!(
                "{} \u{b7} {}",
                f.name.as_str(),
                currency(s, f).as_str()
            )),
            nowhere: false,
        });
    }
    let n = view.session.outbox().len();
    if leaving == Leaving::LockAsk && n > 0 {
        let noun = if n == 1 {
            s.vaults_file
        } else {
            s.vaults_files
        };
        lines.push(Wiped {
            line: Text::of(&format!(
                "{n} {noun} {}",
                Words::of(s, view.facts.medium).for_the()
            )),
            nowhere: false,
        });
    }
    lines
}

/// A vault file no open vault came from whose bytes are in the Outbox alone: a power-off loses it.
fn never_written(f: &FileKept) -> bool {
    f.outbox && f.on_stick.is_none()
}

/// What a vault file no open vault came from says of its bytes (`main`'s `Currency::line`): on
/// the stick known to hold them, else never written from the Outbox, else unchanged since read.
fn currency(s: &Strings, f: &FileKept) -> Text {
    match &f.on_stick {
        Some(label) => Text::of(&fill(s.vaults_on_current, &[label.as_str()])),
        None if f.outbox => Text::of(s.vaults_never_written),
        None => Text::of(s.vaults_unchanged),
    }
}

/// Whole minutes, with their noun (`main`'s `minutes`).
fn minutes(s: &Strings, n: u64) -> String {
    let noun = if n == 1 {
        s.idle_warn_minute
    } else {
        s.idle_warn_minutes
    };
    format!("{n} {noun}")
}

/// A count and its noun, singular or plural.
fn counted(n: usize, one: &'static str, many: &'static str) -> (String, &'static str) {
    (n.to_string(), if n == 1 { one } else { many })
}

/// `m:ss`, rounded up (`main`'s `clock_text`).
fn clock(ms: u64) -> String {
    let secs = ms.div_ceil(1000);
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// One line of what a lock wipes, as a block: in the error tone where it is kept nowhere else.
fn wiped_block<'s>(line: Wiped) -> Block<'s, Press> {
    let Wiped { line, nowhere } = line;
    if nowhere {
        Block::Lost(CautionModel {
            text: Shown::made(line),
            size: CautionSize::Body,
        })
    } else {
        Block::Fact {
            label: Shown::made(line),
            value: Shown::plain(""),
            mono: false,
        }
    }
}

/// What a sealing Lock would lose, one line each in the error tone: each loss the session asks
/// first about, in the words its feature gave it; the seals wait for randomness
/// (`main`'s `waiting_for_randomness`) or the system gives none (`no_randomness`), or a vault
/// is named with how far past the ceiling its changes are, or that it cannot be written as it is.
fn loss_blocks<'s>(s: &Strings, view: &View<'_>, blocks: &mut Vec<Block<'s, Press>>) {
    let line = |text: Text| {
        Block::Lost(CautionModel {
            text: Shown::made(text),
            size: CautionSize::Body,
        })
    };
    // A loss a sealing Lock keeps is not this Lock's (05 §1.1): the seal and block lines below
    // name a vault's changes where they are lost.
    for loss in view
        .facts
        .holds
        .asks_first
        .iter()
        .filter(|l| !l.sealed_keeps())
    {
        blocks.push(line(Text::of(&fill(s.lock_sheet_loses, &[loss.words(s)]))));
    }
    // Once the system is found to give none, the seals cannot be made: the line says so
    // (F102, `main`'s `randomness_gives_none` on the Lock sheet).
    if seal_waits(view) {
        blocks.push(line(Text::of(if view.session.gives_none() {
            s.no_randomness
        } else {
            s.waiting_for_randomness
        })));
    }
    for b in view.vaults.lock_blocks() {
        if let Some(target) = &b.moved {
            blocks.push(line(Text::of(&fill(
                s.vault_lock_moved,
                &[b.name.as_str(), target.as_str()],
            ))));
            continue;
        }
        blocks.push(line(match (b.short, b.over) {
            // The last seal ran out of memory: Lock tries again (`main`'s `vault_lock_short`).
            (Some(mib), _) => Text::of(&fill(
                s.vault_lock_short,
                &[
                    b.name.as_str(),
                    &fill(s.vault_error_memory, &[&mib.to_string()]),
                ],
            )),
            (None, Some(over)) => Text::of(&fill(
                s.vault_cannot_seal,
                &[b.name.as_str(), &over.to_string()],
            )),
            (None, None) => Text::of(&fill(s.vault_lock_unwritable, &[b.name.as_str()])),
        }));
    }
}

/// The buttons a Lock sheet puts between Cancel and Lock: where a sealing Lock would lose a vault
/// Lock without sealing, in the sealing Lock's place (labelled "without saving" where a vault is
/// also short of memory); where a vault is only short of memory, Lock without saving beside the
/// Lock that tries again (`main`'s `lock_ask_sheet`).
fn lock_buttons<'s>(
    s: &Strings,
    view: &View<'_>,
    on: &dyn Fn(&'static str, Style, Press) -> ButtonModel<'s, Press>,
    items: &mut Vec<ButtonModel<'s, Press>>,
) {
    let short = lock_short(view);
    if lock_loses(view) {
        let label = if short {
            s.vault_lock_without_saving
        } else {
            s.vault_lock_without_sealing
        };
        items.push(on(label, Style::Filled, Press::LockWithoutSealing));
    } else if short {
        items.push(on(
            s.vault_lock_without_saving,
            Style::Tonal,
            Press::LockWithoutSealing,
        ));
    }
}

/// Whether leaving takes a hold (`main`'s `power_sheet`, `sheets.rs:1894`): files wait for the
/// stick, an open vault holds changes a seal would write, or a key or wallet is kept nowhere else.
fn needs_hold(view: &View<'_>, lines: &[Wiped]) -> bool {
    let vault_changes = !view.vaults.unsealed().is_empty();
    !view.session.outbox().is_empty() || vault_changes || lines.iter().any(|l| l.nowhere)
}

impl Present for Power {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let online = view.mode.online;
        let on = |label: &'static str, style, press| {
            button(state, view, Shown::plain(label), style, press)
        };
        let Some(which) = state.sheet() else {
            return Model { sheet: None };
        };
        let head = |icon: Icon, tone: HeadTone, title: &'static str| Head {
            icon: icon.into(),
            tone: tone.paint(),
            title: Shown::plain(title),
        };
        let mut holds = Vec::new();
        let mut blocks = Vec::new();
        // The title, what happens next and the buttons, Cancel first and the main one last.
        let (title, then, items) = match which {
            Which::Power => {
                // Restart is offered where the computer can restart (`main`'s `offers_restart`,
                // `action.rs:1193`: not in an app on someone's own system).
                let restart = view.facts.abilities.restart_computer;
                let leave = if online {
                    s.power_quit
                } else {
                    s.power_power_off
                };
                let lines = wiped(s, view, Leaving::Power);
                let hold = needs_hold(view, &lines);
                let mut items = vec![on(s.power_cancel, Style::Tonal, Press::Away)];
                if hold {
                    // With something to lose, leaving takes a hold: no plain button beside it.
                    let held = |label: &'static str, id: Anchor, press: Press| {
                        Block::Hold(HoldModel {
                            label: Shown::plain(label),
                            tone: HoldTone::Error,
                            id,
                            offered: offer::<Press, Power>(
                                state,
                                &Msg::Press(press.clone()),
                                press,
                                view,
                            ),
                        })
                    };
                    if restart {
                        holds.push(held(s.power_hold_restart, HOLD_RESTART, Press::Restart));
                    }
                    let label = if online {
                        s.power_hold_quit
                    } else {
                        s.power_hold_power_off
                    };
                    holds.push(held(label, HOLD_LEAVE, Press::PowerOff));
                } else {
                    if restart {
                        items.push(on(s.power_restart, Style::Tonal, Press::Restart));
                    }
                    items.push(on(leave, Style::Filled, Press::PowerOff));
                }
                // A PC stick started with Secure Boot not on: turn it back on before Windows, with
                // the usual BIOS key and the guide's code (`main`'s `power_sheet`).
                if secure_boot::reminder(view) {
                    blocks.push(Block::Caution(CautionModel {
                        text: Shown::plain(s.power_secure_boot_off),
                        size: CautionSize::Body,
                    }));
                    if let Some(key) = secure_boot::bios_key(view) {
                        blocks.push(Block::Fact {
                            label: Shown::plain(s.power_bios_key),
                            value: Shown::plain(key),
                            mono: false,
                        });
                    }
                    if let (Some(code), Some(address)) =
                        (state.guide_code(), secure_boot::guide(view))
                    {
                        blocks.push(Block::Code(QrModel {
                            code,
                            caption: Shown::made(Text::of(&address)),
                        }));
                    }
                }
                // Each open vault no power off loses stays as it is: kept.
                let kept = kept(s, view, Leaving::Power);
                if !kept.is_empty() {
                    blocks.push(Block::Heading(Shown::plain(s.kept_sections_kept)));
                    blocks.extend(kept.into_iter().map(wiped_block));
                }
                if !lines.is_empty() {
                    blocks.push(Block::Heading(Shown::plain(s.kept_sections_wiped)));
                    blocks.extend(lines.into_iter().map(wiped_block));
                }
                let then = if restart {
                    s.power_the_computer_restarts
                } else if online {
                    s.power_app_closes
                } else {
                    s.power_the_computer
                };
                (
                    Titled::Head(head(
                        Icon::Power,
                        HeadTone::Plain,
                        if restart { s.power_title } else { leave },
                    )),
                    then,
                    items,
                )
            }
            Which::LockAsk => match state.mode_change().and_then(|m| mode_name(s, m)) {
                // A mode change: titled by the mode asked, Not now and Lock and use it. No vault
                // can be open yet, so "Lock without sealing" is never offered: with the vault
                // tickets it takes the place of the sealing Lock while `seal_waits` (`main`,
                // sheets.rs `lock_ask_sheet`, vault/mod.rs), with its randomness line.
                Some(to) => {
                    let mut items = vec![on(s.mode_not_now, Style::Tonal, Press::Away)];
                    let use_it = Shown::made(Text::of(&fill(s.mode_lock_and_use, &[to])));
                    loss_blocks(s, view, &mut blocks);
                    lock_buttons(s, view, &on, &mut items);
                    if !lock_loses(view) {
                        items.push(button(state, view, use_it, Style::Filled, Press::Lock));
                    }
                    let title = Shown::made(Text::of(&fill(s.mode_change_title, &[to])));
                    (Titled::Line(title), s.lock_mode_keeps_nothing, items)
                }
                // The plain Lock: Cancel and Lock. No vault can be open yet, so "Lock without
                // saving" is not offered (`main` offers it only with `seal_waits`, a loss or
                // short memory).
                None => {
                    // A vault the seal would lose is named, and the sealing Lock gives way to
                    // Lock without sealing; one short of memory is named and Lock tries again,
                    // beside Lock without saving (`main`'s `lock_ask_sheet`).
                    loss_blocks(s, view, &mut blocks);
                    let mut items = vec![on(s.lock_ask_cancel, Style::Tonal, Press::Away)];
                    lock_buttons(s, view, &on, &mut items);
                    if !lock_loses(view) {
                        items.push(on(s.vault_lock, Style::Filled, Press::Lock));
                    }
                    (
                        Titled::Line(Shown::plain(s.vault_lock)),
                        s.lock_ask_then,
                        items,
                    )
                }
            },
            // A stick came in over something secret: the cost of the lock is on its button (`main`'s
            // `lock_sheet`).
            Which::Stick { scan } => {
                let words = show.medium(view.facts.medium);
                let noun = words.noun();
                let keys = view.session.keys().all().count();
                let label = match keys {
                    0 => fill(s.lock_lock_and_use, &[noun]),
                    1 => fill(s.lock_lock_and_use_one_key, &[noun]),
                    n => fill(s.lock_lock_and_use_keys, &[noun, &n.to_string()]),
                };
                let mut items = vec![on(s.lock_not_now, Style::Tonal, Press::Away)];
                if scan {
                    items.push(on(s.lock_scan_instead, Style::Tonal, Press::ScanInstead));
                }
                loss_blocks(s, view, &mut blocks);
                lock_buttons(s, view, &on, &mut items);
                if !lock_loses(view) {
                    let label = Shown::made(Text::of(&label));
                    items.push(button(state, view, label, Style::Filled, Press::Lock));
                }
                let then = Text::of(&fill(s.lock_a_fresh_start, &[noun]));
                blocks.push(Block::Heading(Shown::made(then)));
                let title = Text::of(&fill(s.lock_is_attached, &[words.a_cap()]));
                (
                    Titled::Head(Head {
                        icon: Icon::Warning.into(),
                        tone: HeadTone::Warning.paint(),
                        title: Shown::made(title),
                    }),
                    "",
                    items,
                )
            }
            Which::Locked => {
                locked_blocks(state, view, s, &mut blocks);
                // Not locked: the idle power-off was held back by files, nothing was locked.
                let title = if matches!(state.locked(), Some(Locked::Idle(_))) {
                    s.locked_locked
                } else {
                    s.locked_not_locked
                };
                (
                    Titled::Head(head(Icon::Lock, HeadTone::Primary, title)),
                    "",
                    vec![on(s.locked_continue, Style::Filled, Press::Away)],
                )
            }
            // Remove every key (`main`'s `remove_keys_sheet`): the keys kept nowhere else, in the
            // error tone, then what follows, Cancel and the hold. The wallets stay, so none is
            // listed.
            Which::RemoveKeys => {
                blocks.push(Block::Heading(Shown::plain(s.settings_remove_every_line)));
                blocks.extend(
                    keys(view, s)
                        .into_iter()
                        .filter(|l| l.nowhere)
                        .map(wiped_block),
                );
                holds.push(Block::Hold(HoldModel {
                    label: Shown::plain(s.settings_hold_remove_every),
                    tone: HoldTone::Error,
                    id: HOLD_REMOVE,
                    offered: offer::<Press, Power>(
                        state,
                        &Msg::Press(Press::RemoveKeys),
                        Press::RemoveKeys,
                        view,
                    ),
                }));
                (
                    Titled::Head(head(
                        Icon::Warning,
                        HeadTone::Warning,
                        s.settings_remove_every_title,
                    )),
                    s.settings_remove_every_then,
                    vec![on(s.power_cancel, Style::Tonal, Press::Away)],
                )
            }
            Which::IdleWarn => {
                idle_warn_blocks(state, view, s, &mut blocks);
                (
                    Titled::Head(head(
                        Icon::Lock,
                        HeadTone::Warning,
                        s.idle_warn_locking_soon,
                    )),
                    "",
                    vec![on(s.idle_warn_keep_working, Style::Filled, Press::Away)],
                )
            }
        };
        let (head, headline) = match title {
            Titled::Head(h) => (Some(h), None),
            Titled::Line(t) => (None, Some(t)),
        };
        let mut body = Vec::new();
        body.extend(headline.map(Block::Headline));
        // Which stick it is, and that nothing has been read from it.
        if let (Which::Stick { .. }, Some(stick)) = (which, view.facts.sticks.listed.first()) {
            body.push(Block::Heading(Shown::made(Text::of(&fill(
                s.lock_stick_unread,
                &[&stick.label],
            )))));
        }
        // Every lock the sheet asks about says what it keeps and what it wipes.
        if matches!(which, Which::LockAsk | Which::Stick { .. }) {
            let leaving = if state.mode_change().is_some() {
                Leaving::Move
            } else {
                Leaving::LockAsk
            };
            let kept = kept(s, view, leaving);
            if !kept.is_empty() {
                body.push(Block::Heading(Shown::plain(s.kept_sections_kept)));
                body.extend(kept.into_iter().map(wiped_block));
            }
            let lines = wiped(s, view, leaving);
            if !lines.is_empty() {
                body.push(Block::Heading(Shown::plain(s.kept_sections_wiped)));
                body.extend(lines.into_iter().map(wiped_block));
            }
        }
        body.extend(blocks);
        if !then.is_empty() {
            body.push(Block::Heading(Shown::plain(then)));
        }
        body.extend(holds);
        Model {
            sheet: Some(DialogModel {
                sheet: SheetModel {
                    head,
                    body: Content(body),
                    foot: ButtonsModel::row(items),
                    beside: Some(Press::Away),
                    close: faraday_organisms::Close::Press(Press::Away),
                    scroll: scroll(which),
                },
                want: 0.0,
            }),
        }
    }
}

/// How a sheet is titled: by a head with its icon, or by a headline.
enum Titled<'s> {
    Head(Head<'s>),
    Line(Shown<'s>),
}

/// What the Locked sheet says (`main`'s `locked_sheet`, `sheets.rs:1809`): after an idle lock,
/// that it was one; the power-off countdown where the device will power off; and where files wait
/// in the Outbox, that the device stays on and which files; and the vault lines (changes lost, a
/// memory step dropped) from `vaults::Read::last_seal`.
fn locked_blocks<'s>(
    state: &State,
    view: &View<'s>,
    s: &Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let neutral = |text: &'static str| Block::Fact {
        label: Shown::plain(text),
        value: Shown::plain(""),
        mono: false,
    };
    if matches!(state.locked(), Some(Locked::Idle(_))) {
        blocks.push(neutral(s.locked_locked_after));
    }
    // What the lock before this build did to the vaults it held.
    let last = view.vaults.last_seal();
    for (said, line) in [
        (last.lost, s.locked_changes_lost),
        (last.no_seed, s.locked_changes_no_seed),
    ] {
        if said {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::plain(line),
                size: CautionSize::Body,
            }));
        }
    }
    if last.step_dropped {
        blocks.push(Block::Caution(CautionModel {
            text: Shown::plain(s.locked_step_dropped),
            size: CautionSize::Body,
        }));
    }
    let files = view.session.outbox();
    if let Some(off) = idle::power_off_ms(view, !files.is_empty()) {
        let left = off.saturating_sub(idle::idle_ms(state, view));
        let line = fill(s.locked_power_off_countdown, &[&clock(left)]);
        blocks.push(Block::Fact {
            label: Shown::made(Text::of(&line)),
            value: Shown::plain(""),
            mono: false,
        });
    }
    if files.is_empty() {
        return;
    }
    let n = files.len().to_string();
    let line = fill(
        s.locked_no_power_off,
        &[&n, Words::of(s, view.facts.medium).for_the()],
    );
    blocks.push(Block::Caution(CautionModel {
        text: Shown::made(Text::of(&line)),
        size: CautionSize::Body,
    }));
    let secrets = files.iter().filter(|f| f.secret).count();
    if secrets > 0 {
        let line = fill(s.locked_secret_waiting, &[&secrets.to_string()]);
        blocks.push(Block::Lost(CautionModel {
            text: Shown::made(Text::of(&line)),
            size: CautionSize::Body,
        }));
    }
    for file in files.iter().take(5) {
        blocks.push(if file.secret {
            Block::Lost(CautionModel {
                text: Shown::made(file.name.clone()),
                size: CautionSize::Body,
            })
        } else {
            Block::Fact {
                label: Shown::made(file.name.clone()),
                value: Shown::plain(""),
                mono: true,
            }
        });
    }
}

/// What the idle warning says (`main`'s `idle_warn_sheet`, `sheets.rs:1705`): the minutes without
/// input and when it locks, what is wiped, what is kept nowhere else, the files kept, and what
/// follows. The vault rows are the open vaults and the changes sealed.
fn idle_warn_blocks<'s>(
    state: &State,
    view: &View<'s>,
    s: &Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let fact = |label: &'static str, value: String| Block::Fact {
        label: Shown::plain(label),
        value: Shown::made(Text::of(&value)),
        mono: false,
    };
    let said = fill(
        s.idle_warn_no_input,
        &[
            &minutes(s, state.warn_min()),
            &minutes(s, u64::from(view.settings.idle_lock_min)),
        ],
    );
    blocks.push(Block::Fact {
        label: Shown::made(Text::of(&said)),
        value: Shown::plain(""),
        mono: false,
    });
    let (keys, key) = counted(
        view.session.keys().all().count(),
        s.idle_warn_key,
        s.idle_warn_keys,
    );
    let (wallets, wallet) = counted(
        view.session.wallets().len(),
        s.idle_warn_wallet,
        s.idle_warn_wallets,
    );
    let (vaults, vault) = counted(
        view.vaults.open_names().len(),
        s.idle_warn_vault,
        s.idle_warn_vaults,
    );
    blocks.push(fact(
        s.idle_warn_wiped,
        fill(
            s.idle_warn_open,
            &[&keys, key, &wallets, wallet, &vaults, vault],
        ),
    ));
    // The changes the idle lock seals, and those it loses: every name the warning lists as kept
    // nowhere is under Not sealed, none under Sealed.
    let lost = idle_loses(view);
    let join = |names: Vec<&Text>| {
        names
            .iter()
            .map(|n| n.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let sealed: Vec<&Text> = view
        .vaults
        .unsealed()
        .iter()
        .filter(|n| !lost.contains(n))
        .collect();
    if !sealed.is_empty() {
        blocks.push(fact(
            s.idle_warn_sealed,
            format!(
                "{} \u{b7} {}",
                join(sealed),
                Words::of(s, view.facts.medium).for_the()
            ),
        ));
    }
    if !lost.is_empty() {
        blocks.push(fact(s.vault_not_sealed, join(lost)));
    }
    let nowhere: Vec<String> = wiped(s, view, Leaving::Idle)
        .into_iter()
        .filter(|l| l.nowhere)
        .filter_map(|l| l.line.as_str().split(" \u{b7} ").next().map(str::to_owned))
        .collect();
    if !nowhere.is_empty() {
        blocks.push(Block::Lost(CautionModel {
            text: Shown::made(Text::of(&format!(
                "{}: {}",
                s.idle_warn_nowhere,
                nowhere.join(", ")
            ))),
            size: CautionSize::Body,
        }));
    }
    let medium = view.facts.medium;
    blocks.push(fact(
        s.idle_warn_kept,
        format!(
            "{} {} \u{b7} {} {}",
            view.session.inbox().len(),
            Words::of(s, medium).from_the(),
            view.session.outbox().len(),
            Words::of(s, medium).for_the()
        ),
    ));
    let off = view.settings.idle_off_min;
    let then = if off == 0 || view.mode.online {
        String::from(s.idle_warn_no_power)
    } else {
        fill(
            s.idle_warn_power_off,
            &[&off.to_string(), Words::of(s, medium).for_the()],
        )
    };
    blocks.push(fact(s.idle_warn_then, then));
}

impl Power {
    /// The failed self-test's page: the check that did not reproduce and the one way out. None
    /// while the self-test has not failed.
    #[must_use]
    pub fn failed<'s>(state: &State, view: &View<'s>, show: &Show<'s>) -> Option<FailedModel<'s>> {
        let SelfTest::Failed(check) = view.facts.selftest else {
            return None;
        };
        let s = show.strings();
        Some(FailedModel {
            title: Shown::plain(s.selftest_failed_title),
            row: Shown::plain(s.selftest_check_row),
            check: Shown::plain(check),
            exit: button(
                state,
                view,
                Shown::plain(s.selftest_exit),
                Style::Filled,
                Press::PowerOff,
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use faraday_app_test::TestView;
    use faraday_testkit::test_seeds;

    use super::*;

    /// The Lock sheet, a mode change's or the plain one, as a person reads it: its body's lines, each tagged by
    /// kind, and its buttons with whether each is the Filled one.
    fn read(view: &TestView, mode: Option<u8>) -> (Vec<String>, Vec<(String, bool)>) {
        let mut state = State::new(Some(Which::LockAsk));
        state.set_mode_change(mode);
        read_state(view, &state)
    }

    /// A sheet as `read` gives it, with its head's title first as `head:`, from any state.
    fn read_state(view: &TestView, state: &State) -> (Vec<String>, Vec<(String, bool)>) {
        view.showing(|view, show| {
            let model = <Power as Present>::present(state, view, show);
            let sheet = model.sheet.expect("the Lock sheet is up").sheet;
            let body = sheet
                .head
                .iter()
                .map(|h| format!("head:{}", h.title.as_str()))
                .chain(sheet.body.0.iter().map(|b| match b {
                    Block::Headline(t) => format!("headline:{}", t.as_str()),
                    Block::Heading(t) => format!("heading:{}", t.as_str()),
                    Block::Fact { label, value, .. } if value.as_str().is_empty() => {
                        format!("fact:{}", label.as_str())
                    }
                    Block::Fact { label, value, .. } => {
                        format!("fact:{}={}", label.as_str(), value.as_str())
                    }
                    Block::Lost(c) => format!("lost:{}", c.text.as_str()),
                    Block::Caution(c) => format!("caution:{}", c.text.as_str()),
                    Block::Hold(h) => format!("hold:{}", h.label.as_str()),
                    _ => "other".to_owned(),
                }))
                .collect();
            let foot = sheet
                .foot
                .items
                .iter()
                .map(|b| (b.label.as_str().to_owned(), b.style == Style::Filled))
                .collect();
            (body, foot)
        })
    }

    /// Invariant: The sheet of a stick that came in while a key is held names the stick, says nothing has been read from it, lists the key as wiped, and its Filled button says how many keys the lock takes from memory; Scan it as a QR code instead is offered only where a spend waits for its transaction.
    /// Regression: The stick raised the plain Lock sheet, which named neither the stick nor the cost and had no way to scan the transaction instead.
    /// Owner: app
    #[test]
    fn the_stick_sheet_names_the_stick_and_what_the_lock_costs() {
        use faraday_port::storage::{StickId, StickInfo, StickMake};
        let seed = test_seeds()[0];
        let view = TestView::device()
            .with_key(seed)
            .with_sticks(vec![StickInfo {
                id: StickId(Text::of("a")),
                label: Text::of("KINGSTON"),
                boot: false,
                serial: None,
                files: Vec::new(),
                vaults: Vec::new(),
                make: StickMake::default(),
            }]);
        for scan in [true, false] {
            let state = State::new(Some(Which::Stick { scan }));
            let (body, foot) = read_state(&view, &state);
            assert_eq!(body[0], "head:A stick is attached");
            assert_eq!(
                body[1],
                "heading:KINGSTON \u{b7} nothing has been read from it"
            );
            assert!(body.contains(&format!("lost:{} \u{b7} nowhere else", seed.name)));
            let lock = "Lock and use stick \u{b7} 1 key leaves memory";
            assert_eq!(foot.last(), Some(&(lock.to_owned(), true)));
            let offered = foot
                .iter()
                .any(|(label, _)| label == "Scan it as a QR code instead");
            assert_eq!(offered, scan);
        }
    }

    /// Invariant: The Lock sheet of a mode change is headed "Change to X?" and its Filled button reads "Lock and use X" with the mode asked, and it offers Not now beside it and never "Lock without sealing" (no vault can be open).
    /// Regression: The sheet says "Lock" whatever was asked, names the wrong mode, or offers a lock without sealing that loses nothing.
    /// Owner: app
    #[test]
    fn the_mode_change_sheet_names_the_mode_asked() {
        let (body, foot) = read(&TestView::device(), Some(1));
        assert!(body.contains(&"headline:Change to Mainnet?".to_owned()));
        assert_eq!(
            foot,
            [
                ("Not now".to_owned(), false),
                ("Lock and use Mainnet".to_owned(), true)
            ]
        );
    }

    /// Invariant: A key with no checked copy is listed under what is wiped by its name as nowhere else, in the error tone, on a mode change's Lock sheet and on the plain Lock sheet, which offers Cancel and Lock alone.
    /// Regression: A key kept nowhere else is left off the list, drawn in the warning tone, or the plain Lock lists nothing and offers a Lock without saving that loses no less.
    /// Owner: app
    #[test]
    fn a_key_kept_nowhere_else_is_listed_in_the_error_tone_on_both_lock_sheets() {
        let seed = test_seeds()[0];
        let view = TestView::device().with_key(seed);
        for mode in [Some(2), None] {
            let (body, foot) = read(&view, mode);
            let at = body
                .iter()
                .position(|l| l == "heading:Wiped from memory")
                .expect("the wiped list");
            assert_eq!(
                body[at + 1],
                format!("lost:{} \u{b7} nowhere else", seed.name)
            );
            // Neither sheet offers a lock without sealing: no vault can be open.
            assert!(foot.iter().all(|(label, _)| !label.contains("without")));
        }
    }

    /// Invariant: The Lock sheet does not say a Lock loses what a sealing Lock keeps (a vault's changes) while the answers are pooled, and names a loss its Lock does cost.
    /// Regression: The sheet drew a line for every loss the session asks first about, so it told the person a sealing Lock loses a vault's changes when it seals them.
    /// Owner: app
    #[test]
    fn the_lock_sheet_leaves_out_what_a_sealing_lock_keeps() {
        use faraday_kernel::{Holds, Loss, Losses};
        let changes = Holds {
            asks_first: Losses::one(
                Loss::new("vaults.changes", |s| s.flow_loss_vault_changes).kept_by_seal(),
            ),
            ..Holds::NONE
        };
        let keys = Holds {
            asks_first: Losses::one(Loss::new("create.keys", |s| s.flow_loss_key_nowhere)),
            ..Holds::NONE
        };
        for mode in [Some(2), None] {
            let (body, _) = read(&TestView::device().with_holds(changes), mode);
            assert!(
                body.iter().all(|l| !l.contains("a vault with changes")),
                "{body:?}"
            );
            let (body, _) = read(&TestView::device().with_holds(changes.merge(keys)), mode);
            assert!(
                body.contains(&"lost:Lock loses a key kept nowhere".to_owned()),
                "{body:?}"
            );
        }
    }

    /// Invariant: The Lock sheet names each vault a sealing Lock cannot seal and how far over the ceiling it is, says when the seals wait for randomness, and in either case offers Lock without sealing in place of the sealing Lock, on the plain sheet and on a mode change's; with the answers in the pool it offers the sealing Lock alone.
    /// Regression: The sheet offered a Lock that could only lose a vault's changes, or never named the vault, so the person could not tell what Lock without sealing would let go.
    /// Owner: app
    #[test]
    fn the_lock_sheet_names_a_vault_that_will_not_fit_and_offers_lock_without_sealing() {
        use faraday_kernel::vaults::LockBlock;
        let block = |over| LockBlock {
            name: Text::of("a.kdbx"),
            over,
            short: None,
            moved: None,
        };
        let labels =
            |foot: &[(String, bool)]| foot.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>();
        for mode in [None, Some(2)] {
            let view = TestView::device()
                .with_seeded()
                .with_answers(5)
                .with_vault_seal(vec![block(Some(12))], 5);
            let (body, foot) = read(&view, mode);
            assert!(body.contains(
                &"lost:a.kdbx cannot be sealed: its changes are 12 bytes over the most a vault holds"
                    .to_owned()
            ));
            assert!(labels(&foot).contains(&"Lock without sealing".to_owned()));
            assert!(!labels(&foot).contains(&"Lock".to_owned()));

            let view = TestView::device()
                .with_seeded()
                .with_answers(5)
                .with_vault_seal(vec![block(None)], 5);
            let (body, _) = read(&view, mode);
            assert!(body.contains(&"lost:a.kdbx: cannot be written as it is".to_owned()));

            // The pool short of what the seals take: the sheet says it waits.
            let view = TestView::device()
                .with_seeded()
                .with_answers(4)
                .with_vault_seal(Vec::new(), 5);
            let (body, foot) = read(&view, mode);
            assert!(body.contains(&"lost:Waiting for randomness".to_owned()));
            assert!(labels(&foot).contains(&"Lock without sealing".to_owned()));

            // The pool holds them: the sealing Lock alone.
            let view = TestView::device()
                .with_seeded()
                .with_answers(5)
                .with_vault_seal(Vec::new(), 5);
            let (body, foot) = read(&view, mode);
            assert!(!body.iter().any(|l| l.starts_with("lost:")));
            assert!(!labels(&foot).contains(&"Lock without sealing".to_owned()));
        }
    }

    /// Invariant: A vault whose last seal ran out of memory is named on the Lock sheet with what it needs, and the sheet offers Lock without saving beside Lock, so the person can try again or let the changes go; with a vault that would be lost as well, Lock without saving takes the sealing Lock's place.
    /// Regression: After a seal stopped for memory the sheet named nothing and offered only Cancel and Lock, which failed the same way every press, so only a power-off got out and it lost the changes.
    /// Owner: app
    #[test]
    fn a_vault_short_of_memory_is_named_with_lock_and_lock_without_saving() {
        use faraday_kernel::vaults::LockBlock;
        let short = LockBlock {
            name: Text::of("a.kdbx"),
            over: None,
            short: Some(900),
            moved: None,
        };
        let labels =
            |foot: &[(String, bool)]| foot.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>();
        for mode in [None, Some(2)] {
            let view = TestView::device()
                .with_seeded()
                .with_answers(5)
                .with_vault_seal(vec![short.clone()], 5);
            let (body, foot) = read(&view, mode);
            assert!(body.contains(
                &"lost:a.kdbx: memory is short. Needs 900\u{a0}MiB, which this computer cannot spare"
                    .to_owned()
            ));
            let shown = labels(&foot);
            assert!(shown.contains(&"Lock without saving".to_owned()));
            assert!(!shown.contains(&"Lock without sealing".to_owned()));
            // Lock stays, last: the plain sheet's "Lock", the mode change's "Lock and use".
            assert!(shown.last().is_some_and(|l| l.starts_with("Lock")));

            let lost = LockBlock {
                name: Text::of("b.kdbx"),
                over: None,
                short: None,
                moved: None,
            };
            let view = TestView::device()
                .with_seeded()
                .with_answers(5)
                .with_vault_seal(vec![short.clone(), lost], 5);
            let (_, foot) = read(&view, mode);
            let labels = labels(&foot);
            assert!(labels.contains(&"Lock without saving".to_owned()));
            assert!(
                !labels
                    .iter()
                    .any(|l| l == "Lock" || l.starts_with("Lock and"))
            );
        }
    }

    /// Invariant: A vault past the ceiling and another that only waits for it (an item moved out of it) leave the Lock sheet's one button reading "Lock without sealing"; only a vault short of memory makes it read "Lock without saving".
    /// Regression: The moved vault counted as short of memory, so the sheet's button read "Lock without saving" over a vault that was only over the ceiling.
    /// Owner: app
    #[test]
    fn a_moved_vault_does_not_make_the_lock_sheet_say_memory_is_short() {
        use faraday_kernel::vaults::LockBlock;
        let over = LockBlock {
            name: Text::of("b.kdbx"),
            over: Some(7),
            short: None,
            moved: None,
        };
        let moved = LockBlock {
            name: Text::of("a.kdbx"),
            over: None,
            short: None,
            moved: Some(Text::of("b.kdbx")),
        };
        let view = TestView::device()
            .with_seeded()
            .with_answers(5)
            .with_vault_seal(vec![over, moved], 5);
        let (_, foot) = read(&view, None);
        let labels: Vec<_> = foot.iter().map(|(l, _)| l.as_str()).collect();
        assert!(labels.contains(&"Lock without sealing"));
        assert!(!labels.contains(&"Lock without saving"));
    }

    /// Invariant: The Power sheet offers plain Restart and Power off while nothing would be lost, and with a file waiting for the stick or a key kept nowhere else it offers only Holds to restart and to power off (no plain button beside them), under the Power head and a "Wiped from memory" list; Faraday Demo offers no Restart.
    /// Regression: One press leaves over a waiting file or an only copy, or the hold is offered with nothing to lose, or the desktop app offers a restart.
    /// Owner: app
    /// Holds: main `sheets.rs:1871-1925` (`power_sheet`); the vault-changes case is open.
    #[test]
    fn leaving_takes_a_hold_only_where_something_would_be_lost() {
        let sheet = State::new(Some(Which::Power));
        let (body, foot) = read_state(&TestView::device(), &sheet);
        assert_eq!(body[0], "head:Power");
        assert!(!body.iter().any(|l| l.starts_with("hold:")));
        let labels: Vec<_> = foot.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, ["Cancel", "Restart", "Power off"]);

        for view in [
            TestView::device().with_outbox_file(),
            TestView::device().with_key(test_seeds()[0]),
        ] {
            let (body, foot) = read_state(&view, &sheet);
            assert!(body.contains(&"hold:Hold to restart".to_owned()));
            assert!(body.contains(&"hold:Hold to power off".to_owned()));
            assert!(body.contains(&"heading:Wiped from memory".to_owned()));
            let labels: Vec<_> = foot.iter().map(|(l, _)| l.as_str()).collect();
            assert_eq!(labels, ["Cancel"]);
        }

        let (body, foot) = read_state(&TestView::demo().with_outbox_file(), &sheet);
        assert!(body.contains(&"hold:Hold to quit".to_owned()));
        assert!(!body.iter().any(|l| l.contains("restart")));
        assert_eq!(foot.len(), 1);
        let (_, foot) = read_state(&TestView::demo(), &sheet);
        assert_eq!(foot.last().map(|f| f.0.as_str()), Some("Quit"));
        assert!(!foot.iter().any(|(l, _)| l == "Restart"));
    }

    /// Invariant: The Locked sheet raised by the idle power-off with files waiting and no lock before it says "Not locked", with the no-power-off line and the files; after an idle lock it says "Locked", why, and the power-off countdown that continues from the idle time the lock carried.
    /// Regression: The sheet says "Locked" when nothing was locked, or leaves out the files that keep the device on, or the countdown restarts at the full time.
    /// Owner: app
    /// Holds: main `sheets.rs:1809-1868` (`locked_sheet`), `idle.rs:66-90` (`followed_lock`, `ms`).
    #[test]
    fn the_locked_sheet_says_whether_a_lock_happened_and_lists_the_waiting_files() {
        let waiting = TestView::device().with_outbox_file();
        let (body, _) = read_state(&waiting, &State::new(Some(Which::Locked)));
        assert_eq!(body[0], "head:Not locked");
        assert!(
            body.iter()
                .any(|l| l.contains("no power-off until written"))
        );
        assert!(
            body.iter()
                .any(|l| l.starts_with("fact:") || l.starts_with("lost:"))
        );
        assert!(!body.iter().any(|l| l.contains("Powers off in")));

        // An idle lock after 30 minutes, power-off at 60: the device has 30 minutes left, less
        // what has passed since.
        let mut after = State::after_lock(Locked::Idle(30 * 60_000));
        after.set_since(1000);
        let view = |now| TestView::device().with_idle(30, 60).with_now(now);
        let (body, _) = read_state(&view(1000), &after);
        assert_eq!(body[0], "head:Locked");
        assert!(
            body.iter()
                .any(|l| l.contains("Locked after a time without input"))
        );
        assert!(body.contains(&"fact:Powers off in 30:00 without input".to_owned()));
        let (body, _) = read_state(&view(121_000), &after);
        assert!(body.iter().any(|l| l.contains("Powers off in 28:00")));

        // The idle power-off held back after a lock the person asked for: nothing idle locked.
        let (body, _) = read_state(&waiting, &State::after_lock(Locked::Asked));
        assert_eq!(body[0], "head:Not locked");
        assert!(!body.iter().any(|l| l.contains("Locked after")));
    }

    /// Invariant: The Lock sheet lists a key or wallet as kept in a vault only while an open vault holds it, a key held for its backup has its own line and no Make a new wallet line, and a wallet whose vault record is gone is kept nowhere else.
    /// Regression: The sheet read a deleted vault wallet as kept in its vault, every vault key as nowhere else, and any held key as Make a new wallet ending.
    /// Owner: app
    #[test]
    fn the_lock_sheet_says_what_the_open_vaults_hold_and_names_no_make_that_is_not_under_way() {
        let seeds = test_seeds();
        let kit = faraday_testkit::kits()[0].clone();
        let name = kit.name;
        let view = TestView::device()
            .with_key(seeds[0])
            .with_key(seeds[1])
            .with_held_key()
            .with_loaded_wallet_from_vault(kit.clone(), "Home")
            .with_vault_holding("Home", &[], &[0]);
        let (body, _) = read(&view, None);
        assert_eq!(
            body.iter()
                .filter(|l| l.starts_with("lost:") || l.starts_with("fact:"))
                .cloned()
                .collect::<Vec<_>>(),
            vec![
                format!("lost:{} \u{b7} nowhere else", seeds[1].name),
                format!("lost:{name} \u{b7} nowhere else"),
                format!("fact:{} \u{b7} in Home", seeds[0].name),
            ]
        );
        let view = TestView::device()
            .with_loaded_wallet_from_vault(kit, "Home")
            .with_vault_holding("Home", &[0], &[]);
        let (body, _) = read(&view, None);
        assert!(body.contains(&format!("fact:{name} \u{b7} in Home")));
    }

    /// Invariant: Power off takes a hold while an open vault has changes a seal would write, even where every key is kept in a vault, and the sheet names that vault.
    /// Regression: A key kept in an open vault made the sheet a plain Power off, and one press lost the vault's unsealed entries.
    /// Owner: app
    #[test]
    fn power_off_holds_and_names_an_open_vault_with_unsealed_changes() {
        let seeds = test_seeds();
        let view = TestView::device()
            .with_key(seeds[0])
            .with_vault_holding("Home", &[], &[0]);
        let sheet = State::new(Some(Which::Power));
        let (body, _) = read_state(&view, &sheet);
        assert!(!body.iter().any(|l| l.starts_with("hold:")));
        let view = view.with_unsealed_vaults(&["Home"]);
        let (body, _) = read_state(&view, &sheet);
        assert!(body.contains(&"hold:Hold to power off".to_owned()));
        assert!(body.contains(&"lost:Home \u{b7} Changes not sealed".to_owned()));
    }

    /// Invariant: The Lock sheet and the idle warning say nothing of an open vault whose changes the lock seals, while Power off still names it and holds.
    /// Regression: Both sheets listed "{vault} \u{b7} Changes not sealed" and "Kept nowhere: {vault}" for a vault the lock seals, so the person was told the lock would lose it.
    /// Owner: app
    #[test]
    fn a_vault_the_lock_seals_is_not_named_as_lost_by_the_lock_sheet_or_the_idle_warning() {
        let view = TestView::device()
            .with_seeded()
            .with_answers(5)
            .with_vault_seal(Vec::new(), 1)
            .with_unsealed_vaults(&["Home"]);
        for which in [Which::LockAsk, Which::IdleWarn] {
            let (body, _) = read_state(&view, &State::new(Some(which)));
            assert!(
                !body
                    .iter()
                    .any(|l| l.starts_with("lost:") && l.contains("Home")),
                "{which:?}: {body:?}"
            );
        }
        let (body, _) = read_state(&view, &State::new(Some(Which::Power)));
        assert!(body.contains(&"lost:Home \u{b7} Changes not sealed".to_owned()));
        assert!(body.contains(&"hold:Hold to power off".to_owned()));
    }

    /// Invariant: Where the seals wait for randomness, a labelled vault the lock would lose is named once on the Lock sheet, and a vault only waiting is named as unsealed.
    /// Regression: The sheet named a vault by its block's file and again by its label.
    /// Owner: app
    #[test]
    fn a_labelled_vault_is_named_once_on_the_lock_sheet_while_the_seals_wait() {
        use faraday_kernel::vaults::LockBlock;
        let view = TestView::device()
            .with_vault_seal(
                vec![LockBlock {
                    name: Text::of("Home"),
                    over: Some(12),
                    short: None,
                    moved: None,
                }],
                3,
            )
            .with_unsealed_vaults(&["Home", "Work"]);
        let (body, _) = read(&view, None);
        let named = |what: &str| body.iter().filter(|l| l.contains(what)).count();
        assert_eq!(named("Home"), 1, "{body:?}");
        assert_eq!(named("Work \u{b7} Changes not sealed"), 1, "{body:?}");
    }

    /// Invariant: A vault the sealing lock would lose, past the ceiling, is named once by the Lock sheet and by the idle warning, which draws no block lines, even where the seals do not wait for randomness.
    /// Regression: The idle warning skipped the vault because a block line was assumed to name it, so the idle lock lost a vault's changes with no word of it.
    /// Owner: app
    #[test]
    fn a_vault_past_the_ceiling_is_named_by_the_lock_sheet_and_the_idle_warning() {
        use faraday_kernel::vaults::LockBlock;
        let view = TestView::device()
            .with_seeded()
            .with_answers(5)
            .with_vault_seal(
                vec![LockBlock {
                    name: Text::of("Home"),
                    over: Some(12),
                    short: None,
                    moved: None,
                }],
                1,
            )
            .with_unsealed_vaults(&["Home"]);
        for which in [Which::LockAsk, Which::IdleWarn] {
            let (body, _) = read_state(&view, &State::new(Some(which)));
            let named = body
                .iter()
                .filter(|l| l.starts_with("lost:") && l.contains("Home"))
                .count();
            assert_eq!(named, 1, "{which:?}: {body:?}");
        }
    }

    /// Invariant: The Locked sheet says what the lock before it did to the vaults: that a vault's changes were not saved, and that a vault was sealed at its earlier memory step; and nothing of either after a lock that did neither.
    /// Regression: The Locked sheet had no vault lines, so a lock that lost a vault's changes was followed by a sheet that did not say so.
    /// Owner: app
    #[test]
    fn the_locked_sheet_names_a_vault_lost_and_a_memory_step_dropped() {
        use faraday_kernel::vaults::LastSeal;
        let locked = State::new(Some(Which::Locked));
        let (quiet, _) = read_state(&TestView::device(), &locked);
        assert!(!quiet.iter().any(|l| l.contains("vault")), "{quiet:?}");
        let view = TestView::device().with_last_seal(LastSeal {
            lost: true,
            no_seed: false,
            step_dropped: true,
        });
        let (body, _) = read_state(&view, &locked);
        assert!(
            body.iter()
                .any(|l| l.starts_with("lost:Changes to a vault were not saved"))
        );
        assert!(
            body.iter()
                .any(|l| l.starts_with("caution:A vault was sealed at its earlier memory"))
        );
        // An idle lock with no randomness says so, and not that the changes did not fit.
        let view = TestView::device().with_last_seal(LastSeal {
            lost: false,
            no_seed: true,
            step_dropped: false,
        });
        let (body, _) = read_state(&view, &locked);
        assert!(
            body.iter().any(|l| l
                .starts_with("lost:Changes to a vault were not saved. There was no randomness")),
            "{body:?}"
        );
        assert!(!body.iter().any(|l| l.contains("did not fit")), "{body:?}");
    }

    /// Invariant: The idle warning counts the open vaults and names the vaults whose changes the idle lock seals, or says they are not sealed where there is no seed to seal with; no vault it lists as kept nowhere is also listed as sealed.
    /// Regression: The warning counted no open vault ("0 vaults"), named no changes, and listed a vault past the ceiling under Sealed beside "Kept nowhere".
    /// Owner: app
    #[test]
    fn the_idle_warning_counts_open_vaults_and_names_the_changes_sealed() {
        use faraday_kernel::vaults::LockBlock;
        let warn = State::new(Some(Which::IdleWarn));
        let base = || {
            TestView::device()
                .with_open_vaults(&["Home", "Work"])
                .with_unsealed_vaults(&["Home"])
        };
        // Each row the idle warning has, by its name, as `label=value`.
        let row = |body: &[String], label: &str| -> Option<String> {
            body.iter()
                .find_map(|l| l.strip_prefix(&format!("fact:{label}=")).map(str::to_owned))
        };
        let nowhere = |body: &[String]| -> Option<String> {
            body.iter()
                .find_map(|l| l.strip_prefix("lost:Kept nowhere: ").map(str::to_owned))
        };
        // A seed and answers: the change is sealed, nothing is lost, and both vaults are counted.
        let (body, _) = read_state(&base().with_seeded().with_answers(5), &warn);
        assert_eq!(
            row(&body, "Sealed").as_deref(),
            Some("Home \u{b7} for the stick"),
            "{body:?}"
        );
        assert_eq!(row(&body, "Not sealed"), None, "{body:?}");
        assert!(
            row(&body, "Wiped").is_some_and(|v| v.contains("2 open vaults")),
            "{body:?}"
        );
        // No seed: nothing is sealed, and the changed vault is lost.
        let (body, _) = read_state(&base(), &warn);
        assert_eq!(row(&body, "Sealed"), None, "{body:?}");
        assert_eq!(
            row(&body, "Not sealed").as_deref(),
            Some("Home"),
            "{body:?}"
        );
        // Past the ceiling with a seed: lost, so under Not sealed and not under Sealed.
        let block = || LockBlock {
            name: Text::of("Home"),
            over: Some(12),
            short: None,
            moved: None,
        };
        let seeded = || base().with_seeded().with_answers(5);
        let over = seeded().with_vault_seal(vec![block()], 1);
        let (body, _) = read_state(&over, &warn);
        assert_eq!(
            row(&body, "Not sealed").as_deref(),
            Some("Home"),
            "{body:?}"
        );
        assert_eq!(row(&body, "Sealed"), None, "{body:?}");
        // Another vault the lock does seal is named as sealed, and only that one.
        let both = || seeded().with_unsealed_vaults(&["Home", "Work"]);
        let (body, _) = read_state(&both().with_vault_seal(vec![block()], 1), &warn);
        assert_eq!(
            row(&body, "Not sealed").as_deref(),
            Some("Home"),
            "{body:?}"
        );
        assert_eq!(
            row(&body, "Sealed").as_deref(),
            Some("Work \u{b7} for the stick"),
            "{body:?}"
        );
        // An item moved from Work into Home, past the ceiling: the idle lock lets Work go with
        // Home, so both are lost, neither is sealed, and both are kept nowhere else.
        let moved = LockBlock {
            name: Text::of("Work"),
            over: None,
            short: None,
            moved: Some(Text::of("Home")),
        };
        let both_lost = both().with_vault_seal(vec![block(), moved.clone()], 1);
        let (body, _) = read_state(&both_lost, &warn);
        assert_eq!(
            row(&body, "Not sealed").as_deref(),
            Some("Home, Work"),
            "{body:?}"
        );
        assert_eq!(row(&body, "Sealed"), None, "{body:?}");
        let kept_nowhere = nowhere(&body).unwrap_or_default();
        assert!(
            kept_nowhere.contains("Home") && kept_nowhere.contains("Work"),
            "{body:?}"
        );
        // Moved into a vault that is only short of memory: the idle lock stops rather than
        // letting Work go, so Work is not named lost.
        let short = LockBlock {
            name: Text::of("Home"),
            over: None,
            short: Some(64),
            moved: None,
        };
        let held = both().with_vault_seal(vec![short, moved], 1);
        let (body, _) = read_state(&held, &warn);
        assert_eq!(row(&body, "Not sealed"), None, "{body:?}");
    }

    /// Invariant: The Power sheet's Kept list has a line for each open vault a power off leaves as it is (a copy outside the Outbox, no changes), and none for one with changes or one whose only copy is in the Outbox, which are on the wiped list.
    /// Regression: The Kept list said a new vault, open from its Outbox file, was "Already written", and a vault with changes was kept as well as lost.
    /// Owner: app
    #[test]
    fn the_power_sheet_keeps_each_open_vault_without_changes() {
        let power = State::new(Some(Which::Power));
        let view = TestView::device()
            .with_open_vaults(&["Home", "Work"])
            .with_unsealed_vaults(&["Work"])
            .with_outbox_vault("New.kdbx")
            .with_open_vault_from_outbox("New.kdbx");
        let (body, _) = read_state(&view, &power);
        let at = body
            .iter()
            .position(|l| l == "heading:Kept")
            .expect("a Kept list");
        let kept: Vec<&String> = body[at + 1..]
            .iter()
            .take_while(|l| !l.starts_with("heading:"))
            .collect();
        assert_eq!(kept, ["fact:Home \u{b7} Unchanged"], "{body:?}");
        assert!(body.contains(&"lost:Work \u{b7} Changes not sealed".to_owned()));
        assert!(
            body.contains(&"lost:New.kdbx \u{b7} nowhere else".to_owned()),
            "{body:?}"
        );
    }

    /// The lines under the sheet's Kept heading.
    fn kept_lines(body: &[String]) -> Vec<String> {
        body.iter()
            .skip_while(|l| *l != "heading:Kept")
            .skip(1)
            .take_while(|l| !l.starts_with("heading:"))
            .cloned()
            .collect()
    }

    /// Invariant: The Power sheet keeps an open vault the stick holds as "On {label} · current", and the plain Lock sheet says what the lock does to each open vault: seals one with changes, closes a read-only one as it is, has nothing more to seal in one sealed in the Outbox and nothing to seal in one written; the files for the stick are kept by a plain Lock and wiped by a mode change, which keeps no vault.
    /// Regression: Every vault read "Already written, nothing to seal" on both sheets, whatever it was, and a plain Lock listed the files it carries as wiped.
    /// Owner: app
    #[test]
    fn both_sheets_say_what_each_open_vault_keeps() {
        use faraday_kernel::vaults::Standing;
        let on = |label: &str| Standing {
            on_stick: Some(Text::of(label)),
            ..Default::default()
        };
        let view = TestView::device()
            .with_key(test_seeds()[0])
            .with_outbox_vault("New.kdbx")
            .with_open_vaults(&["Home", "Ro", "Work"])
            .with_open_vault_from_outbox("New.kdbx")
            .with_unsealed_vaults(&["Work"])
            .with_vault_standings(vec![
                on("STICK"),
                Standing {
                    read_only: true,
                    ..Default::default()
                },
                Standing {
                    changed: true,
                    ..Default::default()
                },
                Standing::default(),
            ]);
        let (power, _) = read_state(&view, &State::new(Some(Which::Power)));
        assert_eq!(
            kept_lines(&power),
            [
                "fact:Home \u{b7} On STICK \u{b7} current",
                "fact:Ro \u{b7} Unchanged"
            ],
            "{power:?}"
        );
        let (lock, _) = read(&view, None);
        assert_eq!(
            kept_lines(&lock),
            [
                "fact:Home \u{b7} Already written, nothing to seal",
                "fact:Ro \u{b7} Read only, closed as it is, nothing to seal",
                "fact:Work \u{b7} Sealed with all its items before the lock",
                "fact:New.kdbx \u{b7} Already sealed, no changes since, nothing more to seal",
                "fact:1 file for the stick",
            ],
            "{lock:?}"
        );
        let (moving, _) = read(&view, Some(2));
        assert!(kept_lines(&moving).is_empty(), "{moving:?}");
        assert!(
            moving.contains(&"lost:1 file for the stick".to_owned()),
            "{moving:?}"
        );
    }

    /// Invariant: A mode change's Lock sheet names a backup under way, which the move drops, in the error tone; the plain Lock sheet, whose lock carries it, does not.
    /// Regression: The mode change's sheet said nothing of a backup under way, and the move dropped it unannounced.
    /// Owner: app
    #[test]
    fn a_mode_change_names_the_backup_it_drops() {
        let loss = faraday_kernel::Loss::new("backup.key", |s| s.flow_loss_backup_key);
        let view = TestView::device().with_lost_by_move(faraday_kernel::Losses::one(loss));
        let line = "lost:Lock loses a key made and not yet written".to_owned();
        let (moving, _) = read(&view, Some(2));
        assert!(moving.contains(&line), "{moving:?}");
        let (plain, _) = read(&view, None);
        assert!(!plain.contains(&line), "{plain:?}");
    }

    /// Invariant: With a vault open, the Lock sheet a key kept nowhere asks for names that key as nowhere else.
    /// Regression: Lock asked first for an unsaved key with a vault open, and the sheet then listed nothing of it.
    /// Owner: app
    #[test]
    fn the_lock_sheet_names_the_key_an_open_vault_does_not_hold() {
        let seed = test_seeds()[0];
        let view = TestView::device()
            .with_key(seed)
            .with_open_vaults(&["Home"]);
        let (body, _) = read(&view, None);
        assert!(
            body.contains(&format!("lost:{} \u{b7} nowhere else", seed.name)),
            "{body:?}"
        );
    }
}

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
use faraday_present::lock_read::{Wiped, keys, keys_and_wallets, keys_and_wallets_on_sticks};
use faraday_present::{Present, offer};
use faraday_strings::{Strings, fill};
use faraday_text::Text;

use crate::{
    FailedModel, HOLD_LEAVE, HOLD_REMOVE, HOLD_RESTART, Model, Msg, Power, Press, State, Which,
    idle,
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
/// `kept`: a plain Lock carries the files for the stick, so it lists them there. A mode change
/// keeps nothing but the mode, so its sheet names all that goes, and says that a thing is safe only
/// where a stick holds it or a copy by hand was checked: the files of Files too, each open vault's
/// changes, though its lock seals them (the sealed file goes with the rest), or the whole vault
/// where no stick has it, the settings no stick has and a time set by hand.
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
    // Files goes with a change of mode alone: a stick still holds what was read from it, and
    // nothing holds a file that was scanned or made here.
    if leaving == Leaving::Move {
        let inbox = view.session.inbox();
        let read = inbox.iter().filter(|f| view.session.read_from_stick(f.id));
        let read = read.count();
        let from = Words::of(s, view.facts.medium).from_the();
        for (n, tail, nowhere) in [
            (inbox.len() - read, s.vaults_nowhere_else, true),
            (read, from, false),
        ] {
            let noun = if n == 1 {
                s.vaults_file
            } else {
                s.vaults_files
            };
            let dot = if nowhere { " \u{b7}" } else { "" };
            if n > 0 {
                lines.push(Wiped {
                    line: Text::of(&format!("{n} {noun}{dot} {tail}")),
                    nowhere,
                });
            }
        }
    }
    // An open vault with changes a seal would write: a power off does not seal, so they are lost,
    // and a mode change drops the file they are sealed into. A plain lock keeps that file, so its
    // sheet names one only where the seals wait for randomness or where a sealing lock would lose
    // it (`main`'s `kept_wiped_now`). Both lock sheets leave out a vault their block lines name as
    // lost, and the idle warning draws no block lines.
    let mut losing: Vec<&Text> = view
        .vaults
        .lock_blocks()
        .iter()
        .filter(|b| b.loses())
        .map(|b| &b.name)
        .collect();
    let mut named = |name: &Text| {
        let at = losing.iter().position(|n| **n == *name);
        at.map(|at| losing.remove(at)).is_some()
    };
    let mut vault = |name: &Text, what: &str| {
        lines.push(Wiped {
            line: Text::of(&format!("{} \u{b7} {what}", name.as_str())),
            nowhere: true,
        });
    };
    let changes = s.vaults_changes_not_sealed;
    match leaving {
        // A vault with no other copy goes whole, its changes with it, and is said to.
        Leaving::Power | Leaving::Move => {
            for (i, name) in view.vaults.open_names().iter().enumerate() {
                let blocked = leaving == Leaving::Move && named(name);
                if goes_whole(view, leaving, i, name) {
                    vault(name, s.vaults_nowhere_else);
                } else if standing(view, i, name).changed && !blocked {
                    vault(name, changes);
                }
            }
        }
        Leaving::LockAsk => {
            let waits = seal_waits(view);
            for name in view.vaults.unsealed() {
                if !named(name) && waits {
                    vault(name, changes);
                }
            }
        }
        Leaving::Idle => {
            let loses = idle_loses(view);
            let unsealed = view.vaults.unsealed().iter();
            for name in unsealed.filter(|name| loses.contains(name)) {
                vault(name, changes);
            }
        }
    }
    if matches!(leaving, Leaving::Power | Leaving::Move) {
        // A locked vault file that is in the Outbox alone has no other copy either.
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
    // What a change of mode drops and a plain lock carries: a backup under way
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
    if leaving == Leaving::Move {
        // The settings are the boot stick's again after it, and the time the computer's own clock.
        for (what, goes) in [
            (s.settings_settings, view.settings.kept_nowhere()),
            (s.lock_time_set, view.settings.time_set()),
        ] {
            if goes {
                lines.push(Wiped {
                    line: Text::of(&format!("{what} \u{b7} {}", s.vaults_nowhere_else)),
                    nowhere: true,
                });
            }
        }
        lines.extend(keys_and_wallets_on_sticks(view, s));
    } else {
        lines.extend(keys_and_wallets(view, s));
    }
    // What is nowhere else first, where it is read.
    lines.sort_by_key(|l| !l.nowhere);
    lines
}

/// Whether leaving loses all of open vault `i`: no stick is known to hold its file, and what is left
/// drops that file. A power off is asked of a vault whose file waits in the Outbox (a new vault's
/// does); a change of mode empties Files whole, so it is asked of any.
fn goes_whole(view: &View<'_>, leaving: Leaving, i: usize, name: &Text) -> bool {
    let Some(file) = view.vaults.open_sources().get(i) else {
        return false;
    };
    let dropped = match leaving {
        Leaving::Power => view.session.outbox().iter().any(|f| f.id == *file),
        Leaving::Move => !view.session.read_from_stick(*file),
        Leaving::LockAsk | Leaving::Idle => false,
    };
    dropped && standing(view, i, name).on_stick.is_none()
}

/// The open vaults whose source file is in the Outbox and on no stick known to hold it, by name.
fn outbox_only<'a>(view: &'a View<'_>) -> Vec<&'a Text> {
    let names = view.vaults.open_names().iter().enumerate();
    names
        .filter(|(i, name)| goes_whole(view, Leaving::Power, *i, name))
        .map(|(_, name)| name)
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
            if at.changed || outbox.contains(&name) {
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
        } else if outbox.contains(&name) {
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
                // A mode change: titled by the mode asked, Not now and Lock and use it, which gives
                // way to Lock without sealing as the plain Lock does (`main`, sheets.rs
                // `lock_ask_sheet`).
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
                // The plain Lock: Cancel and Lock.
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
                let title = if state.locked().is_some() {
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
    if state.locked().is_some() {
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
    use crate::Locked;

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
                    Block::Code(_) => "code".to_owned(),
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

    /// Invariant: The sheet of a stick that came in while a key is held lists the key as wiped, its Filled button says how many keys the lock takes from memory, and Scan it as a QR code instead is offered only where a spend waits for its transaction.
    /// Regression: The stick raised the plain Lock sheet, which named no cost and had no way to scan the transaction instead.
    /// Owner: app
    #[test]
    fn the_stick_sheet_says_what_the_lock_costs_and_offers_scan_only_where_asked() {
        let t = &faraday_strings::EN;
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
            assert!(body.contains(&format!(
                "lost:{} \u{b7} {}",
                seed.name, t.vaults_nowhere_else
            )));
            let noun =
                faraday_kernel::medium::Words::of(t, faraday_port::values::Medium::Stick).noun();
            let lock = fill(t.lock_lock_and_use_one_key, &[noun]);
            assert_eq!(foot.last(), Some(&(lock, true)));
            let offered = foot.iter().any(|(label, _)| label == t.lock_scan_instead);
            assert_eq!(offered, scan);
        }
    }

    /// Invariant: The Lock sheet of a mode change is headed "Change to X?" and its Filled button reads "Lock and use X" with the mode asked, and it offers Not now beside it and, with no vault open, not "Lock without sealing".
    /// Regression: The sheet says "Lock" whatever was asked, names the wrong mode, or offers a lock without sealing that loses nothing.
    /// Owner: app
    #[test]
    fn the_mode_change_sheet_names_the_mode_asked() {
        let t = &faraday_strings::EN;
        let (body, foot) = read(&TestView::device(), Some(1));
        let title = fill(t.mode_change_title, &[t.wallet_mainnet]);
        assert!(body.contains(&format!("headline:{title}")), "{body:?}");
        assert_eq!(
            foot,
            [
                (t.mode_not_now.to_owned(), false),
                (fill(t.mode_lock_and_use, &[t.wallet_mainnet]), true)
            ]
        );
    }

    /// Invariant: A key with no checked copy is listed under what is wiped by its name as nowhere else, in the error tone, on a mode change's Lock sheet and on the plain Lock sheet.
    /// Regression: A key kept nowhere else is left off the list, drawn in the warning tone, or one of the two sheets lists nothing.
    /// Owner: app
    #[test]
    fn a_key_kept_nowhere_else_is_listed_in_the_error_tone_on_both_lock_sheets() {
        let t = &faraday_strings::EN;
        let seed = test_seeds()[0];
        let view = TestView::device().with_key(seed);
        for mode in [Some(2), None] {
            let (body, _) = read(&view, mode);
            let at = body
                .iter()
                .position(|l| *l == format!("heading:{}", t.kept_sections_wiped))
                .expect("the wiped list");
            assert_eq!(
                body[at + 1],
                format!("lost:{} \u{b7} {}", seed.name, t.vaults_nowhere_else)
            );
        }
    }

    /// Invariant: The Lock sheet does not say a Lock loses what a sealing Lock keeps (a vault's changes) while the answers are pooled, and names a loss its Lock does cost.
    /// Regression: The sheet drew a line for every loss the session asks first about, so it told the person a sealing Lock loses a vault's changes when it seals them.
    /// Owner: app
    #[test]
    fn the_lock_sheet_leaves_out_what_a_sealing_lock_keeps() {
        let t = &faraday_strings::EN;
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
        let line = |what: &str| format!("lost:{}", fill(t.lock_sheet_loses, &[what]));
        for mode in [Some(2), None] {
            let (body, _) = read(&TestView::device().with_holds(changes), mode);
            assert!(!body.contains(&line(t.flow_loss_vault_changes)), "{body:?}");
            let (body, _) = read(&TestView::device().with_holds(changes.merge(keys)), mode);
            assert!(body.contains(&line(t.flow_loss_key_nowhere)), "{body:?}");
        }
    }

    /// Invariant: The Lock sheet names each vault a sealing Lock cannot seal and how far over the ceiling it is, says when the seals wait for randomness, and in either case offers Lock without sealing in place of the sealing Lock, on the plain sheet and on a mode change's; with the answers in the pool it offers the sealing Lock alone.
    /// Regression: The sheet offered a Lock that could only lose a vault's changes, or never named the vault, so the person could not tell what Lock without sealing would let go.
    /// Owner: app
    #[test]
    fn the_lock_sheet_names_a_vault_that_will_not_fit_and_offers_lock_without_sealing() {
        let t = &faraday_strings::EN;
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
            let over = fill(t.vault_cannot_seal, &["a.kdbx", "12"]);
            assert!(body.contains(&format!("lost:{over}")), "{body:?}");
            let without = t.vault_lock_without_sealing.to_owned();
            assert!(labels(&foot).contains(&without));
            assert!(!labels(&foot).contains(&t.vault_lock.to_owned()));

            let view = TestView::device()
                .with_seeded()
                .with_answers(5)
                .with_vault_seal(vec![block(None)], 5);
            let (body, _) = read(&view, mode);
            let unwritable = fill(t.vault_lock_unwritable, &["a.kdbx"]);
            assert!(body.contains(&format!("lost:{unwritable}")), "{body:?}");

            // The pool short of what the seals take: the sheet says it waits.
            let view = TestView::device()
                .with_seeded()
                .with_answers(4)
                .with_vault_seal(Vec::new(), 5);
            let (body, foot) = read(&view, mode);
            assert!(body.contains(&format!("lost:{}", t.waiting_for_randomness)));
            assert!(labels(&foot).contains(&t.vault_lock_without_sealing.to_owned()));

            // The pool holds them: the sealing Lock alone.
            let view = TestView::device()
                .with_seeded()
                .with_answers(5)
                .with_vault_seal(Vec::new(), 5);
            let (body, foot) = read(&view, mode);
            assert!(!body.iter().any(|l| l.starts_with("lost:")));
            assert!(!labels(&foot).contains(&t.vault_lock_without_sealing.to_owned()));
        }
    }

    /// Invariant: A vault whose last seal ran out of memory is named on the Lock sheet with what it needs, and the sheet offers Lock without saving beside Lock, so the person can try again or let the changes go; with a vault that would be lost as well, Lock without saving takes the sealing Lock's place.
    /// Regression: After a seal stopped for memory the sheet named nothing and offered only Cancel and Lock, which failed the same way every press, so only a power-off got out and it lost the changes.
    /// Owner: app
    #[test]
    fn a_vault_short_of_memory_is_named_with_lock_and_lock_without_saving() {
        let t = &faraday_strings::EN;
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
            let need = fill(t.vault_error_memory, &["900"]);
            let line = fill(t.vault_lock_short, &["a.kdbx", &need]);
            assert!(body.contains(&format!("lost:{line}")), "{body:?}");
            let shown = labels(&foot);
            assert!(shown.contains(&t.vault_lock_without_saving.to_owned()));
            assert!(!shown.contains(&t.vault_lock_without_sealing.to_owned()));
            // Lock stays, last: the plain sheet's Lock, the mode change's Lock and use.
            let lock = match mode {
                None => t.vault_lock.to_owned(),
                Some(_) => fill(t.mode_lock_and_use, &[t.wallet_testnet]),
            };
            assert_eq!(shown.last(), Some(&lock));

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
            assert!(labels.contains(&t.vault_lock_without_saving.to_owned()));
            assert!(!labels.iter().any(|l| {
                l == t.vault_lock || *l == fill(t.mode_lock_and_use, &[t.wallet_testnet])
            }));
        }
    }

    /// Invariant: The Power sheet offers plain Restart and Power off while nothing would be lost, and with a file waiting for the stick or a key kept nowhere else it offers only Holds to restart and to power off (no plain button beside them), over a list of what is wiped; Faraday Demo offers no Restart.
    /// Regression: One press leaves over a waiting file or an only copy, or the hold is offered with nothing to lose, or the desktop app offers a restart.
    /// Owner: app
    /// Holds: main `sheets.rs:1871-1925` (`power_sheet`); the vault-changes case is open.
    #[test]
    fn leaving_takes_a_hold_only_where_something_would_be_lost() {
        let t = &faraday_strings::EN;
        let sheet = State::new(Some(Which::Power));
        let hold_restart = format!("hold:{}", t.power_hold_restart);
        let hold_off = format!("hold:{}", t.power_hold_power_off);
        let (body, foot) = read_state(&TestView::device(), &sheet);
        assert!(!body.iter().any(|l| l.starts_with("hold:")));
        let labels: Vec<_> = foot.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, [t.power_cancel, t.power_restart, t.power_power_off]);

        for view in [
            TestView::device().with_outbox_file(),
            TestView::device().with_key(test_seeds()[0]),
        ] {
            let (body, foot) = read_state(&view, &sheet);
            assert!(body.contains(&hold_restart));
            assert!(body.contains(&hold_off));
            assert!(body.contains(&format!("heading:{}", t.kept_sections_wiped)));
            let labels: Vec<_> = foot.iter().map(|(l, _)| l.as_str()).collect();
            assert_eq!(labels, [t.power_cancel]);
        }

        let (body, foot) = read_state(&TestView::demo().with_outbox_file(), &sheet);
        assert!(body.contains(&format!("hold:{}", t.power_hold_quit)));
        assert!(!body.contains(&hold_restart));
        assert_eq!(foot.len(), 1);
        let (_, foot) = read_state(&TestView::demo(), &sheet);
        assert_eq!(foot.last().map(|f| f.0.as_str()), Some(t.power_quit));
        assert!(!foot.iter().any(|(l, _)| l == t.power_restart));
    }

    /// Invariant: The Locked sheet raised by the idle power-off with files waiting and no lock before it says it did not lock and why the device stays on, and lists the files, a secret one in the error tone; after an idle lock it says it locked, why, and the power-off countdown that continues from the idle time the lock carried.
    /// Regression: The sheet says it locked when nothing was locked, leaves out the files that keep the device on, names a secret waiting file as any other, or restarts the countdown at the full time (main 3cc36fdc4).
    /// Owner: app
    /// Holds: main `sheets.rs:1809-1868` (`locked_sheet`), `idle.rs:66-90` (`followed_lock`, `ms`).
    #[test]
    fn the_locked_sheet_says_whether_a_lock_happened_and_lists_the_waiting_files() {
        let t = &faraday_strings::EN;
        let waiting = TestView::device()
            .with_outbox_named("spend.psbt")
            .with_outbox_named("key.txt")
            .with_secret_file("key.txt");
        let (body, _) = read_state(&waiting, &State::new(Some(Which::Locked)));
        assert_eq!(body[0], format!("head:{}", t.locked_not_locked));
        let medium = faraday_kernel::medium::Words::of(t, faraday_port::values::Medium::Stick);
        let stays = fill(t.locked_no_power_off, &["2", medium.for_the()]);
        assert!(body.contains(&format!("caution:{stays}")), "{body:?}");
        assert!(body.contains(&"fact:spend.psbt".to_owned()), "{body:?}");
        let secrets = fill(t.locked_secret_waiting, &["1"]);
        assert!(body.contains(&format!("lost:{secrets}")), "{body:?}");
        assert!(body.contains(&"lost:key.txt".to_owned()), "{body:?}");
        let countdown = t.locked_power_off_countdown.split("{}").next();
        let counts = |l: &String| countdown.is_some_and(|c| l.contains(c));
        assert!(!body.iter().any(counts), "{body:?}");

        // An idle lock after 30 minutes, power-off at 60: the device has 30 minutes left, less
        // what has passed since.
        let mut after = State::after_lock(Locked::Idle(30 * 60_000));
        after.set_since(1000);
        let view = |now| TestView::device().with_idle(30, 60).with_now(now);
        let left = |m: &str| format!("fact:{}", fill(t.locked_power_off_countdown, &[m]));
        let (body, _) = read_state(&view(1000), &after);
        assert_eq!(body[0], format!("head:{}", t.locked_locked));
        assert!(body.contains(&format!("fact:{}", t.locked_locked_after)));
        assert!(body.contains(&left("30:00")), "{body:?}");
        let (body, _) = read_state(&view(121_000), &after);
        assert!(body.contains(&left("28:00")), "{body:?}");
    }

    /// Invariant: The Lock sheet lists a key or wallet as kept in a vault only while an open vault holds it, a wallet whose vault record is gone as kept nowhere else, and what is kept nowhere else first and in the error tone.
    /// Regression: The sheet read a deleted vault wallet as kept in its vault, every vault key as nowhere else, or listed what is kept first.
    /// Owner: app
    #[test]
    fn the_lock_sheet_says_what_the_open_vaults_hold() {
        let t = &faraday_strings::EN;
        let seeds = test_seeds();
        let kit = faraday_testkit::kits()[0].clone();
        let name = kit.name;
        let view = TestView::device()
            .with_key(seeds[0])
            .with_key(seeds[1])
            .with_loaded_wallet_from_vault(kit.clone(), "Home")
            .with_vault_holding("Home", &[], &[0]);
        let (body, _) = read(&view, None);
        let nowhere = t.vaults_nowhere_else;
        let home = fill(t.vaults_kept_in_vault, &["Home"]);
        assert_eq!(
            body.iter()
                .filter(|l| l.starts_with("lost:") || l.starts_with("fact:"))
                .cloned()
                .collect::<Vec<_>>(),
            vec![
                format!("lost:{} \u{b7} {nowhere}", seeds[1].name),
                format!("lost:{name} \u{b7} {nowhere}"),
                format!("fact:{} \u{b7} {home}", seeds[0].name),
            ]
        );
        let view = TestView::device()
            .with_loaded_wallet_from_vault(kit, "Home")
            .with_vault_holding("Home", &[0], &[]);
        let (body, _) = read(&view, None);
        assert!(body.contains(&format!("fact:{name} \u{b7} {home}")));
    }

    /// Invariant: Power off takes a hold while an open vault has changes a seal would write, even where every key is kept in a vault, and the sheet names that vault.
    /// Regression: A key kept in an open vault made the sheet a plain Power off, and one press lost the vault's unsealed entries.
    /// Owner: app
    #[test]
    fn power_off_holds_and_names_an_open_vault_with_unsealed_changes() {
        let t = &faraday_strings::EN;
        let seeds = test_seeds();
        let view = TestView::device()
            .with_key(seeds[0])
            .with_vault_holding("Home", &[], &[0]);
        let sheet = State::new(Some(Which::Power));
        let (body, _) = read_state(&view, &sheet);
        assert!(!body.iter().any(|l| l.starts_with("hold:")));
        let view = view
            .with_open_vaults(&["Home"])
            .with_unsealed_vaults(&["Home"]);
        let (body, _) = read_state(&view, &sheet);
        assert!(body.contains(&format!("hold:{}", t.power_hold_power_off)));
        assert!(body.contains(&format!("lost:Home \u{b7} {}", t.vaults_changes_not_sealed)));
    }

    /// Invariant: The Lock sheet and the idle warning say nothing of losing an open vault whose changes the lock seals.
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
    }

    /// Invariant: Where the seals wait for randomness, a labelled vault the lock would lose is named once on the Lock sheet, and a vault only waiting is named as unsealed.
    /// Regression: The sheet named a vault by its block's file and again by its label.
    /// Owner: app
    #[test]
    fn a_labelled_vault_is_named_once_on_the_lock_sheet_while_the_seals_wait() {
        let t = &faraday_strings::EN;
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
        let work = format!("Work \u{b7} {}", t.vaults_changes_not_sealed);
        assert_eq!(named(&work), 1, "{body:?}");
    }

    /// Invariant: The Locked sheet says what the lock before it did to the vaults: that a vault's changes were not saved, and that a vault was sealed at its earlier memory step; and nothing of either after a lock that did neither.
    /// Regression: The Locked sheet had no vault lines, so a lock that lost a vault's changes was followed by a sheet that did not say so.
    /// Owner: app
    #[test]
    fn the_locked_sheet_names_a_vault_lost_and_a_memory_step_dropped() {
        let t = &faraday_strings::EN;
        use faraday_kernel::vaults::LastSeal;
        let locked = State::new(Some(Which::Locked));
        let lost = format!("lost:{}", t.locked_changes_lost);
        let unseeded = format!("lost:{}", t.locked_changes_no_seed);
        let dropped = format!("caution:{}", t.locked_step_dropped);
        let (quiet, _) = read_state(&TestView::device(), &locked);
        for line in [&lost, &unseeded, &dropped] {
            assert!(!quiet.contains(line), "{quiet:?}");
        }
        let view = TestView::device().with_last_seal(LastSeal {
            lost: true,
            no_seed: false,
            step_dropped: true,
        });
        let (body, _) = read_state(&view, &locked);
        assert!(body.contains(&lost), "{body:?}");
        assert!(body.contains(&dropped), "{body:?}");
        // An idle lock with no randomness says so, and not that the changes did not fit.
        let view = TestView::device().with_last_seal(LastSeal {
            lost: false,
            no_seed: true,
            step_dropped: false,
        });
        let (body, _) = read_state(&view, &locked);
        assert!(body.contains(&unseeded), "{body:?}");
        assert!(!body.contains(&lost), "{body:?}");
    }

    /// Invariant: The idle warning names the vaults whose changes the idle lock seals, or says they are not sealed where there is no seed to seal with; no vault it lists as kept nowhere is also listed as sealed.
    /// Regression: The warning named no changes, or listed a vault past the ceiling as sealed beside the line that it is kept nowhere.
    /// Owner: app
    #[test]
    fn the_idle_warning_names_the_changes_sealed_and_those_lost() {
        let t = &faraday_strings::EN;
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
            let lead = format!("lost:{}: ", t.idle_warn_nowhere);
            body.iter()
                .find_map(|l| l.strip_prefix(&lead).map(str::to_owned))
        };
        let medium = faraday_kernel::medium::Words::of(t, faraday_port::values::Medium::Stick);
        let stick = |name: &str| format!("{name} \u{b7} {}", medium.for_the());
        // A seed and answers: the change is sealed and nothing is lost.
        let (body, _) = read_state(&base().with_seeded().with_answers(5), &warn);
        assert_eq!(
            row(&body, t.idle_warn_sealed),
            Some(stick("Home")),
            "{body:?}"
        );
        assert_eq!(row(&body, t.vault_not_sealed), None, "{body:?}");
        // No seed: nothing is sealed, and the changed vault is lost.
        let (body, _) = read_state(&base(), &warn);
        assert_eq!(row(&body, t.idle_warn_sealed), None, "{body:?}");
        assert_eq!(
            row(&body, t.vault_not_sealed).as_deref(),
            Some("Home"),
            "{body:?}"
        );
        let block = || LockBlock {
            name: Text::of("Home"),
            over: Some(12),
            short: None,
            moved: None,
        };
        let seeded = || base().with_seeded().with_answers(5);
        // Past the ceiling with a seed: lost, so not sealed; the other is.
        let both = || seeded().with_unsealed_vaults(&["Home", "Work"]);
        let (body, _) = read_state(&both().with_vault_seal(vec![block()], 1), &warn);
        assert_eq!(
            row(&body, t.vault_not_sealed).as_deref(),
            Some("Home"),
            "{body:?}"
        );
        assert_eq!(
            row(&body, t.idle_warn_sealed).as_deref(),
            Some(stick("Work").as_str()),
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
            row(&body, t.vault_not_sealed).as_deref(),
            Some("Home, Work"),
            "{body:?}"
        );
        assert_eq!(row(&body, t.idle_warn_sealed), None, "{body:?}");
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
        assert_eq!(row(&body, t.vault_not_sealed), None, "{body:?}");
    }

    /// Invariant: The Power sheet lists an open vault whose only copy is in the Outbox as wiped, kept nowhere else, and not once a stick is known to hold it.
    /// Regression: A new vault, open from its Outbox file and never written, is lost at power off with no word of it.
    /// Owner: app
    #[test]
    fn the_power_sheet_wipes_a_vault_kept_in_the_outbox_alone() {
        let t = &faraday_strings::EN;
        let view = TestView::device()
            .with_outbox_vault("New.kdbx")
            .with_open_vault_from_outbox("New.kdbx");
        let (body, _) = read_state(&view, &State::new(Some(Which::Power)));
        let line = format!("lost:New.kdbx \u{b7} {}", t.vaults_nowhere_else);
        assert!(body.contains(&line), "{body:?}");
        // Once a stick holds it, it is kept there and not lost.
        let on_stick = faraday_kernel::vaults::Standing {
            on_stick: Some(Text::of("STICK")),
            ..Default::default()
        };
        let view = view.with_vault_standings(vec![on_stick]);
        let (body, _) = read_state(&view, &State::new(Some(Which::Power)));
        assert!(!body.contains(&line), "{body:?}");
    }

    /// The lines under the sheet's Kept heading.
    fn kept_lines(t: &Strings, body: &[String]) -> Vec<String> {
        let heading = format!("heading:{}", t.kept_sections_kept);
        body.iter()
            .skip_while(|l| **l != heading)
            .skip(1)
            .take_while(|l| !l.starts_with("heading:"))
            .cloned()
            .collect()
    }

    /// Invariant: The Power sheet keeps an open vault the stick holds as current on it, and the plain Lock sheet says what the lock does to each open vault: seals one with changes, closes a read-only one as it is, has nothing more to seal in one sealed in the Outbox and nothing to seal in one written; the files for the stick are kept by a plain Lock and wiped by a mode change, which keeps no vault.
    /// Regression: Every vault read as already written on both sheets, whatever it was, or a plain Lock listed the files it carries as wiped.
    /// Owner: app
    #[test]
    fn both_sheets_say_what_each_open_vault_keeps() {
        let t = &faraday_strings::EN;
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
        let line = |name: &str, said: &str| format!("fact:{name} \u{b7} {said}");
        let current = fill(t.vaults_on_current, &["STICK"]);
        assert_eq!(
            kept_lines(t, &power),
            [line("Home", &current), line("Ro", t.vaults_unchanged)],
            "{power:?}"
        );
        let medium = faraday_kernel::medium::Words::of(t, faraday_port::values::Medium::Stick);
        let files = format!("1 {} {}", t.vaults_file, medium.for_the());
        let (lock, _) = read(&view, None);
        assert_eq!(
            kept_lines(t, &lock),
            [
                line("Home", t.vaults_lock_nothing_to_seal),
                line("Ro", t.vaults_lock_read_only),
                line("Work", t.vaults_lock_seals),
                line("New.kdbx", t.vaults_lock_sealed_already),
                format!("fact:{files}"),
            ],
            "{lock:?}"
        );
        let (moving, _) = read(&view, Some(2));
        assert!(kept_lines(t, &moving).is_empty(), "{moving:?}");
        assert!(moving.contains(&format!("lost:{files}")), "{moving:?}");
    }

    /// Invariant: The Lock sheet of a mode change says that a key, a wallet or a file is safe only where a stick has it: a key in a vault's file there, a wallet whose own file came from one; one saved into an open vault since it was opened, a scanned file and the wallet loaded from it, the settings no stick has and a time set by hand are in the error tone as nowhere else. A plain Lock keeps them all and says where.
    /// Regression: The sheet read "in Home" for a key only among Home's unsealed changes and "in Files" for a wallet whose file the change dropped, both as safe, and named neither the settings nor the time.
    /// Owner: app
    #[test]
    fn a_mode_change_says_safe_only_of_what_a_stick_has() {
        let t = &faraday_strings::EN;
        use faraday_kernel::session::FileKind;
        use faraday_kernel::vaults::Standing;
        let medium = faraday_kernel::medium::Words::of(t, faraday_port::values::Medium::Stick);
        let seeds = test_seeds();
        let kits = faraday_testkit::kits();
        let home = Standing {
            changed: true,
            on_stick: Some(Text::of("KEY")),
            ..Standing::default()
        };
        let view = TestView::device()
            .with_key(seeds[0])
            .with_key(seeds[1])
            .with_loaded_wallet(kits[0].clone())
            .with_loaded_wallet(kits[1].clone())
            .with_inbox_file(kits[0].id, FileKind::Wallet)
            .with_inbox_file(kits[1].id, FileKind::Wallet)
            .with_file_from_stick(kits[0].id)
            .with_open_vaults(&["Home"])
            .with_unsealed_vaults(&["Home"])
            .with_vault_standings(vec![home])
            .with_vault_holding("Home", &[], &[0, 1])
            .with_stick_holding("Home", &[], &[0])
            .with_unwritten_settings(60);
        let nowhere = t.vaults_nowhere_else;
        let in_home = fill(t.vaults_kept_in_vault, &["Home"]);
        let (moving, _) = read(&view, Some(2));
        let count = |of: &str| moving.iter().filter(|l| l.ends_with(of)).count();
        let named = |l: String| assert!(moving.contains(&l), "{l}: {moving:?}");
        assert_eq!(count(&in_home), 1, "one of the two keys: {moving:?}");
        assert_eq!(count(t.vaults_in_files), 0, "{moving:?}");
        named(format!("lost:Home \u{b7} {}", t.vaults_changes_not_sealed));
        named(format!("fact:{} \u{b7} {}", kits[0].name, medium.on_the()));
        named(format!("lost:{} \u{b7} {nowhere}", kits[1].name));
        named(format!("fact:1 {} {}", t.vaults_file, medium.from_the()));
        named(format!("lost:1 {} \u{b7} {nowhere}", t.vaults_file));
        named(format!("lost:{} \u{b7} {nowhere}", t.settings_settings));
        named(format!("lost:{} \u{b7} {nowhere}", t.lock_time_set));
        let first_plain = moving.iter().position(|l| l.starts_with("fact:"));
        let last_lost = moving.iter().rposition(|l| l.starts_with("lost:"));
        assert!(last_lost < first_plain, "what is lost first: {moving:?}");
        let (plain, _) = read(&view, None);
        let safe = plain.iter().filter(|l| l.ends_with(&in_home)).count();
        assert_eq!(safe, 2, "a plain Lock seals both: {plain:?}");
        assert!(!plain.iter().any(|l| l.contains(nowhere)), "{plain:?}");
    }

    /// Invariant: The Lock sheet of a mode change names under Wiped each open vault's changes and a vault kept in the Outbox alone, its changes with it, each once and in the error tone, and the files from the stick; a plain Lock, which keeps them all, names none of them there.
    /// Regression: The sheet listed a changed vault as sealed and kept, and the change of mode then emptied the Outbox it was sealed into; or it said nothing of the files from the stick.
    /// Owner: app
    #[test]
    fn a_mode_change_names_the_vault_changes_and_files_it_wipes() {
        let t = &faraday_strings::EN;
        use faraday_kernel::session::FileKind;
        use faraday_kernel::vaults::{LockBlock, Standing};
        let medium = faraday_kernel::medium::Words::of(t, faraday_port::values::Medium::Stick);
        let view = || {
            TestView::device()
                .with_inbox_file("a.txt", FileKind::Other)
                .with_inbox_file("b.txt", FileKind::Other)
                .with_file_from_stick("a.txt")
                .with_file_from_stick("b.txt")
                .with_outbox_vault("New.kdbx")
                .with_open_vaults(&["Home"])
                .with_open_vault_from_outbox("New.kdbx")
                .with_unsealed_vaults(&["Home", "New.kdbx"])
                .with_vault_standings(vec![Standing {
                    changed: true,
                    on_stick: Some(Text::of("KEY")),
                    ..Standing::default()
                }])
        };
        let lines = [
            format!("lost:Home \u{b7} {}", t.vaults_changes_not_sealed),
            format!("lost:New.kdbx \u{b7} {}", t.vaults_nowhere_else),
            format!("fact:2 {} {}", t.vaults_files, medium.from_the()),
        ];
        let (moving, _) = read(&view(), Some(2));
        for line in &lines {
            let said = moving.iter().filter(|l| *l == line).count();
            assert_eq!(said, 1, "{line}: {moving:?}");
        }
        let new = moving.iter().filter(|l| l.contains("New.kdbx")).count();
        assert_eq!(new, 1, "the whole vault, not its changes: {moving:?}");
        let (plain, _) = read(&view(), None);
        assert!(!lines.iter().any(|l| plain.contains(l)), "{plain:?}");

        // A vault past the ceiling is named by how far, and not a second time.
        let over = LockBlock {
            name: Text::of("Home"),
            over: Some(12),
            short: None,
            moved: None,
        };
        let (moving, _) = read(&view().with_vault_seal(vec![over], 0), Some(2));
        let named = moving.iter().filter(|l| l.contains("Home")).count();
        assert_eq!(named, 1, "{moving:?}");
    }

    /// Invariant: A mode change's Lock sheet names a backup under way, which the change drops, in the error tone; the plain Lock sheet, whose lock carries it, does not.
    /// Regression: The mode change's sheet said nothing of a backup under way, and the change dropped it unannounced.
    /// Owner: app
    #[test]
    fn a_mode_change_names_the_backup_it_drops() {
        let t = &faraday_strings::EN;
        let loss = faraday_kernel::Loss::new("backup.key", |s| s.flow_loss_backup_key);
        let view = TestView::device().with_lost_by_move(faraday_kernel::Losses::one(loss));
        let line = format!(
            "lost:{}",
            fill(t.lock_sheet_loses, &[t.flow_loss_backup_key])
        );
        let (moving, _) = read(&view, Some(2));
        assert!(moving.contains(&line), "{moving:?}");
        let (plain, _) = read(&view, None);
        assert!(!plain.contains(&line), "{plain:?}");
    }

    /// Vault files of Files that no open vault came from, over a vault owner with nothing open.
    struct Unopened(faraday_kernel::shared::Empty, Vec<FileKept>);

    impl faraday_kernel::vaults::Read for Unopened {
        fn open(&self) -> &faraday_keys::vault::OpenVaults {
            faraday_kernel::vaults::Read::open(&self.0)
        }
        fn current(&self) -> Option<faraday_keys::vault::VaultId> {
            faraday_kernel::vaults::Read::current(&self.0)
        }
        fn edits(&self) -> faraday_kernel::Edits {
            faraday_kernel::vaults::Read::edits(&self.0)
        }
        fn files_kept(&self) -> &[FileKept] {
            &self.1
        }
    }

    /// Invariant: The Power sheet lists a locked vault file that is in the Outbox alone as wiped and takes a hold for it, and keeps one a stick holds.
    /// Regression: A vault file never written to the stick is lost at power off with no word of it, at one press.
    /// Owner: app
    #[test]
    fn a_locked_vault_never_written_is_wiped_by_power_off_and_holds_it() {
        let t = &faraday_strings::EN;
        let file = |name: &str, outbox, on_stick: Option<&str>| FileKept {
            file: faraday_kernel::FileId::minted(1),
            name: Text::of(name),
            outbox,
            on_stick: on_stick.map(Text::of),
        };
        let view = TestView::device().with_vaults(Box::new(Unopened(
            faraday_kernel::shared::Empty::new(),
            vec![
                file("new.kdbx", true, None),
                file("old.kdbx", false, Some("STICK")),
            ],
        )));
        let (body, _) = read_state(&view, &State::new(Some(Which::Power)));
        let never = format!("lost:new.kdbx \u{b7} {}", t.vaults_never_written);
        assert!(body.contains(&never), "{body:?}");
        assert!(body.contains(&format!("hold:{}", t.power_hold_power_off)));
        let current = fill(t.vaults_on_current, &["STICK"]);
        assert!(
            body.contains(&format!("fact:old.kdbx \u{b7} {current}")),
            "{body:?}"
        );
    }

    /// Invariant: On a PC stick started without Secure Boot read as on, the Power sheet says to turn it back on, with the guide's code; with Secure Boot on, or on a Mac, it says nothing of it.
    /// Regression: The reminder is dropped, or shown to a computer it does not apply to.
    /// Owner: app
    #[test]
    fn the_power_sheet_reminds_to_turn_secure_boot_back_on_only_where_it_applies() {
        use faraday_port::event::{Machine, SecureBootAtStart};
        let t = &faraday_strings::EN;
        let reminder = format!("caution:{}", t.power_secure_boot_off);
        let sheet = |set: fn(&mut Machine)| {
            let view = TestView::device().with_machine(set);
            let mut state = State::new(None);
            let _ = <Power as faraday_kernel::Feature>::update(
                &mut state,
                Msg::Show(Which::Power),
                &view.ctx(),
            );
            read_state(&view, &state).0
        };
        let off = sheet(|m| m.secure_boot = SecureBootAtStart::Off);
        assert!(off.contains(&reminder), "{off:?}");
        assert!(off.contains(&"code".to_owned()), "{off:?}");
        let on = sheet(|m| m.secure_boot = SecureBootAtStart::On);
        assert!(!on.contains(&reminder), "{on:?}");
        let mac = sheet(|m| {
            m.secure_boot = SecureBootAtStart::Off;
            m.maker = Some(Text::of("Apple Inc."));
        });
        assert!(!mac.contains(&reminder), "{mac:?}");
    }
}

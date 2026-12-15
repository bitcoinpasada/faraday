//! The machines a vault is sized for, Make a new vault's Opens on and an open vault's Memory alike
//! (`main`'s `vault/area.rs` `here_limit_of`, `weakest_of`, `MACHINES` and `vault/screen.rs`
//! `machine_rows`): what this computer gives a vault by what it has free, the other machines'
//! memory, the weakest of those ticked, and their rows. One constructor, so both pages list the
//! same machines with the same words.

use faraday_organisms::{Offered, Pressed, RowModel, Shown};
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_vault::file::STEPS_KIB;

use crate::help::mib;

/// What the app itself takes beside a vault's unlock memory and file, MiB.
pub const APP_MIB: u32 = 100;

/// Light's memory, MiB: the cost that opens anywhere, and the most a computer that does not say
/// what it has free makes or unlocks.
pub const LIGHT_MIB: u32 = STEPS_KIB[0] / 1024;

/// The machines a vault may be opened on, besides this one, with the memory each has, MiB:
/// other PCs, Pi 5, Pi 4, Pi 3, Pi Zero 2 W.
pub const MACHINE_MIB: [u32; 5] = [4096, 4096, 2048, 1024, 512];

/// The memory a computer needs free to unlock a file of `len` bytes at `memory_mib`, MiB: the
/// unlock memory, twice the file to the nearest MiB, and the app.
pub fn unlock_need_mib(memory_mib: u32, len: usize) -> u32 {
    const MIB: u64 = 1024 * 1024;
    let twice = (2u64.saturating_mul(len as u64) + MIB / 2) / MIB;
    memory_mib
        .saturating_add(u32::try_from(twice).unwrap_or(u32::MAX))
        .saturating_add(APP_MIB)
}

/// The most unlock memory a computer with `free` MiB free gives a file of `len` bytes: the
/// largest of the file's steps that fits; Light's when it does not say, and when none fits (a
/// floor, not a refusal).
pub fn here_limit(free: Option<u32>, len: usize) -> u32 {
    let Some(free) = free else {
        return LIGHT_MIB;
    };
    STEPS_KIB
        .iter()
        .map(|kib| kib / 1024)
        .filter(|m| unlock_need_mib(*m, len) <= free)
        .max()
        .unwrap_or(LIGHT_MIB)
}

/// Which machine limits a vault: this computer, or machine `k` of [`MACHINE_MIB`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weakest {
    /// This computer, by what it has free.
    ThisComputer,
    /// Machine `k`, by half its memory.
    Machine(usize),
}

/// The machines ticked: this computer unless `not_here`, and each of [`MACHINE_MIB`] where `on`.
/// With none ticked, this computer is the one weighed.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Ticks {
    /// This computer is not one the vault is for.
    pub not_here: bool,
    /// The other machines the vault is for, in [`MACHINE_MIB`] order.
    pub on: [bool; 5],
}

impl Ticks {
    /// This computer ticked, or untick it.
    pub fn toggle_here(&mut self) {
        self.not_here = !self.not_here;
    }

    /// Machine `k` ticked or unticked; out of range does nothing.
    pub fn toggle(&mut self, k: usize) {
        if let Some(t) = self.on.get_mut(k) {
            *t = !*t;
        }
    }
}

/// The machine that gives a vault the least unlock memory among those ticked, and its MiB: this
/// computer what it gives (`here`), any other half of its memory. With none ticked, this computer.
pub fn weakest_of(here: u32, ticks: Ticks) -> (Weakest, u32) {
    let mut w: Option<(Weakest, u32)> = (!ticks.not_here).then_some((Weakest::ThisComputer, here));
    for (k, mib) in MACHINE_MIB.iter().enumerate() {
        let gives = mib / 2;
        if ticks.on[k] && w.is_none_or(|w| gives < w.1) {
            w = Some((Weakest::Machine(k), gives));
        }
    }
    w.unwrap_or((Weakest::ThisComputer, here))
}

/// Machine `k`: its label, its short name and its memory as shown.
pub fn machine(k: usize, s: &Strings) -> (&'static str, &'static str, &'static str) {
    match k {
        0 => (s.vaults_other_pcs, s.vaults_other_pcs_inline, "4 GB"),
        1 => (s.vaults_raspberry_pi_5, s.vaults_pi_5, "4 GB"),
        2 => (s.vaults_raspberry_pi_4, s.vaults_pi_4, "2 GB"),
        3 => (s.vaults_raspberry_pi_3, s.vaults_pi_3, "1 GB"),
        _ => (s.vaults_pi_zero_2_w, s.vaults_pi_zero_2_w, "512 MB"),
    }
}

/// A machine as a line names it, long or short.
pub fn name_of(w: Weakest, short: bool, s: &Strings) -> Text {
    match w {
        Weakest::ThisComputer => Text::of(s.vaults_this_computer_name),
        Weakest::Machine(k) => {
            let (long, inline, _) = machine(k, s);
            Text::of(if short { inline } else { long })
        }
    }
}

/// The rows of the machines, each ticked or not: this computer first, with what it gives a vault
/// (`here`) against what it has free (`free`, `None` where it does not say), then each of
/// [`MACHINE_MIB`] with its memory. `press` offers the press of this computer (`None`) or of
/// machine `k`.
pub fn rows<'s, P: Pressed>(
    free: Option<u32>,
    here: u32,
    ticks: Ticks,
    s: &'static Strings,
    press: &dyn Fn(Option<usize>) -> Offered<P>,
) -> Vec<RowModel<'s, P>> {
    let side = match free {
        Some(free) => Text::fill(s.vault_free, &[&mib(here, s), &mib(free, s)]),
        None => Text::of(s.vault_memory_not_reported),
    };
    let mut out = vec![
        RowModel::pick(
            Shown::plain(s.vault_this_computer),
            Shown::made(side),
            press(None),
        )
        .chosen(!ticks.not_here),
    ];
    for k in 0..MACHINE_MIB.len() {
        let (label, _, memory) = machine(k, s);
        out.push(
            RowModel::pick(Shown::plain(label), Shown::plain(memory), press(Some(k)))
                .chosen(ticks.on[k]),
        );
    }
    out
}
